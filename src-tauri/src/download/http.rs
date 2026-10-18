use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use reqwest::header::{HeaderName, HeaderValue, ACCEPT, RANGE, REFERER, USER_AGENT};

use crate::download::types::{FileInfo, BROWSER_USER_AGENT};
use crate::utils::proxy::{proxy_route_note, usable_proxy_url};
use crate::utils::url::{is_bilibili_media_url, is_youtube_media_url};

/// Cache of reqwest clients keyed by proxy configuration. reqwest::Client is
/// internally Arc'd (cheap to clone) and owns a connection pool + TLS config, so
/// building one per download task discards keep-alive connections and repeats TLS
/// setup. Reuse one per distinct proxy setting instead.
fn client_cache() -> &'static Mutex<HashMap<Option<String>, reqwest::Client>> {
    static CACHE: OnceLock<Mutex<HashMap<Option<String>, reqwest::Client>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(crate) fn media_http_client() -> Result<reqwest::Client, String> {
    client_for_proxy(usable_proxy_url().as_deref())
}

/// 永不走代理的客户端：代理端口活着却转发不通时用它重试一次。
fn direct_client() -> Result<reqwest::Client, String> {
    client_for_proxy(None)
}

/// 建连超时：连不上就尽快失败，别让任务卡在 SYN 重试上。
const CONNECT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(15);
/// 读超时：**不是**总时长，而是「两次收到数据之间的最长间隔」。
/// 不能用 `Client::timeout`——那会按整个响应体计时，大文件必然被掐断。
const READ_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(60);

fn client_for_proxy(proxy_url: Option<&str>) -> Result<reqwest::Client, String> {
    let proxy_url = proxy_url.map(str::to_string);
    // Fast path: reuse a client already built for this proxy config.
    if let Ok(cache) = client_cache().lock() {
        if let Some(client) = cache.get(&proxy_url) {
            return Ok(client.clone());
        }
    }
    let builder = reqwest::Client::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        .read_timeout(READ_TIMEOUT);
    let builder = match proxy_url.as_deref() {
        Some(proxy_url) => match reqwest::Proxy::all(proxy_url) {
            Ok(proxy) => builder.proxy(proxy),
            Err(e) => {
                log::warn!("[proxy] 代理配置 {proxy_url} 无法使用({e})，改用直连");
                builder.no_proxy()
            }
        },
        // 没有可用代理时必须显式关掉：reqwest 默认会自己读 HTTP(S)_PROXY，
        // 一个残留的失效代理变量会让所有请求 connection refused。
        None => builder.no_proxy(),
    };
    let client = builder
        .build()
        .map_err(|e| format!("create HTTP client: {e}"))?;
    if let Ok(mut cache) = client_cache().lock() {
        cache.insert(proxy_url, client.clone());
    }
    Ok(client)
}

/// 用 `client` 发一次请求。失败/可疑时做两件事：
/// 1. 把 reqwest 的底层 cause 链 + 本次走的链路（代理地址/代理端口不通/直连）一起
///    报出来——光一句 "error sending request for url" 没法判断是代理死了还是站点拒了；
/// 2. 走代理时如果拿到连接类错误，或代理自己回了 502/503/504（本地代理端口活着
///    但没有出口的两种表现），再用直连试一次。
pub(crate) async fn send_media_request<B>(
    client: &reqwest::Client,
    context: &str,
    url: &str,
    build: B,
) -> Result<reqwest::Response, String>
where
    B: Fn(&reqwest::Client) -> reqwest::RequestBuilder,
{
    let proxy = usable_proxy_url();
    let attempt = build(client).send().await;

    let retry_direct = match (&attempt, &proxy) {
        (Ok(response), Some(_)) => is_proxy_gateway_error(response.status()),
        (Err(error), Some(_)) => error.is_connect() || error.is_timeout(),
        _ => false,
    };
    if !retry_direct {
        return attempt.map_err(|error| request_error(context, &error, None));
    }

    let reason = match &attempt {
        Ok(response) => format!("代理返回 HTTP {}", response.status()),
        Err(error) => format!("代理连接失败: {}", describe_request_error(error)),
    };
    let retry = match direct_client() {
        Ok(direct) => build(&direct)
            .send()
            .await
            .map_err(|error| describe_request_error(&error)),
        Err(error) => Err(error),
    };
    // retry_direct 为真时 proxy 必然是 Some
    let proxy = proxy.unwrap_or_default();
    match retry {
        Ok(response) => {
            // 只做一次性兜底，不把代理"记仇"：真需要代理的站点（YouTube）可能只是
            // 抖一下，记下来会让后续 60 秒全部直连失败。重试一次的代价只是一次本地 RTT。
            log::info!("[proxy] {reason}（代理 {proxy}）；{url} 由直连取回");
            Ok(response)
        }
        Err(retry_detail) => match attempt {
            // 代理回了网关错误：仍把原始响应交给上层，行为与不做兜底时一致
            Ok(response) => {
                log::warn!("[proxy] {reason}（代理 {proxy}），直连重试也失败({retry_detail})");
                Ok(response)
            }
            Err(error) => Err(request_error(
                context,
                &error,
                Some("已用直连重试，同样失败"),
            )),
        },
    }
}

/// 代理回 5xx 网关类错误 = 它自己连不上目标，不代表目标站点拒绝服务。
fn is_proxy_gateway_error(status: reqwest::StatusCode) -> bool {
    matches!(
        status,
        reqwest::StatusCode::BAD_GATEWAY
            | reqwest::StatusCode::SERVICE_UNAVAILABLE
            | reqwest::StatusCode::GATEWAY_TIMEOUT
    )
}

/// 给状态码类错误补一句链路说明：代理自己乱回的 4xx/5xx 和站点真的拒绝，处理办法完全不同。
pub(crate) fn with_route_note(message: String) -> String {
    format!("{message}（{}）", proxy_route_note())
}

/// 请求失败的完整描述 = 一句能看懂的症状 + reqwest 原始 cause 链 + 本次实际链路。
fn request_error(context: &str, error: &reqwest::Error, extra_note: Option<&str>) -> String {
    let raw = describe_request_error(error);
    let hint = network_hint(&raw);
    let dash = if hint.is_empty() { "" } else { " — " };
    let note = match extra_note {
        Some(extra) => format!("（{}；{extra}）", proxy_route_note()),
        None => format!("（{}）", proxy_route_note()),
    };
    format!("{context}: {hint}{dash}{raw}{note}")
}

/// 把底层错误翻译成"症状"；代理相关的事实由 `proxy_route_note()` 负责说，
/// 两者拼在一起即可，这里不做任何猜测。判断不了就不加前缀，至少保留原始信息。
fn network_hint(raw: &str) -> &'static str {
    let lower = raw.to_ascii_lowercase();
    if lower.contains("getaddrinfo")
        || lower.contains("no such host")
        || lower.contains("name or service not known")
        || lower.contains("dns error")
        || lower.contains("failed to lookup")
    {
        "域名解析失败：网络不通或 DNS 不可用"
    } else if lower.contains("10061")
        || lower.contains("connection refused")
        || lower.contains("积极拒绝")
        || lower.contains("refused")
    {
        "连接被拒绝：对端端口没有监听"
    } else if lower.contains("10060") || lower.contains("timed out") || lower.contains("timeout") {
        "连接超时：网络不通，或被防火墙/安全软件拦截"
    } else if lower.contains("certificate") || lower.contains("tls") || lower.contains("ssl") {
        "TLS 握手失败：检查系统时间、证书，或代理是否做了 HTTPS 解密"
    } else if lower.contains("connection aborted") || lower.contains("reset") {
        "连接被中断：网络不稳定，或代理节点断开"
    } else {
        ""
    }
}

/// `error sending request for url(...)` → 再拼上 `: tcp connect error: …(os error 10061)`
/// 这类真正能看出原因的底层错误。
fn describe_request_error(error: &reqwest::Error) -> String {
    use std::error::Error as _;
    let mut detail = error.to_string();
    let mut cause = error.source();
    while let Some(next) = cause {
        detail = format!("{detail}: {next}");
        cause = next.source();
    }
    detail
}

pub(crate) async fn get_file_info_with_headers(
    client: &reqwest::Client,
    url: &str,
    platform: Option<&str>,
    referer: Option<&str>,
    request_headers: Option<&str>,
) -> Result<FileInfo, String> {
    match head_file_info(client, url, platform, referer, request_headers).await {
        Ok(info) => Ok(info),
        // B站镜像 CDN(mcdn.bilivideo.cn，海外/代理出口常见) 对 HEAD 一律回 404，
        // 但 GET Range: bytes=0-0 是正常的 206。退回这个 1 字节范围请求，仍能拿到
        // 总大小并确认支持分段——否则 total_size=0 → segment_count=1，白白丢掉并发。
        Err(head_error) => {
            match ranged_get_file_info(client, url, platform, referer, request_headers).await {
                Some(info) => Ok(info),
                None => Err(head_error),
            }
        }
    }
}

async fn head_file_info(
    client: &reqwest::Client,
    url: &str,
    platform: Option<&str>,
    referer: Option<&str>,
    request_headers: Option<&str>,
) -> Result<FileInfo, String> {
    let resp = send_media_request(client, "HEAD request failed", url, |client| {
        apply_media_headers(client.head(url), url, platform, referer, request_headers)
    })
    .await?;

    if !resp.status().is_success() {
        return Err(with_route_note(format!(
            "HEAD request got HTTP {}",
            resp.status()
        )));
    }

    let size = header_value(resp.headers(), reqwest::header::CONTENT_LENGTH)
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0);
    let accept_ranges = header_value(resp.headers(), reqwest::header::ACCEPT_RANGES)
        .is_some_and(|v| v.eq_ignore_ascii_case("bytes"));
    let mime_type = header_value(resp.headers(), reqwest::header::CONTENT_TYPE).map(str::to_string);

    Ok(FileInfo {
        size,
        accept_ranges,
        mime_type,
    })
}

/// `GET` 只取 1 字节来读元信息；拿不到（连不上/非 2xx）时返回 None。
async fn ranged_get_file_info(
    client: &reqwest::Client,
    url: &str,
    platform: Option<&str>,
    referer: Option<&str>,
    request_headers: Option<&str>,
) -> Option<FileInfo> {
    let resp = send_media_request(client, "range GET failed", url, |client| {
        apply_media_headers(client.get(url), url, platform, referer, request_headers)
            .header(RANGE, "bytes=0-0")
    })
    .await
    .ok()?;
    let status = resp.status();
    if !status.is_success() && status != reqwest::StatusCode::PARTIAL_CONTENT {
        return None;
    }
    let headers = resp.headers();
    // 206 的 Content-Range 尾部就是资源总长；200 说明范围被忽略，只能看 Content-Length。
    let content_range = header_value(headers, reqwest::header::CONTENT_RANGE);
    let size = content_range
        .and_then(parse_content_range_total)
        .or_else(|| {
            header_value(headers, reqwest::header::CONTENT_LENGTH)
                .and_then(|v| v.parse::<u64>().ok())
        })
        .unwrap_or(0);
    Some(FileInfo {
        size,
        accept_ranges: status == reqwest::StatusCode::PARTIAL_CONTENT
            || content_range.is_some_and(|value| parse_content_range_total(value).is_some()),
        mime_type: header_value(headers, reqwest::header::CONTENT_TYPE).map(str::to_string),
    })
}

fn header_value(
    headers: &reqwest::header::HeaderMap,
    name: reqwest::header::HeaderName,
) -> Option<&str> {
    headers.get(name)?.to_str().ok()
}

/// `bytes 0-0/5643583` → 5643583；未知长度(`*`)返回 None。
fn parse_content_range_total(value: &str) -> Option<u64> {
    value.rsplit('/').next()?.trim().parse::<u64>().ok()
}

pub(crate) fn apply_media_headers(
    request: reqwest::RequestBuilder,
    url: &str,
    platform: Option<&str>,
    referer: Option<&str>,
    request_headers: Option<&str>,
) -> reqwest::RequestBuilder {
    let forwarded_headers = request_headers.and_then(parse_forwarded_request_headers);
    let request = if forwarded_has_header(&forwarded_headers, USER_AGENT) {
        request
    } else {
        request.header(USER_AGENT, BROWSER_USER_AGENT)
    };
    let request = if forwarded_has_header(&forwarded_headers, ACCEPT) {
        request
    } else {
        request.header(ACCEPT, "*/*")
    };

    let referer = referer
        .filter(|value| !value.trim().is_empty())
        .map(str::to_string)
        .or_else(|| default_media_referer(url, platform).map(str::to_string));

    let request = if let Some(referer) =
        referer.filter(|_| !forwarded_has_header(&forwarded_headers, REFERER))
    {
        request.header(REFERER, referer)
    } else {
        request
    };

    let request = if let Some(origin) = default_media_origin(url, platform)
        .filter(|_| !forwarded_has_header_name(&forwarded_headers, "origin"))
    {
        request.header("Origin", origin)
    } else {
        request
    };

    apply_forwarded_request_headers(request, forwarded_headers)
}

fn apply_forwarded_request_headers(
    request: reqwest::RequestBuilder,
    request_headers: Option<Vec<(HeaderName, HeaderValue)>>,
) -> reqwest::RequestBuilder {
    let Some(headers) = request_headers else {
        return request;
    };

    headers.into_iter().fold(request, |request, (name, value)| {
        request.header(name, value)
    })
}

fn forwarded_has_header(
    headers: &Option<Vec<(HeaderName, HeaderValue)>>,
    target: HeaderName,
) -> bool {
    headers
        .as_ref()
        .is_some_and(|headers| headers.iter().any(|(name, _)| name == target))
}

fn forwarded_has_header_name(
    headers: &Option<Vec<(HeaderName, HeaderValue)>>,
    target: &str,
) -> bool {
    headers
        .as_ref()
        .is_some_and(|headers| headers.iter().any(|(name, _)| name.as_str() == target))
}

fn parse_forwarded_request_headers(headers: &str) -> Option<Vec<(HeaderName, HeaderValue)>> {
    let value = serde_json::from_str::<HashMap<String, String>>(headers).ok()?;
    let headers = value
        .into_iter()
        .filter_map(|(name, value)| {
            let lower = name.to_ascii_lowercase();
            if !is_forwarded_request_header_allowed(&lower) {
                return None;
            }
            let name = HeaderName::from_bytes(lower.as_bytes()).ok()?;
            let value = HeaderValue::from_str(&value).ok()?;
            Some((name, value))
        })
        .collect::<Vec<_>>();
    (!headers.is_empty()).then_some(headers)
}

fn is_forwarded_request_header_allowed(name: &str) -> bool {
    matches!(
        name,
        "accept"
            | "accept-language"
            | "cookie"
            | "origin"
            | "referer"
            | "user-agent"
            | "x-client-data"
            | "x-goog-visitor-id"
            | "x-youtube-client-name"
            | "x-youtube-client-version"
    )
}

pub(crate) fn serialize_request_headers(
    headers: Option<&HashMap<String, String>>,
) -> Result<Option<String>, String> {
    headers
        .filter(|value| !value.is_empty())
        .map(serde_json::to_string)
        .transpose()
        .map_err(|e| format!("serialize request headers: {e}"))
}

/// 首包/续传该发的 Range 头取值。`None` = 不发 Range（普通站点首包）。
///
/// 必须只返回一个值：`reqwest::RequestBuilder::header` 内部是 `HeaderMap::append`，
/// 调用两次会发出两个 Range 头。对 bilibili/youtube 直链，先 append `bytes=0-` 再
/// append `bytes=N-`，服务器按第一个头返回全量，而续传时文件是 append 打开的，
/// 结果就是文件开头被重复写入、内容损坏。
pub(crate) fn initial_media_range_value(url: &str, resume_from: u64) -> Option<String> {
    if resume_from > 0 {
        return Some(format!("bytes={resume_from}-"));
    }
    if is_bilibili_media_url(url) || is_youtube_media_url(url) {
        return Some("bytes=0-".to_string());
    }
    None
}

pub(crate) fn apply_initial_media_range(
    request: reqwest::RequestBuilder,
    url: &str,
    resume_from: u64,
) -> reqwest::RequestBuilder {
    match initial_media_range_value(url, resume_from) {
        Some(value) => request.header(RANGE, value),
        None => request,
    }
}

pub(crate) async fn probe_range_support(
    client: &reqwest::Client,
    url: &str,
    platform: Option<&str>,
    referer: Option<&str>,
    request_headers: Option<&str>,
) -> Result<bool, String> {
    let response = send_media_request(client, "range probe failed", url, |client| {
        apply_media_headers(client.get(url), url, platform, referer, request_headers)
            .header(RANGE, "bytes=0-0")
    })
    .await?;
    Ok(response.status() == reqwest::StatusCode::PARTIAL_CONTENT)
}

pub(crate) fn should_retry_without_range(url: &str, status: reqwest::StatusCode) -> bool {
    (is_bilibili_media_url(url) || is_youtube_media_url(url))
        && matches!(
            status,
            reqwest::StatusCode::BAD_REQUEST
                | reqwest::StatusCode::FORBIDDEN
                | reqwest::StatusCode::RANGE_NOT_SATISFIABLE
        )
}

fn default_media_referer(url: &str, platform: Option<&str>) -> Option<&'static str> {
    match platform.unwrap_or_default() {
        "bilibili" => Some("https://www.bilibili.com/"),
        "xiaohongshu" => Some("https://www.xiaohongshu.com/"),
        "douyin" => Some("https://www.douyin.com/"),
        "tiktok" => Some("https://www.tiktok.com/"),
        "youtube" => Some("https://www.youtube.com/"),
        // Only allocate the lowercased URL when platform didn't match a known name.
        _ => {
            let lower = url.to_ascii_lowercase();
            if lower.contains("bilivideo") {
                Some("https://www.bilibili.com/")
            } else if lower.contains("xhscdn.com") || lower.contains("sns-video") {
                Some("https://www.xiaohongshu.com/")
            } else if lower.contains("douyinvod.com") {
                Some("https://www.douyin.com/")
            } else if lower.contains("tiktok.com") || lower.contains("tiktokcdn.com") {
                Some("https://www.tiktok.com/")
            } else {
                None
            }
        }
    }
}

fn default_media_origin(url: &str, platform: Option<&str>) -> Option<&'static str> {
    match platform.unwrap_or_default() {
        "bilibili" => Some("https://www.bilibili.com"),
        "xiaohongshu" => Some("https://www.xiaohongshu.com"),
        "douyin" => Some("https://www.douyin.com"),
        "tiktok" => Some("https://www.tiktok.com"),
        "youtube" => Some("https://www.youtube.com"),
        _ => {
            let lower = url.to_ascii_lowercase();
            if lower.contains("bilivideo") {
                Some("https://www.bilibili.com")
            } else if lower.contains("xhscdn.com") || lower.contains("sns-video") {
                Some("https://www.xiaohongshu.com")
            } else if lower.contains("douyinvod.com") {
                Some("https://www.douyin.com")
            } else if lower.contains("tiktok.com") || lower.contains("tiktokcdn.com") {
                Some("https://www.tiktok.com")
            } else {
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_range_total_yields_the_full_size() {
        assert_eq!(
            parse_content_range_total("bytes 0-0/5643583"),
            Some(5643583)
        );
        assert_eq!(parse_content_range_total("bytes */5643583"), Some(5643583));
        // 未知总长
        assert_eq!(parse_content_range_total("bytes 0-0/*"), None);
        assert_eq!(parse_content_range_total(""), None);
    }

    #[test]
    fn network_hint_translates_common_failures() {
        assert!(network_hint(
            "error sending request: tcp connect error: 由于目标计算机积极拒绝，无法连接。 (os error 10061)"
        )
        .contains("连接被拒绝"));
        assert!(
            network_hint("error sending request: dns error: Failed to lookup").contains("域名解析")
        );
        assert!(network_hint("operation timed out").contains("超时"));
        assert!(network_hint("invalid peer certificate: UnknownIssuer").contains("TLS"));
        // 认不出来的错误不要瞎猜，留原始信息
        assert_eq!(network_hint("something exotic"), "");
    }

    #[test]
    fn resume_range_replaces_the_initial_range_instead_of_stacking() {
        let bilibili = "https://upos-sz-mirrorcos.bilivideo.com/video.m4s";

        // 首包：bilibili 直链必须带 bytes=0-（CDN 对无 Range 的请求可能回 200 全量）
        assert_eq!(
            initial_media_range_value(bilibili, 0).as_deref(),
            Some("bytes=0-")
        );
        // 续传：只能有一个 Range，且必须是续传起点。历史 bug 是这里追加出两个 Range，
        // 服务器按 bytes=0- 返回全量、文件又是 append 打开 → 开头被重复写入。
        assert_eq!(
            initial_media_range_value(bilibili, 1234).as_deref(),
            Some("bytes=1234-")
        );
        // 普通站点首包不带 Range
        assert_eq!(
            initial_media_range_value("https://example.com/a.zip", 0),
            None
        );
        // 普通站点续传仍要带 Range
        assert_eq!(
            initial_media_range_value("https://example.com/a.zip", 42).as_deref(),
            Some("bytes=42-")
        );
    }

    /// 直接检查真正发出的请求头，而不只是检查取值函数：
    /// reqwest 的 `header()` 是 append 语义，构造两次就会发出两个 Range 头。
    #[test]
    fn built_request_carries_exactly_one_range_header() {
        let client = reqwest::Client::new();
        let url = "https://upos-sz-mirrorcos.bilivideo.com/video.m4s";

        let request = apply_initial_media_range(client.get(url), url, 1234)
            .build()
            .expect("build request");

        let ranges: Vec<_> = request
            .headers()
            .get_all(reqwest::header::RANGE)
            .iter()
            .collect();
        assert_eq!(ranges.len(), 1, "必须只有一个 Range 头，否则续传会损坏文件");
        assert_eq!(ranges[0], "bytes=1234-");
    }

    #[test]
    fn request_without_resume_uses_the_single_initial_range() {
        let client = reqwest::Client::new();
        let url = "https://upos-sz-mirrorcos.bilivideo.com/video.m4s";

        let request = apply_initial_media_range(client.get(url), url, 0)
            .build()
            .expect("build request");

        let ranges: Vec<_> = request
            .headers()
            .get_all(reqwest::header::RANGE)
            .iter()
            .collect();
        assert_eq!(ranges.len(), 1);
        assert_eq!(ranges[0], "bytes=0-");
    }

    /// 建连不可达时必须快速失败，不能一直挂着。
    /// 用 TEST-NET-1（192.0.2.0/24，RFC 5737 保留给文档示例）保证不会真的连上。
    #[tokio::test]
    async fn unreachable_host_fails_within_the_connect_timeout() {
        let client = client_for_proxy(Some("http://127.0.0.1:1")).expect("client");
        let started = std::time::Instant::now();
        let result = tokio::time::timeout(
            CONNECT_TIMEOUT + std::time::Duration::from_secs(5),
            send_media_request(&client, "test", "http://192.0.2.1:9/x", |c| {
                c.get("http://192.0.2.1:9/x")
            }),
        )
        .await;

        let elapsed = started.elapsed();
        assert!(
            result.is_ok(),
            "请求应在建连超时内失败，实际挂起到 {elapsed:?}"
        );
        assert!(result.unwrap().is_err(), "不可达地址必须返回错误");
        assert!(
            elapsed < CONNECT_TIMEOUT + std::time::Duration::from_secs(3),
            "失败用时 {elapsed:?}，超出建连超时"
        );
    }

    /// read_timeout 必须按「两次收到数据之间」计时，而不是整个响应体。
    /// 否则大文件下载会被硬性掐断——这是配置里最容易踩错的地方。
    #[tokio::test]
    async fn read_timeout_does_not_cap_total_download_duration() {
        // 慢速但持续有数据的响应，总时长明显超过 READ_TIMEOUT 的一小截，
        // 但每次读取都不超过 read_timeout，因此不应超时。
        use tokio::io::AsyncWriteExt;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            // 极简 HTTP 响应：分 8 次、每次间隔 60ms（远小于 read_timeout）
            let headers = "HTTP/1.1 200 OK\r\nContent-Length: 8\r\n\r\n";
            let _ = socket.write_all(headers.as_bytes()).await;
            for _ in 0..8 {
                let _ = socket.write_all(b"x").await;
                let _ = socket.flush().await;
                tokio::time::sleep(std::time::Duration::from_millis(60)).await;
            }
        });

        // 直接构造一个 read_timeout 很短的客户端，验证分片到达不会被误判超时
        let client = reqwest::Client::builder()
            .read_timeout(std::time::Duration::from_millis(400))
            .build()
            .unwrap();
        let url = format!("http://{addr}/slow");
        let body = client
            .get(&url)
            .send()
            .await
            .expect("慢速分块响应不应被 read_timeout 掐断")
            .text()
            .await
            .expect("应能读完整响应体");
        assert_eq!(body.len(), 8);
    }
}

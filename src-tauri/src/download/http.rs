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

fn client_for_proxy(proxy_url: Option<&str>) -> Result<reqwest::Client, String> {
    let proxy_url = proxy_url.map(str::to_string);
    // Fast path: reuse a client already built for this proxy config.
    if let Ok(cache) = client_cache().lock() {
        if let Some(client) = cache.get(&proxy_url) {
            return Ok(client.clone());
        }
    }
    let builder = reqwest::Client::builder();
    let builder = match proxy_url.as_deref() {
        Some(proxy_url) => match reqwest::Proxy::all(proxy_url) {
            Ok(proxy) => builder.proxy(proxy),
            Err(e) => {
                eprintln!("[proxy] 代理配置 {proxy_url} 无法使用({e})，改用直连");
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
            eprintln!("[proxy] {reason}（代理 {proxy}）；{url} 由直连取回");
            Ok(response)
        }
        Err(retry_detail) => match attempt {
            // 代理回了网关错误：仍把原始响应交给上层，行为与不做兜底时一致
            Ok(response) => {
                eprintln!("[proxy] {reason}（代理 {proxy}），直连重试也失败({retry_detail})");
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

pub(crate) fn apply_initial_media_range(
    request: reqwest::RequestBuilder,
    url: &str,
) -> reqwest::RequestBuilder {
    if is_bilibili_media_url(url) || is_youtube_media_url(url) {
        request.header(RANGE, "bytes=0-")
    } else {
        request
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
}

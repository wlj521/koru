use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use reqwest::header::{HeaderName, HeaderValue, ACCEPT, RANGE, REFERER, USER_AGENT};

use crate::download::types::{FileInfo, BROWSER_USER_AGENT};
use crate::utils::proxy::configured_proxy_url;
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
    let proxy_url = configured_proxy_url();
    // Fast path: reuse a client already built for this proxy config.
    if let Ok(cache) = client_cache().lock() {
        if let Some(client) = cache.get(&proxy_url) {
            return Ok(client.clone());
        }
    }
    let mut builder = reqwest::Client::builder();
    if let Some(ref proxy_url) = proxy_url {
        let proxy = reqwest::Proxy::all(proxy_url)
            .map_err(|e| format!("configure proxy {proxy_url}: {e}"))?;
        builder = builder.proxy(proxy);
    }
    let client = builder
        .build()
        .map_err(|e| format!("create HTTP client: {e}"))?;
    if let Ok(mut cache) = client_cache().lock() {
        cache.insert(proxy_url, client.clone());
    }
    Ok(client)
}

pub(crate) async fn get_file_info_with_headers(
    client: &reqwest::Client,
    url: &str,
    platform: Option<&str>,
    referer: Option<&str>,
    request_headers: Option<&str>,
) -> Result<FileInfo, String> {
    let resp = apply_media_headers(client.head(url), url, platform, referer, request_headers)
        .send()
        .await
        .map_err(|e| format!("HEAD request failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("HEAD request got HTTP {}", resp.status()));
    }

    let size = resp
        .headers()
        .get(reqwest::header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0);

    let accept_ranges = resp
        .headers()
        .get(reqwest::header::ACCEPT_RANGES)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.eq_ignore_ascii_case("bytes"))
        .unwrap_or(false);

    let mime_type = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.to_string());

    Ok(FileInfo {
        size,
        accept_ranges,
        mime_type,
    })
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
    let response = apply_media_headers(client.get(url), url, platform, referer, request_headers)
        .header(RANGE, "bytes=0-0")
        .send()
        .await
        .map_err(|e| format!("range probe failed: {e}"))?;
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
            if lower.contains("bilivideo.com") {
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
            if lower.contains("bilivideo.com") {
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

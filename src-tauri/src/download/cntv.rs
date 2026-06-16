//! 央视网 / CNTV h5e/enc/enc2 保护流地址反查。
//!
//! h5e/enc/enc2 URL 不是最终下载地址，而是线索地址。
//! 处理方式：提取 GUID → getHttpVideoInfo.do → 普通 hls_url → 正常 HLS 下载。

use std::sync::OnceLock;

use regex::Regex;
use serde::Deserialize;

use crate::download::http::media_http_client;

// ===== URL 分类 =====

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CntvStreamKind {
    PlainHls,
    H5eEncrypted,
    EncEncrypted,
    Enc2Encrypted,
    Unknown,
}

pub(crate) fn classify_cntv_stream_url(url: &str) -> CntvStreamKind {
    let lower = url.to_ascii_lowercase();
    if lower.contains("/asp/hls/main/") {
        CntvStreamKind::PlainHls
    } else if lower.contains("/asp/h5e/hls/") {
        CntvStreamKind::H5eEncrypted
    } else if lower.contains("/asp/enc/hls/") {
        CntvStreamKind::EncEncrypted
    } else if lower.contains("/asp/enc2/hls/") {
        CntvStreamKind::Enc2Encrypted
    } else {
        CntvStreamKind::Unknown
    }
}

/// 判断是否为央视网 / CNTV 域名
pub(crate) fn is_cctv_or_cntv_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.contains("v.cctv.com")
        || lower.contains("tv.cctv.com")
        || lower.contains("cntv.cn")
        || lower.contains("cntv.com")
}

// ===== PID 提取 =====

fn re_video_pid() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"/(VIDEO[^/\.]+)\.shtml").unwrap())
}

fn re_guid_default() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)/default/([0-9a-f]{32})/").unwrap())
}

fn re_guid_any() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)([0-9a-f]{32})").unwrap())
}

/// 从 URL 提取 CNTV pid
/// - 页面 URL：提取 VIDEOxxx
/// - h5e/enc/enc2 URL：提取 32 位 GUID
pub(crate) fn extract_cntv_pid(url: &str) -> Option<String> {
    if let Some(m) = re_video_pid().captures(url) {
        return Some(m[1].to_string());
    }
    if let Some(m) = re_guid_default().captures(url) {
        return Some(m[1].to_lowercase());
    }
    re_guid_any().captures(url).map(|m| m[1].to_lowercase())
}

// ===== API 请求 =====

#[derive(Debug, Deserialize)]
pub(crate) struct CntvVideoInfo {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub hls_url: Option<String>,
}

/// 调用 CNTV getHttpVideoInfo.do 接口
pub(crate) async fn fetch_cntv_video_info(
    client: &reqwest::Client,
    pid: &str,
    referer: Option<&str>,
) -> Result<CntvVideoInfo, String> {
    let tsp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let tsp_string = tsp.to_string();

    let base_url = "https://vdn.apps.cntv.cn/api/getHttpVideoInfo.do";
    let query = format!(
        "pid={pid}&client=flash&im=0&tsp={tsp}&vn=2049&uid=&wlan=",
        pid = pid,
        tsp = tsp_string,
    );
    let url = format!("{base_url}?{query}");

    let resp = client
        .get(&url)
        .header(
            "User-Agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36",
        )
        .header("Referer", referer.unwrap_or("https://v.cctv.com/"))
        .send()
        .await
        .map_err(|e| format!("请求 CNTV 接口失败: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("CNTV 接口返回 HTTP {}", resp.status()));
    }

    let body = resp
        .text()
        .await
        .map_err(|e| format!("读取 CNTV 接口响应失败: {e}"))?;

    serde_json::from_str::<CntvVideoInfo>(&body)
        .map_err(|e| format!("解析 CNTV 接口 JSON 失败: {e}"))
}

// ===== URL 选择 =====

pub(crate) struct CntvResolved {
    pub url: String,
    pub title: Option<String>,
}

/// 从 CNTV API 响应中选择可用的普通 hls_url
pub(crate) fn select_cntv_hls_url(info: CntvVideoInfo) -> Result<CntvResolved, String> {
    if let Some(ref hls_url) = info.hls_url {
        if classify_cntv_stream_url(hls_url) == CntvStreamKind::PlainHls {
            eprintln!(
                "[CNTV] selected hls_url = {} (title = {:?})",
                hls_url, info.title
            );
            return Ok(CntvResolved {
                url: hls_url.clone(),
                title: info.title,
            });
        }
    }
    Err("检测到央视网保护流（h5e/enc/enc2），普通下载会花屏，且未能反查到普通 HLS 地址".to_string())
}

// ===== 统一入口 =====

/// CNTV 预处理入口。
/// 按路径分类优先，不依赖域名判断（cntv.qcloudcdn.com 等 CDN 域名也要命中）。
pub(crate) async fn resolve_cntv_url(
    url: &str,
    referer: Option<&str>,
) -> Result<CntvResolved, String> {
    let kind = classify_cntv_stream_url(url);

    // 普通 CNTV HLS 已经是可下载地址，直接返回
    if kind == CntvStreamKind::PlainHls {
        return Ok(CntvResolved {
            url: url.to_string(),
            title: None,
        });
    }

    // h5e / enc / enc2：即使域名不是 cntv.cn/cntv.com，也必须走反查
    if matches!(
        kind,
        CntvStreamKind::H5eEncrypted
            | CntvStreamKind::EncEncrypted
            | CntvStreamKind::Enc2Encrypted
    ) {
        eprintln!("[CNTV] protected stream url = {url}");
        let pid = extract_cntv_pid(url)
            .ok_or_else(|| "央视网保护流无法提取 GUID，无法反查普通 HLS".to_string())?;
        eprintln!("[CNTV] extracted pid = {pid}");
        let client = media_http_client()?;
        let info = fetch_cntv_video_info(&client, &pid, referer).await?;
        return select_cntv_hls_url(info);
    }

    // 非 CNTV 页面 / 非 CNTV 保护流 → 跳过
    if !is_cctv_or_cntv_url(url) {
        return Ok(CntvResolved {
            url: url.to_string(),
            title: None,
        });
    }

    // CNTV 页面 URL → 提取 VIDEO pid 反查
    eprintln!("[CNTV] input url = {url}");
    let pid = extract_cntv_pid(url)
        .ok_or_else(|| "央视网视频无法提取 PID".to_string())?;
    eprintln!("[CNTV] extracted pid = {pid}");
    let client = media_http_client()?;
    let info = fetch_cntv_video_info(&client, &pid, referer).await?;
    eprintln!(
        "[CNTV] api hls_url = {:?}, title = {:?}",
        info.hls_url, info.title
    );
    select_cntv_hls_url(info)
}

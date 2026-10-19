//! 央视网 / CNTV h5e/enc/enc2 保护流地址反查。
//!
//! h5e/enc/enc2 URL 不是最终下载地址，而是线索地址。
//! 处理方式：提取 GUID → getHttpVideoInfo.do → 普通 hls_url → 正常 HLS 下载。
//!
//! 注意：接口返回的 `hls_url`（master）**不可信**——实测它经常只宣告 450，
//! 而实际存在 850/1200/2000；4K 专区某些视频则只存在 4000。所以拿到 master 后
//! 还要按档位探测真实存在的最高明文流（见 `pick_best_plain_variant`）。

use std::sync::OnceLock;

use futures_util::StreamExt;
use regex::Regex;
use serde::Deserialize;

use crate::download::http::{apply_media_headers, media_http_client};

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

/// 从 CNTV API 响应中选择可用的普通 hls_url（不做档位探测）。
pub(crate) fn select_cntv_hls_url(info: CntvVideoInfo) -> Result<CntvResolved, String> {
    if let Some(ref hls_url) = info.hls_url {
        if classify_cntv_stream_url(hls_url) == CntvStreamKind::PlainHls {
            return Ok(CntvResolved {
                url: hls_url.clone(),
                title: info.title,
            });
        }
    }
    Err("检测到央视网保护流（h5e/enc/enc2），普通下载会花屏，且未能反查到普通 HLS 地址".to_string())
}

/// 反查 + 档位探测：master 里的档位列表不可信，用实测出的最高明文档位替换它。
async fn resolve_cntv_video_info(
    client: &reqwest::Client,
    info: CntvVideoInfo,
    referer: Option<&str>,
) -> Result<CntvResolved, String> {
    let resolved = select_cntv_hls_url(info)?;
    let url = pick_best_plain_variant(client, &resolved.url, referer)
        .await
        .unwrap_or(resolved.url);
    Ok(CntvResolved {
        url,
        title: resolved.title,
    })
}

// ===== 明文档位探测 =====

/// 央视网 HLS 的码率档位（kbps）。按探测结果升序处理。
///
/// 档位与分辨率并非固定对应：450=480x270、850=640x360、1200/2000=1280x720、
/// 4000=1920x1080（4K 专区）。不同视频存在的档位也不同，必须逐个实测。
pub(crate) const CNTV_PLAIN_TIERS: &[u32] = &[
    450, 550, 650, 750, 850, 950, 1000, 1200, 1500, 1800, 2000, 2500, 3000, 3500, 4000, 5000, 6000,
    8000,
];

/// 把明文 master URL 改写为指定档位的 variant URL。
///
/// master：`.../asp/hls/main/<ver>/<x>/default/<guid>/main.m3u8`
/// variant：`.../asp/hls/<tier>/<ver>/<x>/default/<guid>/<tier>.m3u8`
///
/// 只接受明文 master（`/asp/hls/main/`）；h5e/enc/enc2 的路径结构不同，返回 None。
pub(crate) fn cntv_variant_url(master_url: &str, tier: u32) -> Option<String> {
    let (base, rest) = master_url.split_once("/asp/hls/main/")?;
    // rest = <ver>/<x>/default/<guid>/main.m3u8 → 去掉最后一段文件名
    let dirs = rest.rsplit_once('/')?.0;
    Some(format!("{base}/asp/hls/{tier}/{dirs}/{tier}.m3u8"))
}

/// 明文 master 只宣告部分档位、甚至宣告的档位 404，所以直接按档位探测。
///
/// 返回按档位升序、内容指纹不同的真实变体；同指纹只保留最低档（高码率路径
/// 在央视网会返回低清内容的副本，例如 1200/2000 实际就是 450 的字节）。
pub(crate) async fn probe_plain_variants(
    client: &reqwest::Client,
    master_url: &str,
    referer: Option<&str>,
) -> Vec<(u32, String)> {
    let mut tiers: Vec<u32> = CNTV_PLAIN_TIERS.to_vec();
    tiers.sort_unstable();

    // 档位表有近 20 项，每个档位 2 个请求；限制并发避免一次打 30+ 连接。
    let probes = futures_util::stream::iter(tiers.into_iter().filter_map(|tier| {
        let variant = cntv_variant_url(master_url, tier)?;
        // 首分片与 variant 同目录（每档目录不同！）：.../<tier>/<ver>/<x>/default/<guid>/
        let fingerprint_url = format!("{}0.ts", variant.strip_suffix(&format!("{tier}.m3u8"))?);
        Some(async move {
            let probe = probe_variant(client, &variant, &fingerprint_url, referer).await;
            (tier, variant, probe)
        })
    }))
    .buffer_unordered(6);

    let mut found: Vec<(u32, String, String)> = Vec::new();
    let mut probes = std::pin::pin!(probes);
    while let Some((tier, variant, probe)) = probes.next().await {
        if let Some(fingerprint) = probe {
            found.push((tier, variant, fingerprint));
        }
    }
    dedupe_variants(found)
}

/// 内容指纹相同的档位是同一个流：只认最低档，否则会把 450 的内容当成 2000。
fn dedupe_variants(mut found: Vec<(u32, String, String)>) -> Vec<(u32, String)> {
    found.sort_by_key(|(tier, _, _)| *tier);
    let mut seen = std::collections::HashSet::new();
    found
        .into_iter()
        .filter(|(_, _, fingerprint)| seen.insert(fingerprint.clone()))
        .map(|(tier, variant, _)| (tier, variant))
        .collect()
}

/// 探测一个 variant：playlist 可读且首分片可读时，返回首分片的内容指纹。
///
/// 指纹优先用 ETag（阿里云 OSS 对 .ts 返回内容 MD5），没有 ETag 时退化为
/// 「Content-Length + Last-Modified」。两者都拿不到就不认这个档位。
async fn probe_variant(
    client: &reqwest::Client,
    variant_url: &str,
    fingerprint_url: &str,
    referer: Option<&str>,
) -> Option<String> {
    let playlist = apply_media_headers(client.get(variant_url), variant_url, None, referer, None)
        .send()
        .await
        .ok()?;
    if !playlist.status().is_success() {
        return None;
    }

    let response = apply_media_headers(
        client.head(fingerprint_url),
        fingerprint_url,
        None,
        referer,
        None,
    )
    .send()
    .await
    .ok()?;
    if !response.status().is_success() {
        return None;
    }
    let headers = response.headers();
    let header = |name: &str| {
        headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .map(str::to_string)
    };
    match (header("etag"), header("content-length")) {
        (Some(etag), _) if !etag.trim_matches('"').is_empty() => {
            Some(format!("etag:{}", etag.trim_matches('"')))
        }
        (None, Some(length)) => {
            let modified = header("last-modified").unwrap_or_default();
            (!length.is_empty()).then(|| format!("len:{length}:{modified}"))
        }
        _ => None,
    }
}

/// 选定要下载的明文流：优先实测出的最高档，探测不到就退回 master 自己宣告的变体。
pub(crate) async fn pick_best_plain_variant(
    client: &reqwest::Client,
    master_url: &str,
    referer: Option<&str>,
) -> Option<String> {
    let variants = probe_plain_variants(client, master_url, referer).await;
    if let Some((_, url)) = variants.last() {
        return Some(url.clone());
    }
    let master = apply_media_headers(client.get(master_url), master_url, None, referer, None)
        .send()
        .await
        .ok()?;
    if !master.status().is_success() {
        return None;
    }
    let text = master.text().await.ok()?;
    crate::download::hls::pick_best_variant(&text, master_url)
}

// ===== 统一入口 =====

/// CNTV 预处理入口。
/// 按路径分类优先，不依赖域名判断（cntv.qcloudcdn.com 等 CDN 域名也要命中）。
pub(crate) async fn resolve_cntv_url(
    url: &str,
    referer: Option<&str>,
) -> Result<CntvResolved, String> {
    let kind = classify_cntv_stream_url(url);

    // 普通 CNTV HLS：master 不可信，按档位探测真实存在的最高明文流。
    // 注意 `is_hls_task` 也把 variant 归为 PlainHls，所以只有 `/asp/hls/main/`
    // 形态才需要改写；variant 本身已是目标地址。
    if kind == CntvStreamKind::PlainHls {
        if url.contains("/asp/hls/main/") {
            let client = media_http_client()?;
            let resolved = pick_best_plain_variant(&client, url, referer)
                .await
                .unwrap_or_else(|| url.to_string());
            return Ok(CntvResolved {
                url: resolved,
                title: None,
            });
        }
        return Ok(CntvResolved {
            url: url.to_string(),
            title: None,
        });
    }

    // h5e / enc / enc2：即使域名不是 cntv.cn/cntv.com，也必须走反查
    if matches!(
        kind,
        CntvStreamKind::H5eEncrypted | CntvStreamKind::EncEncrypted | CntvStreamKind::Enc2Encrypted
    ) {
        let pid = extract_cntv_pid(url)
            .ok_or_else(|| "央视网保护流无法提取 GUID，无法反查普通 HLS".to_string())?;
        let client = media_http_client()?;
        let info = fetch_cntv_video_info(&client, &pid, referer).await?;
        return resolve_cntv_video_info(&client, info, referer).await;
    }

    // 非 CNTV 页面 / 非 CNTV 保护流 → 跳过
    if !is_cctv_or_cntv_url(url) {
        return Ok(CntvResolved {
            url: url.to_string(),
            title: None,
        });
    }

    // CNTV 页面 URL → 提取 VIDEO pid 反查
    let pid = extract_cntv_pid(url).ok_or_else(|| "央视网视频无法提取 PID".to_string())?;
    let client = media_http_client()?;
    let info = fetch_cntv_video_info(&client, &pid, referer).await?;
    resolve_cntv_video_info(&client, info, referer).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_classify_cntv_stream_url() {
        assert_eq!(
            classify_cntv_stream_url(
                "https://newcntv.qcloudcdn.com/asp/hls/main/0303000a/3/default/abc/main.m3u8"
            ),
            CntvStreamKind::PlainHls
        );
        assert_eq!(
            classify_cntv_stream_url(
                "https://dh5wswx02.v.cntv.cn/asp/h5e/hls/main/0303000a/3/default/abc/main.m3u8"
            ),
            CntvStreamKind::H5eEncrypted
        );
        assert_eq!(
            classify_cntv_stream_url("https://example.com/asp/enc/hls/main/abc/main.m3u8"),
            CntvStreamKind::EncEncrypted
        );
        assert_eq!(
            classify_cntv_stream_url(
                "https://dhls2.cntv.qcloudcdn.com/asp/enc2/hls/main/abc/main.m3u8"
            ),
            CntvStreamKind::Enc2Encrypted
        );
        assert_eq!(
            classify_cntv_stream_url("https://example.com/video.mp4"),
            CntvStreamKind::Unknown
        );
    }

    #[test]
    fn test_classify_case_insensitive() {
        assert_eq!(
            classify_cntv_stream_url("https://example.com/ASP/HLS/MAIN/abc/main.m3u8"),
            CntvStreamKind::PlainHls
        );
        assert_eq!(
            classify_cntv_stream_url("https://example.com/ASP/H5E/HLS/abc/main.m3u8"),
            CntvStreamKind::H5eEncrypted
        );
    }

    #[test]
    fn test_is_cctv_or_cntv_url() {
        assert!(is_cctv_or_cntv_url(
            "https://v.cctv.com/2026/05/19/VIDEOabc.shtml"
        ));
        assert!(is_cctv_or_cntv_url(
            "https://tv.cctv.com/2026/05/19/VIDEOabc.shtml"
        ));
        assert!(is_cctv_or_cntv_url(
            "https://dh5wswx02.v.cntv.cn/asp/h5e/hls/main/abc/main.m3u8"
        ));
        assert!(!is_cctv_or_cntv_url("https://example.com/video.mp4"));
        assert!(!is_cctv_or_cntv_url("https://youtube.com/watch?v=abc"));
    }

    #[test]
    fn test_extract_cntv_pid_video_page() {
        let pid =
            extract_cntv_pid("https://v.cctv.com/2026/05/19/VIDEOae6Yl1o93yl9ZPfzuDf260519.shtml");
        assert_eq!(pid.as_deref(), Some("VIDEOae6Yl1o93yl9ZPfzuDf260519"));
    }

    #[test]
    fn test_extract_cntv_pid_h5e_guid() {
        let pid = extract_cntv_pid(
            "https://dh5wswx02.v.cntv.cn/asp/h5e/hls/main/0303000a/3/default/9d45f3a07d864772a9d28dd69d50da6f/main.m3u8?maxbr=2048",
        );
        assert_eq!(pid.as_deref(), Some("9d45f3a07d864772a9d28dd69d50da6f"));
    }

    #[test]
    fn test_extract_cntv_pid_enc2_guid() {
        let pid = extract_cntv_pid(
            "https://dhls2.cntv.qcloudcdn.com/asp/enc2/hls/main/0303000a/3/default/abcdef1234567890abcdef1234567890/main.m3u8",
        );
        assert_eq!(pid.as_deref(), Some("abcdef1234567890abcdef1234567890"));
    }

    #[test]
    fn test_extract_cntv_pid_no_match() {
        assert!(extract_cntv_pid("https://example.com/video.mp4").is_none());
    }

    #[test]
    fn test_cntv_variant_url_rewrites_plain_master() {
        assert_eq!(
            cntv_variant_url(
                "https://hls.cntv.lxdns.com/asp/hls/main/0303000a/3/default/abc/main.m3u8?maxbr=2048",
                850
            )
            .as_deref(),
            Some("https://hls.cntv.lxdns.com/asp/hls/850/0303000a/3/default/abc/850.m3u8")
        );
        assert_eq!(
            cntv_variant_url(
                "https://newcntv.qcloudcdn.com/asp/hls/main/0303000a/3/default/abc/main.m3u8",
                4000
            )
            .as_deref(),
            Some("https://newcntv.qcloudcdn.com/asp/hls/4000/0303000a/3/default/abc/4000.m3u8")
        );
    }

    #[test]
    fn test_cntv_variant_url_rejects_protected_and_variant_urls() {
        // 保护流路径结构不同，不能按明文 master 改写
        assert!(cntv_variant_url(
            "https://dh5ws01.v.cntv.cn/asp/h5e/hls/main/0303000a/3/default/abc/main.m3u8",
            850
        )
        .is_none());
        // 已经是 variant，不再改写
        assert!(cntv_variant_url(
            "https://hls.cntv.lxdns.com/asp/hls/450/0303000a/3/default/abc/450.m3u8",
            850
        )
        .is_none());
        assert!(cntv_variant_url("https://example.com/video.mp4", 850).is_none());
    }

    /// 高码率路径返回低清副本（实测 1200/2000 与 450 的首分片 ETag 相同）时，
    /// 必须只保留最低档，否则会把 450 的内容当成 2000 下载。
    #[test]
    fn test_dedupe_variants_keeps_lowest_tier_per_fingerprint() {
        let found = vec![
            (2000, "u2000".to_string(), "etag:same".to_string()),
            (450, "u450".to_string(), "etag:same".to_string()),
            (850, "u850".to_string(), "etag:other".to_string()),
        ];
        assert_eq!(
            dedupe_variants(found),
            vec![(450, "u450".to_string()), (850, "u850".to_string()),]
        );
    }

    #[test]
    fn test_select_cntv_hls_url_success() {
        let info = CntvVideoInfo {
            title: Some("测试标题".to_string()),
            hls_url: Some("https://newcntv.qcloudcdn.com/asp/hls/main/0303000a/3/default/abc/main.m3u8?maxbr=2048".to_string()),
        };
        let result = select_cntv_hls_url(info).unwrap();
        assert!(result.url.contains("/asp/hls/main/"));
        assert_eq!(result.title.as_deref(), Some("测试标题"));
    }

    #[test]
    fn test_select_cntv_hls_url_no_hls() {
        let info = CntvVideoInfo {
            title: None,
            hls_url: None,
        };
        assert!(select_cntv_hls_url(info).is_err());
    }

    #[test]
    fn test_select_cntv_hls_url_protected_only() {
        let info = CntvVideoInfo {
            title: None,
            hls_url: Some("https://example.com/asp/h5e/hls/main/abc/main.m3u8".to_string()),
        };
        assert!(select_cntv_hls_url(info).is_err());
    }
}

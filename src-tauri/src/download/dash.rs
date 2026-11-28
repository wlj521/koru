//! DASH (MPD) 下载。
//!
//! 通用 MPD 只做清单校验和时长解析，真正的分片下载、音视频合并和封装
//! 交给 ffmpeg。这样不用在这里重复实现一套 DASH 解析器，也能复用 HLS
//! 路径已经验证过的进度、取消和输出文件处理逻辑。

use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use crate::download::http::{apply_media_headers, media_http_client};
use crate::download::types::DownloadResult;
use crate::task::store::TaskRow;
use crate::AppState;

/// 判断 URL / MIME 是否属于 DASH 清单。
pub(crate) fn is_dash_url(url: &str, mime_type: Option<&str>) -> bool {
    let url = url.to_ascii_lowercase();
    let path = url.split(['?', '#']).next().unwrap_or(&url);
    if path.ends_with(".mpd") || path.contains("/mpd/") {
        return true;
    }
    mime_type.is_some_and(|mime| mime.to_ascii_lowercase().contains("dash+xml"))
}

pub(crate) fn is_dash_task(task: &TaskRow) -> bool {
    is_dash_url(&task.url, task.mime_type.as_deref())
}

pub(crate) async fn download_dash_with_ffmpeg(
    state: &AppState,
    task: &TaskRow,
    destination: &Path,
    cancel: Arc<AtomicBool>,
) -> Result<DownloadResult, String> {
    if !state.ffmpeg.is_available() {
        return Err("ffmpeg 不可用，无法下载 DASH 流".to_string());
    }

    let xml = fetch_mpd(
        &task.url,
        task.platform.as_deref(),
        task.referer.as_deref(),
        task.request_headers.as_deref(),
    )
    .await?;
    let duration = parse_mpd_duration(&xml).unwrap_or(0.0);

    let fallback_cancel = Arc::clone(&cancel);
    let ffmpeg_result = crate::download::hls::download_manifest_with_ffmpeg(
        state,
        task,
        &task.url,
        destination,
        task.referer.as_deref(),
        task.request_headers.as_deref(),
        duration,
        &cancel,
        "DASH",
        "dash.part",
    )
    .await;

    match ffmpeg_result {
        Ok(result) => Ok(result),
        Err(error) if should_fallback_dash(&error) => {
            let fallback = crate::download::ytdlp::download_dash_with_yt_dlp(
                state,
                task,
                destination,
                fallback_cancel,
            )
            .await;
            match fallback {
                Ok(result) => Ok(result),
                Err(fallback_error) => {
                    Err(format!("{error}\n尝试 yt-dlp 回退也失败：{fallback_error}"))
                }
            }
        }
        Err(error) => Err(error),
    }
}

fn should_fallback_dash(error: &str) -> bool {
    if error == crate::download::types::paused_error() {
        return false;
    }
    if error.contains("ffmpeg 不可用")
        || error.contains("403")
        || error.contains("401")
        || error.contains("404")
        || error.contains("DRM")
        || error.contains("加密")
    {
        return false;
    }
    true
}

async fn fetch_mpd(
    url: &str,
    platform: Option<&str>,
    referer: Option<&str>,
    request_headers: Option<&str>,
) -> Result<String, String> {
    let client = media_http_client()?;
    let response = apply_media_headers(client.get(url), url, platform, referer, request_headers)
        .send()
        .await
        .map_err(|error| format!("获取 DASH 清单失败: {error}"))?;
    if !response.status().is_success() {
        return Err(mpd_http_error(response.status()));
    }
    let text = response
        .text()
        .await
        .map_err(|error| format!("读取 DASH 清单失败: {error}"))?;
    if !text.contains("<MPD") {
        return Err("URL 不是有效的 DASH 清单（未找到 <MPD>）".to_string());
    }
    Ok(text)
}

fn mpd_http_error(status: reqwest::StatusCode) -> String {
    match status.as_u16() {
        401 => "获取 DASH 清单失败：需要登录或令牌已失效（401）".to_string(),
        403 => "获取 DASH 清单失败：服务器拒绝访问（403），Cookie / Referer 可能已失效".to_string(),
        404 => "获取 DASH 清单失败：清单地址不存在（404）".to_string(),
        _ => format!("获取 DASH 清单失败: HTTP {status}"),
    }
}

/// 读取 MPD 的 `mediaPresentationDuration`，例如 `PT1H2M3.5S`。
pub(crate) fn parse_mpd_duration(xml: &str) -> Option<f64> {
    let marker = "mediaPresentationDuration=\"";
    let start = xml.find(marker)? + marker.len();
    let rest = &xml[start..];
    let end = rest.find('"')?;
    parse_iso8601_duration(&rest[..end])
}

fn parse_iso8601_duration(value: &str) -> Option<f64> {
    let value = value.trim().strip_prefix('P')?;
    let (date, time) = match value.split_once('T') {
        Some((date, time)) => (date, Some(time)),
        None => (value, None),
    };

    let mut seconds = 0.0;
    let mut matched = false;
    if let Some(days) = duration_component(date, 'D') {
        seconds += days * 86_400.0;
        matched = true;
    }
    if let Some(time) = time {
        for (unit, scale) in [('H', 3_600.0), ('M', 60.0), ('S', 1.0)] {
            if let Some(value) = duration_component(time, unit) {
                seconds += value * scale;
                matched = true;
            }
        }
    }
    matched.then_some(seconds)
}

fn duration_component(input: &str, unit: char) -> Option<f64> {
    let index = input.find(unit)?;
    let number: String = input[..index]
        .chars()
        .rev()
        .take_while(|ch| ch.is_ascii_digit() || *ch == '.')
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    number.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_dash_by_url_or_mime() {
        assert!(is_dash_url("https://example.com/video.mpd", None));
        assert!(is_dash_url("https://example.com/video.mpd?token=x", None));
        assert!(is_dash_url(
            "https://example.com/stream",
            Some("application/dash+xml")
        ));
        assert!(!is_dash_url("https://example.com/video.m3u8", None));
        assert!(!is_dash_url("https://example.com/video.mp4", None));
        assert!(!is_dash_url(
            "https://example.com/video.mp4?ref=other.mpd",
            None
        ));
    }

    #[test]
    fn parses_mpd_duration() {
        assert_eq!(
            parse_mpd_duration(r#"<MPD mediaPresentationDuration="PT1H2M3.5S"></MPD>"#),
            Some(3723.5)
        );
        assert_eq!(
            parse_mpd_duration(r#"<MPD mediaPresentationDuration="PT30S"></MPD>"#),
            Some(30.0)
        );
        assert_eq!(
            parse_mpd_duration(r#"<MPD mediaPresentationDuration="P0DT1M"></MPD>"#),
            Some(60.0)
        );
        assert_eq!(parse_mpd_duration("<MPD></MPD>"), None);
        assert_eq!(
            parse_mpd_duration(r#"<MPD mediaPresentationDuration="bogus"></MPD>"#),
            None
        );
    }

    #[test]
    fn explains_common_mpd_http_errors() {
        assert!(mpd_http_error(reqwest::StatusCode::FORBIDDEN).contains("Cookie"));
        assert!(mpd_http_error(reqwest::StatusCode::UNAUTHORIZED).contains("401"));
        assert!(mpd_http_error(reqwest::StatusCode::NOT_FOUND).contains("404"));
    }

    #[test]
    fn falls_back_only_for_recoverable_dash_errors() {
        assert!(should_fallback_dash(
            "ffmpeg DASH 下载失败：清单或分片格式无效"
        ));
        assert!(should_fallback_dash(
            "ffmpeg DASH 下载失败：流协议或编码不受支持"
        ));
        assert!(!should_fallback_dash(
            "ffmpeg DASH 下载失败：服务器拒绝访问（403）"
        ));
        assert!(!should_fallback_dash(
            "ffmpeg DASH 下载失败：流受 DRM 或加密保护"
        ));
        assert!(!should_fallback_dash("__paused__"));
        assert!(!should_fallback_dash("ffmpeg 不可用，无法下载 DASH 流"));
    }
}

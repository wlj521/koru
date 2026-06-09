use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::download::types::SubtitleTrack;

/// 字幕下载计划
#[derive(Debug, Clone)]
pub struct SubtitlePlan {
    pub tracks: Vec<SubtitleTrack>,
}

/// 从前端传入的参数解析字幕计划
///
/// - `subtitle_urls`: JSON 字符串，`SubtitleTrack[]`
/// - `subtitle_langs`: JSON 字符串，`string[]`（语言代码列表，为空表示全部）
pub fn parse_subtitle_plan(
    subtitle_urls: Option<&str>,
    subtitle_langs: Option<&str>,
) -> Option<SubtitlePlan> {
    let urls_json = subtitle_urls.filter(|s| !s.trim().is_empty())?;
    let all_tracks: Vec<SubtitleTrack> = serde_json::from_str(urls_json).ok()?;
    if all_tracks.is_empty() {
        return None;
    }

    // 按选中的语言过滤（为空 = 全部保留）
    let langs: Vec<String> = subtitle_langs
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();

    let tracks = if langs.is_empty() {
        all_tracks
    } else {
        all_tracks
            .into_iter()
            .filter(|t| langs.iter().any(|l| l == &t.lang))
            .collect()
    };

    if tracks.is_empty() {
        return None;
    }

    Some(SubtitlePlan { tracks })
}

/// 下载字幕文件，返回本地文件路径列表
pub async fn download_subtitles(
    plan: &SubtitlePlan,
    destination: &Path,
    cancel: Arc<AtomicBool>,
) -> Result<Vec<PathBuf>, String> {
    let client = crate::download::http::media_http_client()
        .map_err(|e| format!("create subtitle http client: {e}"))?;

    let stem = destination
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("subtitle");
    let parent = destination.parent().unwrap_or(Path::new("."));

    let mut files = Vec::new();

    for track in &plan.tracks {
        if cancel.load(Ordering::SeqCst) {
            break;
        }

        let ext = match track.format.as_str() {
            "vtt" => "vtt",
            "srt" => "srt",
            "ass" | "ssa" => "ass",
            _ => "srt",
        };
        let filename = format!("{stem}.{lang}.{ext}", lang = track.lang);
        let output_path = parent.join(&filename);

        match download_single_subtitle(&client, &track.url, &output_path).await {
            Ok(()) => {
                files.push(output_path);
            }
            Err(err) => {
                // 单个字幕下载失败不阻塞其他字幕
                eprintln!(
                    "subtitle download failed for {}: {err}",
                    track.lang
                );
            }
        }
    }

    Ok(files)
}

async fn download_single_subtitle(
    client: &reqwest::Client,
    url: &str,
    output: &Path,
) -> Result<(), String> {
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("request: {e}"))?;

    if !response.status().is_success() {
        return Err(format!("HTTP {}", response.status()));
    }

    let bytes = response
        .bytes()
        .await
        .map_err(|e| format!("read body: {e}"))?;

    tokio::fs::write(output, &bytes)
        .await
        .map_err(|e| format!("write file: {e}"))?;

    Ok(())
}

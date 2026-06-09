#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::download::types::SubtitleTrack;
use crate::download::http::media_http_client;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SubtitleMode {
    Standalone,
    Embed,
    Both,
}

impl SubtitleMode {
    pub fn from_str_opt(s: Option<&str>) -> Option<Self> {
        match s {
            Some("standalone") => Some(Self::Standalone),
            Some("embed") => Some(Self::Embed),
            Some("both") => Some(Self::Both),
            _ => None,
        }
    }

    pub fn needs_file(self) -> bool {
        matches!(self, Self::Standalone | Self::Both)
    }

    pub fn needs_embed(self) -> bool {
        matches!(self, Self::Embed | Self::Both)
    }
}

pub(crate) struct SubtitleDownloadPlan {
    pub tracks: Vec<SubtitleTrack>,
    pub mode: SubtitleMode,
    pub selected_langs: Vec<String>,
}

impl SubtitleDownloadPlan {
    pub fn filtered_tracks(&self) -> Vec<&SubtitleTrack> {
        if self.selected_langs.is_empty() {
            self.tracks.iter().collect()
        } else {
            self.tracks
                .iter()
                .filter(|t| self.selected_langs.iter().any(|l| l == &t.lang))
                .collect()
        }
    }
}

pub(crate) fn parse_subtitle_plan(
    subtitle_urls: Option<&str>,
    subtitle_mode: Option<&str>,
    subtitle_langs: Option<&str>,
) -> Option<SubtitleDownloadPlan> {
    let mode = SubtitleMode::from_str_opt(subtitle_mode)?;
    let tracks: Vec<SubtitleTrack> =
        serde_json::from_str(subtitle_urls?).ok()?;
    if tracks.is_empty() {
        return None;
    }
    let selected_langs: Vec<String> = subtitle_langs
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();
    Some(SubtitleDownloadPlan {
        tracks,
        mode,
        selected_langs,
    })
}

pub(crate) async fn download_subtitles(
    plan: &SubtitleDownloadPlan,
    destination: &Path,
    cancel: Arc<AtomicBool>,
) -> Result<Vec<PathBuf>, String> {
    let client = media_http_client()?;
    let mut downloaded_files = Vec::new();

    let stem = destination
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy();
    let parent = destination.parent().unwrap_or(Path::new("."));

    for track in plan.filtered_tracks() {
        if cancel.load(Ordering::Relaxed) {
            break;
        }

        let ext = match track.format.as_str() {
            "ass" => "ass",
            "vtt" => "vtt",
            _ => "srt",
        };
        let output_path = parent.join(format!("{}.{}.{}", stem, track.lang, ext));

        let response = client
            .get(&track.url)
            .send()
            .await
            .map_err(|e| format!("subtitle fetch {}: {e}", track.lang))?;

        if !response.status().is_success() {
            eprintln!("subtitle {} returned HTTP {}", track.lang, response.status());
            continue;
        }

        let body = response
            .text()
            .await
            .map_err(|e| format!("subtitle read {}: {e}", track.lang))?;

        let converted = match track.format.as_str() {
            "bilibili-json" => bilibili_json_to_srt(&body),
            "json3" => youtube_json3_to_srt(&body),
            "vtt" if ext == "srt" => Ok(vtt_to_srt(&body)),
            _ => Ok(body),
        };

        match converted {
            Ok(content) => {
                tokio::fs::write(&output_path, content.as_bytes())
                    .await
                    .map_err(|e| format!("subtitle write {}: {e}", track.lang))?;
                downloaded_files.push(output_path);
            }
            Err(e) => {
                eprintln!("subtitle convert {} failed: {e}", track.lang);
            }
        }
    }

    Ok(downloaded_files)
}

// ---------------------------------------------------------------------------
// Format conversions
// ---------------------------------------------------------------------------

fn format_srt_time(seconds: f64) -> String {
    let total_ms = (seconds * 1000.0).round() as u64;
    let h = total_ms / 3_600_000;
    let m = (total_ms % 3_600_000) / 60_000;
    let s = (total_ms % 60_000) / 1000;
    let ms = total_ms % 1000;
    format!("{h:02}:{m:02}:{s:02},{ms:03}")
}

pub(crate) fn bilibili_json_to_srt(json: &str) -> Result<String, String> {
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("parse bilibili json: {e}"))?;

    let body = value["body"]
        .as_array()
        .ok_or("missing body array in bilibili subtitle json")?;

    let mut srt = String::new();
    for (i, item) in body.iter().enumerate() {
        let from = item["from"].as_f64().unwrap_or(0.0);
        let to = item["to"].as_f64().unwrap_or(0.0);
        let content = item["content"].as_str().unwrap_or("");

        srt.push_str(&format!("{}\n", i + 1));
        srt.push_str(&format!(
            "{} --> {}\n",
            format_srt_time(from),
            format_srt_time(to)
        ));
        srt.push_str(content);
        srt.push_str("\n\n");
    }
    Ok(srt)
}

pub(crate) fn youtube_json3_to_srt(json: &str) -> Result<String, String> {
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("parse youtube json3: {e}"))?;

    let events = value["events"]
        .as_array()
        .ok_or("missing events array in youtube json3")?;

    let mut srt = String::new();
    let mut index = 0u64;

    for event in events {
        let start_ms = event["tStartMs"].as_u64().unwrap_or(0);
        let duration_ms = event["dDurationMs"].as_u64().unwrap_or(0);
        let segs = match event["segs"].as_array() {
            Some(s) => s,
            None => continue,
        };

        let text: String = segs
            .iter()
            .filter_map(|seg| seg["utf8"].as_str())
            .collect::<Vec<_>>()
            .join("");

        let text = text.trim();
        if text.is_empty() || text == "\n" {
            continue;
        }

        index += 1;
        let from = start_ms as f64 / 1000.0;
        let to = (start_ms + duration_ms) as f64 / 1000.0;

        srt.push_str(&format!("{index}\n"));
        srt.push_str(&format!(
            "{} --> {}\n",
            format_srt_time(from),
            format_srt_time(to)
        ));
        srt.push_str(text);
        srt.push_str("\n\n");
    }
    Ok(srt)
}

pub(crate) fn vtt_to_srt(vtt: &str) -> String {
    let mut srt = String::new();
    let mut index = 0u64;
    let mut in_cue = false;
    let mut text_buf = String::new();
    let mut time_line = String::new();

    for line in vtt.lines() {
        let trimmed = line.trim();

        if trimmed.is_empty() || trimmed == "WEBVTT" || trimmed.starts_with("NOTE") || trimmed.starts_with("Kind:") || trimmed.starts_with("Language:") || trimmed.starts_with("Style:") || trimmed.starts_with("::cue") || trimmed.starts_with('#') {
            if in_cue && !text_buf.is_empty() {
                index += 1;
                srt.push_str(&format!("{index}\n"));
                let converted_time = time_line.replace('.', ",");
                srt.push_str(&converted_time);
                srt.push('\n');
                srt.push_str(text_buf.trim_end());
                srt.push_str("\n\n");
            }
            in_cue = false;
            time_line.clear();
            text_buf.clear();
            continue;
        }

        if trimmed.contains("-->") {
            time_line = trimmed.to_string();
            in_cue = true;
            continue;
        }

        if in_cue {
            if text_buf.is_empty() && !trimmed.contains("-->") && !trimmed.chars().all(|c| c.is_ascii_digit()) {
                text_buf.push_str(trimmed);
            } else if !text_buf.is_empty() {
                text_buf.push('\n');
                text_buf.push_str(trimmed);
            } else {
                text_buf.push_str(trimmed);
            }
        }
    }

    if in_cue && !text_buf.is_empty() {
        index += 1;
        srt.push_str(&format!("{index}\n"));
        let converted_time = time_line.replace('.', ",");
        srt.push_str(&converted_time);
        srt.push('\n');
        srt.push_str(text_buf.trim_end());
        srt.push_str("\n\n");
    }

    srt
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_srt_time() {
        assert_eq!(format_srt_time(0.0), "00:00:00,000");
        assert_eq!(format_srt_time(61.5), "00:01:01,500");
        assert_eq!(format_srt_time(3661.123), "01:01:01,123");
    }

    #[test]
    fn test_bilibili_json_to_srt() {
        let json = r#"{"body":[{"from":1.0,"to":3.0,"content":"Hello"},{"from":4.0,"to":6.5,"content":"World"}]}"#;
        let srt = bilibili_json_to_srt(json).unwrap();
        assert!(srt.contains("Hello"));
        assert!(srt.contains("World"));
        assert!(srt.contains("00:00:01,000 --> 00:00:03,000"));
    }

    #[test]
    fn test_vtt_to_srt() {
        let vtt = "WEBVTT\n\n00:00:01.000 --> 00:00:03.000\nHello\n\n00:00:04.000 --> 00:00:06.500\nWorld\n\n";
        let srt = vtt_to_srt(vtt);
        assert!(srt.contains("00:00:01,000 --> 00:00:03,000"));
        assert!(srt.contains("Hello"));
        assert!(srt.contains("World"));
    }
}

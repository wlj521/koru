use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::process::Stdio;

use serde::Serialize;
use tauri::Emitter;
use tokio::process::Command;

const VIDEO_EXTENSIONS: &[&str] = &[
    "mp4", "mkv", "avi", "mov", "wmv", "flv", "webm", "ts", "m4v", "m3u8",
];

/// 视频播放器文件授权的会话标识。窗口关闭时用它撤销整批授权。
/// 只有视频播放器会调用 `collect_video_files`（音频播放器用任务自带路径）。
pub(crate) const PLAYER_SERVABLE_SESSION: &str = "video-player";

#[derive(Debug, Clone, Serialize)]
pub(crate) struct AudioTask {
    pub id: i64,
    pub file_name: String,
    pub file_path: String,
    pub source: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct VideoTask {
    pub id: i64,
    pub file_name: String,
    pub file_path: String,
    pub source: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct VideoFile {
    pub file_name: String,
    pub file_path: String,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct VideoInfo {
    pub file_name: String,
    pub file_path: String,
    pub file_size: u64,
    pub duration: f64,
    pub width: u64,
    pub height: u64,
    pub frame_rate: f64,
    pub video_codec: String,
    pub audio_codec: String,
    pub bit_rate: u64,
    pub format_name: String,
}

pub(crate) fn is_video_path(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| {
            VIDEO_EXTENSIONS
                .iter()
                .any(|allowed| extension.eq_ignore_ascii_case(allowed))
        })
        .unwrap_or(false)
}

fn collect_video_paths(paths: Vec<String>) -> Vec<VideoFile> {
    let mut queue: VecDeque<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
    let mut seen = HashSet::new();
    let mut seen_directories = HashSet::new();
    let mut files = Vec::new();

    while let Some(path) = queue.pop_front() {
        if path.is_dir() {
            let directory_key = path
                .canonicalize()
                .unwrap_or_else(|_| path.clone())
                .to_string_lossy()
                .to_lowercase();
            if !seen_directories.insert(directory_key) {
                continue;
            }
            if let Ok(entries) = std::fs::read_dir(&path) {
                for entry in entries.flatten() {
                    queue.push_back(entry.path());
                }
            }
            continue;
        }

        if !path.is_file() || !is_video_path(&path) {
            continue;
        }

        let file_path = path.to_string_lossy().into_owned();
        if !seen.insert(file_path.to_lowercase()) {
            continue;
        }

        let file_name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| file_path.clone());
        files.push(VideoFile {
            file_name,
            file_path,
        });
    }

    files.sort_by(|left, right| {
        left.file_name
            .to_lowercase()
            .cmp(&right.file_name.to_lowercase())
    });
    files
}

fn parse_fraction(value: Option<&str>) -> f64 {
    let Some(value) = value else { return 0.0 };
    if let Some((numerator, denominator)) = value.split_once('/') {
        let numerator = numerator.parse::<f64>().unwrap_or(0.0);
        let denominator = denominator.parse::<f64>().unwrap_or(0.0);
        if denominator == 0.0 {
            return 0.0;
        }
        return numerator / denominator;
    }
    value.parse::<f64>().unwrap_or(0.0)
}

#[tauri::command]
pub(crate) async fn open_player_window(
    app: tauri::AppHandle,
    file_path: String,
) -> Result<(), String> {
    use tauri::Manager;

    let label = "player";
    if let Some(window) = app.get_webview_window(label) {
        let _ = window.show();
        let _ = window.set_focus();
        let _ = app.emit("player-load-file", &file_path);
        return Ok(());
    }

    let encoded = urlencoding::encode(&file_path);
    let url = format!("index.html?mode=player&file={encoded}");

    let window = tauri::WebviewWindowBuilder::new(&app, label, tauri::WebviewUrl::App(url.into()))
        .title("Koru 播放器")
        .inner_size(700.0, 440.0)
        .min_inner_size(500.0, 340.0)
        .resizable(true)
        .center()
        .focused(true)
        .build()
        .map_err(|e| format!("open player window: {e}"))?;

    if let Ok(resource_dir) = app.path().resource_dir() {
        let icon_path = resource_dir.join("icons/tarui-desktop-64.png");
        if let Ok(icon) = tauri::image::Image::from_path(&icon_path) {
            let _ = window.set_icon(icon);
        }
    }

    Ok(())
}

#[tauri::command]
pub(crate) async fn list_audio_tasks(
    state: tauri::State<'_, crate::AppState>,
) -> Result<Vec<AudioTask>, String> {
    use crate::download::types::TaskStatus;
    use crate::utils::mutex::SafeLock;
    use crate::utils::path::task_file_path;

    let extensions = ["mp3", "aac", "wav", "flac", "ogg", "m4a", "wma"];
    let store = state.store.safe_lock();
    let all_tasks = store.list_tasks().map_err(|e| e.to_string())?;

    let audio_tasks: Vec<AudioTask> = all_tasks
        .into_iter()
        .filter(|t| {
            t.status == TaskStatus::Completed
                && t.filename
                    .rsplit('.')
                    .next()
                    .map(|ext: &str| extensions.contains(&ext.to_lowercase().as_str()))
                    .unwrap_or(false)
        })
        .map(|t| {
            let path = task_file_path(&t);
            AudioTask {
                id: t.id,
                file_name: t.filename.clone(),
                file_path: path.to_string_lossy().into_owned(),
                source: t.platform.unwrap_or_default(),
                created_at: t.created_at,
            }
        })
        .collect();

    Ok(audio_tasks)
}

#[tauri::command]
pub(crate) async fn list_video_tasks(
    state: tauri::State<'_, crate::AppState>,
) -> Result<Vec<VideoTask>, String> {
    use crate::download::types::TaskStatus;
    use crate::utils::mutex::SafeLock;
    use crate::utils::path::task_file_path;

    let store = state.store.safe_lock();
    let all_tasks = store.list_tasks().map_err(|error| error.to_string())?;

    Ok(all_tasks
        .into_iter()
        .filter_map(|task| {
            if task.status != TaskStatus::Completed || !is_video_path(Path::new(&task.filename)) {
                return None;
            }
            let path = task_file_path(&task);
            if !path.is_file() {
                return None;
            }
            Some(VideoTask {
                id: task.id,
                file_name: task.filename,
                file_path: path.to_string_lossy().into_owned(),
                source: task.platform.unwrap_or_default(),
                created_at: task.created_at,
            })
        })
        .collect())
}

#[tauri::command]
pub(crate) async fn collect_video_files(
    paths: Vec<String>,
    state: tauri::State<'_, crate::AppState>,
) -> Result<Vec<VideoFile>, String> {
    let files = tokio::task::spawn_blocking(move || collect_video_paths(paths))
        .await
        .map_err(|error| format!("scan video files: {error}"))?;
    // 用户通过原生文件对话框主动选中的视频，登记为可播放，否则 /serve 会拒绝。
    // 这是**会话级**授权：选一个文件夹会递归登记其中所有视频，若永久有效，
    // 等于把整个目录永久暴露给 loopback 端口。播放器关闭时撤销。
    state.allow_servable_session(
        PLAYER_SERVABLE_SESSION,
        files
            .iter()
            .map(|file| std::path::Path::new(&file.file_path)),
    );
    Ok(files)
}

#[tauri::command]
pub(crate) async fn probe_video_info(
    file_path: String,
    state: tauri::State<'_, crate::AppState>,
) -> Result<VideoInfo, String> {
    let path = PathBuf::from(&file_path);
    if !path.is_file() {
        return Err("视频文件不存在".to_string());
    }

    let ffprobe = crate::media::ffmpeg::ffprobe_path_from(state.ffmpeg.binary());
    let mut command = Command::new(ffprobe);
    command.args([
        "-v",
        "error",
        "-show_streams",
        "-show_format",
        "-of",
        "json",
        &file_path,
    ]);
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(target_os = "windows")]
    command.creation_flags(0x08000000);

    let output = command
        .output()
        .await
        .map_err(|error| format!("运行 ffprobe 失败: {error}"))?;
    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr);
        return Err(format!("读取视频信息失败: {}", message.trim()));
    }

    let value: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("解析视频信息失败: {error}"))?;
    let streams = value
        .get("streams")
        .and_then(serde_json::Value::as_array)
        .cloned()
        .unwrap_or_default();
    let video_stream = streams
        .iter()
        .find(|stream| stream.get("codec_type").and_then(|value| value.as_str()) == Some("video"));
    let audio_stream = streams
        .iter()
        .find(|stream| stream.get("codec_type").and_then(|value| value.as_str()) == Some("audio"));
    let format = value.get("format");

    let codec_name = |stream: Option<&serde_json::Value>| {
        stream
            .and_then(|value| {
                value
                    .get("codec_long_name")
                    .and_then(|value| value.as_str())
            })
            .or_else(|| {
                stream.and_then(|value| value.get("codec_name").and_then(|value| value.as_str()))
            })
            .unwrap_or("未知")
            .to_string()
    };

    let frame_rate = video_stream
        .and_then(|stream| {
            stream
                .get("avg_frame_rate")
                .and_then(|value| value.as_str())
        })
        .map(|value| parse_fraction(Some(value)))
        .filter(|value| *value > 0.0)
        .unwrap_or_else(|| {
            parse_fraction(
                video_stream
                    .and_then(|stream| stream.get("r_frame_rate"))
                    .and_then(|value| value.as_str()),
            )
        });

    let parse_number = |value: Option<&serde_json::Value>| {
        value
            .and_then(|value| value.as_str())
            .and_then(|value| value.parse::<f64>().ok())
            .unwrap_or(0.0)
    };
    let parse_u64 = |value: Option<&serde_json::Value>| {
        value
            .and_then(|value| value.as_str())
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(0)
    };

    Ok(VideoInfo {
        file_name: path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| file_path.clone()),
        file_path,
        file_size: std::fs::metadata(&path)
            .map(|metadata| metadata.len())
            .unwrap_or(0),
        duration: parse_number(format.and_then(|value| value.get("duration"))),
        width: video_stream
            .and_then(|stream| stream.get("width"))
            .and_then(|value| value.as_u64())
            .unwrap_or(0),
        height: video_stream
            .and_then(|stream| stream.get("height"))
            .and_then(|value| value.as_u64())
            .unwrap_or(0),
        frame_rate,
        video_codec: codec_name(video_stream),
        audio_codec: codec_name(audio_stream),
        bit_rate: parse_u64(format.and_then(|value| value.get("bit_rate"))),
        format_name: format
            .and_then(|value| value.get("format_long_name"))
            .and_then(|value| value.as_str())
            .or_else(|| {
                format
                    .and_then(|value| value.get("format_name"))
                    .and_then(|value| value.as_str())
            })
            .unwrap_or("未知")
            .to_string(),
    })
}

#[tauri::command]
pub(crate) async fn open_video_player(
    app: tauri::AppHandle,
    file_path: String,
) -> Result<(), String> {
    use tauri::Manager;

    let label = "video-player";
    if let Some(window) = app.get_webview_window(label) {
        let _ = window.show();
        let _ = window.set_focus();
        let _ = app.emit("video-player-load-file", &file_path);
        return Ok(());
    }

    let encoded = urlencoding::encode(&file_path);
    let url = format!("index.html?mode=video-player&file={encoded}");

    let window = tauri::WebviewWindowBuilder::new(&app, label, tauri::WebviewUrl::App(url.into()))
        .title("Koru 视频播放器")
        .inner_size(1280.0, 720.0)
        .min_inner_size(800.0, 480.0)
        .resizable(true)
        .decorations(false)
        .center()
        .focused(true)
        .build()
        .map_err(|e| format!("open video player window: {e}"))?;

    if let Ok(resource_dir) = app.path().resource_dir() {
        let icon_path = resource_dir.join("icons/tarui-desktop-64.png");
        if let Ok(icon) = tauri::image::Image::from_path(&icon_path) {
            let _ = window.set_icon(icon);
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{is_video_path, parse_fraction};
    use std::path::Path;

    #[test]
    fn recognizes_video_extensions_case_insensitively() {
        assert!(is_video_path(Path::new("movie.MP4")));
        assert!(is_video_path(Path::new("clip.webm")));
        assert!(!is_video_path(Path::new("cover.png")));
    }

    #[test]
    fn parses_frame_rate_fraction() {
        assert!((parse_fraction(Some("30000/1001")) - 29.970).abs() < 0.001);
        assert_eq!(parse_fraction(Some("25/1")), 25.0);
        assert_eq!(parse_fraction(Some("0/0")), 0.0);
    }
}

//! 导入本地视频：只记录原文件路径，不复制、不移动文件。

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::player::commands::is_video_path;
use crate::utils::mutex::SafeLock;
use crate::utils::path::task_file_path;
use crate::AppState;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SkippedImport {
    pub path: String,
    pub reason: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ImportSummary {
    pub imported: usize,
    pub skipped: Vec<SkippedImport>,
}

#[tauri::command]
pub(crate) async fn import_local_videos(
    paths: Vec<String>,
    state: tauri::State<'_, AppState>,
) -> Result<ImportSummary, String> {
    let app_state = state.inner().clone();
    tokio::task::spawn_blocking(move || import_paths(&app_state, paths))
        .await
        .map_err(|error| format!("import task join: {error}"))?
}

fn import_paths(state: &AppState, paths: Vec<String>) -> Result<ImportSummary, String> {
    let existing = {
        let store = state.store.safe_lock();
        store.list_tasks()?
    };
    let mut seen: HashSet<String> = existing
        .iter()
        .map(|task| normalize_key(&task_file_path(task)))
        .collect();

    let mut summary = ImportSummary {
        imported: 0,
        skipped: Vec::new(),
    };
    let mut servable = Vec::new();

    for raw in paths {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }

        let path = PathBuf::from(trimmed);
        if !path.is_file() {
            summary.skipped.push(SkippedImport {
                path: trimmed.to_string(),
                reason: "文件不存在".to_string(),
            });
            continue;
        }
        if !is_video_path(&path) || is_playlist(&path) {
            summary.skipped.push(SkippedImport {
                path: trimmed.to_string(),
                reason: "不是可导入的视频文件".to_string(),
            });
            continue;
        }

        let key = normalize_key(&path);
        if !seen.insert(key.clone()) {
            summary.skipped.push(SkippedImport {
                path: trimmed.to_string(),
                reason: "已经在列表中".to_string(),
            });
            continue;
        }

        let filename = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let save_path = path
            .parent()
            .map(|parent| parent.to_string_lossy().into_owned())
            .unwrap_or_default();
        let size = std::fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0);
        let mime = video_mime_type(&path);
        let path_string = path.to_string_lossy().into_owned();

        let inserted = {
            let store = state.store.safe_lock();
            store.insert_imported_task(&path_string, &filename, &save_path, size, mime)
        };

        match inserted {
            Ok(_) => {
                summary.imported += 1;
                servable.push(path);
            }
            Err(error) => {
                seen.remove(&key);
                summary.skipped.push(SkippedImport {
                    path: path_string,
                    reason: error,
                });
            }
        }
    }

    if !servable.is_empty() {
        state.allow_servable_many(servable.iter().map(|path| path.as_path()));
    }
    if summary.imported > 0 {
        state.emit_tasks_changed();
    }

    Ok(summary)
}

fn normalize_key(path: &Path) -> String {
    let resolved = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let text = resolved.to_string_lossy().into_owned();
    #[cfg(windows)]
    {
        text.to_lowercase()
    }
    #[cfg(not(windows))]
    {
        text
    }
}

fn is_playlist(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("m3u8"))
}

fn video_mime_type(path: &Path) -> Option<&'static str> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    match extension.as_str() {
        "mp4" | "m4v" => Some("video/mp4"),
        "mkv" => Some("video/x-matroska"),
        "webm" => Some("video/webm"),
        "mov" => Some("video/quicktime"),
        "avi" => Some("video/x-msvideo"),
        "flv" => Some("video/x-flv"),
        "ts" => Some("video/mp2t"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{is_playlist, normalize_key};
    use std::path::Path;

    #[test]
    fn treats_m3u8_as_playlist() {
        assert!(is_playlist(Path::new("playlist.M3U8")));
        assert!(!is_playlist(Path::new("movie.mp4")));
    }

    #[test]
    fn normalizes_missing_paths_without_panicking() {
        let key = normalize_key(Path::new("C:/definitely-missing/koru.mp4"));
        assert!(key.contains("koru.mp4"));
    }
}

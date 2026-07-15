use serde::Serialize;
use tauri::Emitter;

#[derive(Debug, Clone, Serialize)]
pub(crate) struct AudioTask {
    pub id: i64,
    pub file_name: String,
    pub file_path: String,
    pub source: String,
    pub created_at: String,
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

#[derive(Debug, Clone, Serialize)]
pub(crate) struct VideoPlayerInfo {
    pub id: i64,
    pub file_name: String,
    pub file_path: String,
    pub format: String,
    pub subtitles: Vec<SubtitleInfo>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct SubtitleInfo {
    pub lang: String,
    pub url: String,
}

#[tauri::command]
pub(crate) async fn open_video_player(
    app: tauri::AppHandle,
    file_path: String,
    subtitles_json: Option<String>,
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
        .inner_size(960.0, 600.0)
        .min_inner_size(640.0, 480.0)
        .resizable(true)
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

#[tauri::command]
pub(crate) async fn list_video_tasks(
    state: tauri::State<'_, crate::AppState>,
) -> Result<Vec<AudioTask>, String> {
    use crate::download::types::TaskStatus;
    use crate::utils::mutex::SafeLock;
    use crate::utils::path::task_file_path;

    let extensions = ["mp4", "mkv", "webm", "avi", "mov", "wmv", "flv", "ts", "m4v"];
    let store = state.store.safe_lock();
    let all_tasks = store.list_tasks().map_err(|e| e.to_string())?;

    let video_tasks: Vec<AudioTask> = all_tasks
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

    Ok(video_tasks)
}

use axum::{
    extract::{State, Query},
    http::{header, StatusCode},
    response::sse::{Event, Sse},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::convert::Infallible;
use tokio::sync::broadcast;
use tower_http::cors::CorsLayer;

use crate::utils::mutex::SafeLock;
use crate::{
    is_youtube_media_url, is_youtube_page_url, open_download_request_window,
    queue_pending_download, remove_pending_download, AppState, PendingDownload,
};

#[derive(Clone)]
struct DesktopApiState {
    app: tauri::AppHandle,
    state: AppState,
    file_types_tx: broadcast::Sender<()>,
}

#[derive(Debug, Deserialize)]
struct DownloadRequest {
    url: String,
    filename: Option<String>,
    save_path: Option<String>,
    platform: Option<String>,
    #[serde(rename = "pageUrl")]
    page_url: Option<String>,
    #[serde(rename = "audioUrl")]
    audio_url: Option<String>,
    #[serde(rename = "requestHeaders")]
    request_headers: Option<HashMap<String, String>>,
    #[serde(rename = "audioRequestHeaders")]
    audio_request_headers: Option<HashMap<String, String>>,
    #[serde(rename = "formatSelector")]
    format_selector: Option<String>,
    #[serde(rename = "outputFormat")]
    output_format: Option<String>,
    #[serde(rename = "contentLength")]
    content_length: Option<u64>,
    referer: Option<String>,
    #[serde(rename = "subtitleUrls")]
    subtitle_urls: Option<String>,
    #[serde(rename = "subtitleLangs")]
    subtitle_langs: Option<String>,
}

#[derive(Debug, Serialize)]
struct DownloadResponse {
    id: i64,
    status: &'static str,
}

pub async fn start_server(port: u16, state: AppState, app_handle: tauri::AppHandle) -> String {
    let app = Router::new()
        .route("/health", get(health_check))
        .route("/serve", get(serve_file))
        .route("/download", post(create_download))
        .route("/tasks", get(list_tasks))
        .route("/api/file-types", get(get_file_types))
        .route("/api/events", get(sse_handler))
        .layer(CorsLayer::permissive())
        .with_state(DesktopApiState {
            file_types_tx: state.file_types_tx.clone(),
            app: app_handle,
            state,
        });

    let addr = format!("127.0.0.1:{port}");
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("failed to bind address");

    let port_path = std::env::temp_dir().join("koru-port.txt");
    let _ = std::fs::write(&port_path, port.to_string());

    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    addr
}

async fn health_check() -> &'static str {
    "ok"
}

async fn get_file_types() -> Json<serde_json::Value> {
    let config = crate::file_types::load_config();
    Json(serde_json::json!({
        "file_types": config.file_types,
        "intercept_enabled": config.intercept_enabled,
    }))
}

async fn create_download(
    State(api): State<DesktopApiState>,
    Json(payload): Json<DownloadRequest>,
) -> impl IntoResponse {
    let has_bilibili_pair = matches!(payload.platform.as_deref(), Some("bilibili"))
        && payload
            .audio_url
            .as_ref()
            .is_some_and(|value| !value.trim().is_empty());
    let page_url = payload.page_url.clone();
    let referer = payload.referer.or_else(|| page_url.clone());
    let url = if matches!(payload.platform.as_deref(), Some("youtube")) {
        if is_youtube_media_url(&payload.url) {
            payload.url
        } else {
            page_url
                .clone()
                .filter(|value| is_youtube_page_url(value))
                .unwrap_or(payload.url)
        }
    } else if matches!(payload.platform.as_deref(), Some("bilibili")) && !has_bilibili_pair {
        payload
            .page_url
            .filter(|value| {
                value.contains("bilibili.com/video/")
                    || value.contains("bilibili.com/bangumi/play/")
            })
            .unwrap_or(payload.url)
    } else {
        payload.url
    };

    let request_id = uuid::Uuid::new_v4().to_string();
    let pending = PendingDownload {
        id: request_id.clone(),
        url,
        filename: payload.filename,
        save_path: payload.save_path,
        platform: payload.platform,
        page_url,
        audio_url: payload.audio_url,
        referer,
        request_headers: payload.request_headers,
        audio_request_headers: payload.audio_request_headers,
        format_selector: payload.format_selector,
        output_format: payload.output_format,
        content_length: payload.content_length,
        subtitle_urls: payload.subtitle_urls,
        subtitle_langs: payload.subtitle_langs,
    };
    queue_pending_download(&api.state, pending);

    match open_download_request_window(&api.app, &request_id) {
        Ok(()) => (
            StatusCode::OK,
            Json(DownloadResponse {
                id: 0,
                status: "ok",
            }),
        )
            .into_response(),
        Err(error) => {
            remove_pending_download(&api.state, &request_id);
            (StatusCode::BAD_REQUEST, error).into_response()
        }
    }
}

#[derive(Debug, Serialize)]
struct ProgressItem {
    id: i64,
    filename: String,
    total_size: u64,
    downloaded_size: u64,
    status: String,
    // Real-time progress fields (from in-memory yt-dlp parsing)
    phase: String,         // "downloading_video", "downloading_audio", "merging", "completed", "failed"
    percent: f64,          // 0.0 ~ 100.0
    speed: String,         // e.g. "5.6MiB/s"
    eta: String,           // e.g. "00:08"
    message: String,       // last yt-dlp output line
}

/// GET /tasks — returns all tasks with download progress info
/// The browser extension polls this to show download progress
async fn list_tasks(
    State(api): State<DesktopApiState>,
) -> impl IntoResponse {
    let tasks = api
        .state
        .store
        .lock()
        .unwrap()
        .list_tasks()
        .unwrap_or_default();

    // Merge with real-time progress from yt-dlp stderr parsing
    let realtime = api.state.task_progress.safe_lock();

    let progress: Vec<ProgressItem> = tasks
        .into_iter()
        .map(|task| {
            let live = realtime.get(&task.id);
            ProgressItem {
                id: task.id,
                filename: task.filename.clone(),
                total_size: live.map(|p| p.total_bytes).unwrap_or(task.total_size),
                downloaded_size: task.downloaded_size.max(
                    live.map(|p| p.downloaded_bytes).unwrap_or(0)
                ),
                status: format!("{:?}", task.status).to_lowercase(),
                phase: live.map(|p| p.phase.clone()).unwrap_or_else(|| {
                    match task.status {
                        crate::download::types::TaskStatus::Completed => "completed".to_string(),
                        crate::download::types::TaskStatus::Downloading => "downloading_video".to_string(),
                        crate::download::types::TaskStatus::Failed => "failed".to_string(),
                        crate::download::types::TaskStatus::Paused => "paused".to_string(),
                        crate::download::types::TaskStatus::Pending => "pending".to_string(),
                    }
                }),
                percent: live.map(|p| p.percent).unwrap_or(0.0),
                speed: live.map(|p| p.speed.clone()).unwrap_or_default(),
                eta: live.map(|p| p.eta.clone()).unwrap_or_default(),
                message: live.map(|p| p.message.clone()).unwrap_or_default(),
            }
        })
        .collect();

    Json(progress)
}

/// GET /api/events — SSE stream for file type change notifications
async fn sse_handler(
    State(api): State<DesktopApiState>,
) -> Sse<impl futures_util::Stream<Item = Result<Event, Infallible>>> {
    let mut rx = api.file_types_tx.subscribe();
    let stream = async_stream::stream! {
        loop {
            match rx.recv().await {
                Ok(()) => yield Ok(Event::default().event("file_types_changed").data("")),
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    };
    Sse::new(stream).keep_alive(
        axum::response::sse::KeepAlive::new()
            .interval(std::time::Duration::from_secs(15))
            .text("ping"),
    )
}

/// GET /serve?path=<file_path> — serve a local file (used by player for audio)
async fn serve_file(Query(params): Query<std::collections::HashMap<String, String>>) -> impl IntoResponse {
    let Some(path) = params.get("path") else {
        return (StatusCode::BAD_REQUEST, "missing path parameter").into_response();
    };
    let path = std::path::PathBuf::from(path);
    if !path.exists() || !path.is_file() {
        return (StatusCode::NOT_FOUND, "file not found").into_response();
    }
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let mime = match ext.as_str() {
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "flac" => "audio/flac",
        "aac" | "m4a" => "audio/aac",
        "ogg" => "audio/ogg",
        "wma" => "audio/x-ms-wma",
        "mp4" => "video/mp4",
        "mkv" => "video/x-matroska",
        "webm" => "video/webm",
        _ => "application/octet-stream",
    };
    match tokio::fs::read(&path).await {
        Ok(bytes) => (
            [(header::CONTENT_TYPE, mime.to_string()), (header::ACCESS_CONTROL_ALLOW_ORIGIN, "*".to_string())],
            bytes,
        ).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, format!("read error: {e}")).into_response(),
    }
}

/// Broadcast file_types_changed to all connected SSE clients (called from lib.rs)
pub fn notify_file_types_changed(tx: &broadcast::Sender<()>) {
    let _ = tx.send(());
}

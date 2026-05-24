use axum::{
    extract::State,
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tower_http::cors::CorsLayer;

use crate::{
    is_youtube_media_url, is_youtube_page_url, open_download_request_window,
    queue_pending_download, remove_pending_download, AppState, PendingDownload,
};

#[derive(Clone)]
struct DesktopApiState {
    app: tauri::AppHandle,
    state: AppState,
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
    #[serde(rename = "contentLength")]
    content_length: Option<u64>,
    referer: Option<String>,
}

#[derive(Debug, Serialize)]
struct DownloadResponse {
    id: i64,
    status: &'static str,
}

pub async fn start_server(port: u16, state: AppState, app_handle: tauri::AppHandle) -> String {
    let app = Router::new()
        .route("/health", get(health_check))
        .route("/download", post(create_download))
        .layer(CorsLayer::permissive())
        .with_state(DesktopApiState {
            app: app_handle,
            state,
        });

    let addr = format!("127.0.0.1:{port}");
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("failed to bind address");

    let port_path = std::env::temp_dir().join("video-tool-port.txt");
    let _ = std::fs::write(&port_path, port.to_string());

    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    addr
}

async fn health_check() -> &'static str {
    "ok"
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
        content_length: payload.content_length,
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

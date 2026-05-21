use axum::{
    extract::State,
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use tower_http::cors::CorsLayer;

use crate::{create_download_task, AppState};

#[derive(Debug, Deserialize)]
struct DownloadRequest {
    url: String,
    filename: Option<String>,
    save_path: Option<String>,
    platform: Option<String>,
}

#[derive(Debug, Serialize)]
struct DownloadResponse {
    id: i64,
    status: &'static str,
}

pub async fn start_server(port: u16, state: AppState) -> String {
    let app = Router::new()
        .route("/health", get(health_check))
        .route("/download", post(create_download))
        .layer(CorsLayer::permissive())
        .with_state(state);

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
    State(state): State<AppState>,
    Json(payload): Json<DownloadRequest>,
) -> impl IntoResponse {
    match create_download_task(
        state,
        payload.url,
        payload.filename,
        payload.save_path,
        payload.platform,
        true,
    )
    .await
    {
        Ok(id) => (StatusCode::OK, Json(DownloadResponse { id, status: "ok" })).into_response(),
        Err(error) => (StatusCode::BAD_REQUEST, error).into_response(),
    }
}

use axum::{routing::get, Router};
use std::sync::{Arc, Mutex};
use tower_http::cors::CorsLayer;

use crate::download::types::DownloadTask;

pub struct AppState {
    pub tasks: Mutex<Vec<DownloadTask>>,
}

pub async fn start_server(port: u16) -> String {
    let state = Arc::new(AppState {
        tasks: Mutex::new(Vec::new()),
    });

    let app = Router::new()
        .route("/health", get(health_check))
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

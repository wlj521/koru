use axum::{routing::get, Router};
use tower_http::cors::CorsLayer;

pub async fn start_server(port: u16) -> String {
    let app = Router::new()
        .route("/health", get(health_check))
        .layer(CorsLayer::permissive());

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

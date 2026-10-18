use axum::{
    body::Body,
    extract::{Query, Request, State},
    http::{header, HeaderMap, Method, StatusCode},
    middleware::{self, Next},
    response::sse::{Event, Sse},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::convert::Infallible;
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio::sync::broadcast;
use tower_http::cors::{AllowOrigin, CorsLayer};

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
    // 不接收 save_path：该字段曾是「调用方可控的写文件原语」。
    // 保存路径一律由用户在确认对话框里选定。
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
    // CORS is restricted to trusted origins (the Tauri webview and our browser
    // extension) instead of permissive(): this prevents arbitrary websites the
    // user visits from reading local API responses cross-origin (notably /serve,
    // which streams local files). Media playback uses <audio>/<video> element src
    // (no Origin, no CORS) unless the video player enables CORS for screenshots.
    // Screenshot capture and jsmediatags' XHR need these headers, so Range is allowed
    // and range headers are exposed.
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::predicate(|origin, _parts| {
            is_trusted_origin(origin)
        }))
        .allow_methods([Method::GET, Method::POST])
        .allow_headers([header::CONTENT_TYPE, header::RANGE, api_token_header_name()])
        .expose_headers([
            header::CONTENT_RANGE,
            header::CONTENT_LENGTH,
            header::ACCEPT_RANGES,
        ]);

    // loopback 端口对同机任意进程可见，仅靠 Host 校验防不住本地程序。
    // 除 /health 外所有端点都要求令牌。
    let token = crate::api::token::load_or_create();
    // 绑定成功后再发布端口，否则扩展会拿到一个连不上的地址。
    // 首选端口被占（另一实例、端口冲突）时退回系统分配：这个函数跑在 detach 的
    // task 里，expect panic 会让整个本地 API 静默消失，而旧端口文件还在，
    // 扩展/nhm 会一直把令牌发往一个陌生的进程。
    let (listener, bound_port) = match tokio::net::TcpListener::bind(("127.0.0.1", port)).await {
        Ok(listener) => (listener, port),
        Err(error) => {
            log::warn!("[api] port {port} unavailable ({error}), using an ephemeral port");
            let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
                .await
                .expect("failed to bind fallback loopback port");
            let bound_port = listener
                .local_addr()
                .map(|addr| addr.port())
                .unwrap_or(port);
            (listener, bound_port)
        }
    };
    let addr = format!("127.0.0.1:{bound_port}");
    write_port_file(bound_port, &token);
    publish_credentials(bound_port, &token);

    let app = Router::new()
        .route("/health", get(health_check))
        .route("/serve", get(serve_file))
        .route("/download", post(create_download))
        .route("/tasks", get(list_tasks))
        .route("/api/file-types", get(get_file_types))
        .route("/api/events", get(sse_handler))
        .layer(cors)
        // Outermost: reject requests whose Host is not loopback, defeating
        // DNS-rebinding (an attacker page's Host would be its own domain).
        .layer(middleware::from_fn(reject_non_loopback_host))
        .layer(middleware::from_fn_with_state(
            token.clone(),
            require_api_token,
        ))
        .with_state(DesktopApiState {
            file_types_tx: state.file_types_tx.clone(),
            app: app_handle,
            state,
        });

    let server_addr = addr.clone();
    tokio::spawn(async move {
        if let Err(e) = axum::serve(listener, app).await {
            log::error!("[api] server on {server_addr} stopped: {e}");
        }
    });

    addr
}

async fn health_check() -> &'static str {
    "ok"
}

/// 扩展与 nmh 通过这个头携带令牌。
const API_TOKEN_HEADER: &str = "x-koru-token";

fn api_token_header_name() -> header::HeaderName {
    header::HeaderName::from_static(API_TOKEN_HEADER)
}

/// 端口文件内容：`<port>\n<token>`。
///
/// 只写端口的话，本机任意进程改写这个文件就能把 nmh 的请求（其中 requestHeaders
/// 可能包含 Cookie）引到自己的端口，等于凭据外送。带上令牌后，攻击者改文件也必须
/// 知道令牌；而文件名本身随机化不划算——令牌已经够用。
fn write_port_file(port: u16, token: &str) {
    let port_path = std::env::temp_dir().join("koru-port.txt");
    // 先写临时文件再改名，避免扩展读到写了一半的内容
    let tmp_path = std::env::temp_dir().join("koru-port.txt.tmp");
    let contents = format!("{port}\n{token}");
    if std::fs::write(&tmp_path, contents).is_err() {
        return;
    }
    let _ = std::fs::rename(&tmp_path, &port_path);
}

/// 端口与令牌，供前端拼 `/serve` 地址（`<video src>` 无法带自定义请求头）。
#[derive(Debug, Clone, Serialize)]
pub struct ApiCredentials {
    pub port: u16,
    pub token: String,
}

/// 当前运行的 API 端口与令牌。
///
/// 进程内只启动一次服务，所以这里用一个 OnceLock 保存启动时的取值，
/// 避免每次调用都读文件（令牌文件读失败时会重新生成，导致前后不一致）。
static RUNTIME_CREDENTIALS: std::sync::OnceLock<ApiCredentials> = std::sync::OnceLock::new();

pub fn api_credentials() -> ApiCredentials {
    RUNTIME_CREDENTIALS
        .get()
        .cloned()
        .unwrap_or_else(|| ApiCredentials {
            port: 17320,
            token: crate::api::token::load_or_create(),
        })
}

fn publish_credentials(port: u16, token: &str) {
    let _ = RUNTIME_CREDENTIALS.set(ApiCredentials {
        port,
        token: token.to_string(),
    });
}

/// 该端点是否接受 `?token=`。
///
/// 只有「调用方无法设置请求头」的两个端点需要：`<video src>` 与 EventSource。
/// 放宽到其它端点会让令牌进入 DOM、代理日志与崩溃转储。
fn allows_query_token(path: &str) -> bool {
    matches!(path, "/serve" | "/api/events")
}

/// 校验令牌。`/health` 保持开放，供扩展在未拿到令牌时探测服务是否在线。
async fn require_api_token(State(token): State<String>, req: Request, next: Next) -> Response {
    if req.uri().path() == "/health" {
        return next.run(req).await;
    }
    // CORS 预检不能带自定义请求头，必须放行给内层的 CorsLayer 处理；
    // 否则任何带 X-Koru-Token 的跨源请求都会在预检阶段收到 401。
    if req.method() == axum::http::Method::OPTIONS {
        return next.run(req).await;
    }
    let provided = req
        .headers()
        .get(API_TOKEN_HEADER)
        .and_then(|value| value.to_str().ok());
    // 查询参数只给无法自定义请求头的两个端点：`<video src>`（/serve）和
    // EventSource（/api/events）。其余端点必须走请求头——URL 里的令牌会进
    // DOM、代理日志和崩溃转储。
    let provided = provided.or_else(|| {
        if !allows_query_token(req.uri().path()) {
            return None;
        }
        req.uri().query().and_then(|query| {
            query
                .split('&')
                .find_map(|pair| pair.strip_prefix("token="))
        })
    });
    if crate::api::token::matches(&token, provided) {
        return next.run(req).await;
    }
    (StatusCode::UNAUTHORIZED, "invalid api token").into_response()
}

/// Whether an Origin is allowed to read this API's responses cross-origin.
/// Trusted = the Tauri webview (prod custom-protocol origins + dev server) and
/// our own browser extension. Everything else (arbitrary websites) is denied.
fn is_trusted_origin(origin: &axum::http::HeaderValue) -> bool {
    let Ok(origin) = origin.to_str() else {
        return false;
    };
    if matches!(
        origin,
        "tauri://localhost"
            | "http://tauri.localhost"
            | "https://tauri.localhost"
            | "http://localhost:1420"
    ) {
        return true;
    }
    crate::utils::browser::BROWSER_EXTENSION_IDS
        .iter()
        .any(|id| origin == format!("chrome-extension://{id}"))
}

/// Reject any request whose Host header is not loopback. The listener already
/// binds 127.0.0.1, but that alone does not stop DNS-rebinding — a malicious page
/// on attacker.com (rebound to 127.0.0.1) would send `Host: attacker.com`.
async fn reject_non_loopback_host(req: Request, next: Next) -> Response {
    let host_ok = req
        .headers()
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .map(|host| {
            let hostname = host.rsplit_once(':').map(|(h, _)| h).unwrap_or(host);
            matches!(hostname, "127.0.0.1" | "localhost" | "[::1]" | "::1")
        })
        .unwrap_or(false);
    if !host_ok {
        return (StatusCode::FORBIDDEN, "invalid host").into_response();
    }
    next.run(req).await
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
    // blob: URL 是浏览器内部地址，无法通过 HTTP 下载，直接拒绝
    if payload.url.starts_with("blob:") {
        return (StatusCode::BAD_REQUEST, "blob: URL cannot be downloaded").into_response();
    }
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
    } else if matches!(payload.platform.as_deref(), Some("bilibili"))
        && !has_bilibili_pair
        // 音频(mp3)选项：保留候选项捕获到的音频直链(bilivideo m4s)，不要替换成
        // 页面 URL——页面路径依赖 __playinfo__，现代 B站页面已不内嵌，会失败。
        && payload.output_format.as_deref() != Some("mp3")
    {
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
    // 只提示不拦截：浏览器来源的链接如果指向本机/内网，在确认窗口里提示一句。
    // 解析带 1 秒超时，DNS 慢或失败就不提示（不拖慢确认窗口）。
    let target_warning = crate::utils::net_guard::private_target_warning(
        [Some(url.clone()), payload.audio_url.clone()]
            .into_iter()
            .flatten()
            .filter(|value| !value.trim().is_empty())
            .collect(),
    )
    .await;
    let pending = PendingDownload {
        id: request_id.clone(),
        url,
        filename: payload.filename,
        // save_path 来自请求体，属于「调用方可控的写文件原语」。
        // 扩展从不发送它（确认对话框里由用户自己在 UI 中选定路径），
        // 因此这里直接忽略，避免本地任意进程借此往任意位置写文件。
        save_path: None,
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
        target_warning,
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
    phase: String, // "downloading_video", "downloading_audio", "merging", "completed", "failed"
    percent: f64,  // 0.0 ~ 100.0
    speed: String, // e.g. "5.6MiB/s"
    eta: String,   // e.g. "00:08"
    message: String, // last yt-dlp output line
}

/// GET /tasks — returns all tasks with download progress info
/// The browser extension polls this to show download progress
async fn list_tasks(State(api): State<DesktopApiState>) -> impl IntoResponse {
    // The synchronous rusqlite scan is run off the async workers so a slow read
    // (or a writer mid-commit) does not block a tokio worker or the download tasks
    // that contend for the same store mutex.
    let store = api.state.store.clone();
    let tasks =
        tokio::task::spawn_blocking(move || store.safe_lock().list_tasks().unwrap_or_default())
            .await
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
                downloaded_size: task
                    .downloaded_size
                    .max(live.map(|p| p.downloaded_bytes).unwrap_or(0)),
                status: format!("{:?}", task.status).to_lowercase(),
                phase: live
                    .map(|p| p.phase.clone())
                    .unwrap_or_else(|| match task.status {
                        crate::download::types::TaskStatus::Completed => "completed".to_string(),
                        crate::download::types::TaskStatus::Downloading => {
                            "downloading_video".to_string()
                        }
                        crate::download::types::TaskStatus::Failed => "failed".to_string(),
                        crate::download::types::TaskStatus::Paused => "paused".to_string(),
                        crate::download::types::TaskStatus::Pending => "pending".to_string(),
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

/// GET /serve?path=<file_path> — stream a local file (used by player for audio/video)
///
/// 流式响应 + HTTP Range 支持,避免把整个文件读入内存,并允许播放器 seek。
async fn serve_file(
    State(api): State<DesktopApiState>,
    Query(params): Query<std::collections::HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    let Some(path) = params.get("path") else {
        return (StatusCode::BAD_REQUEST, "missing path parameter").into_response();
    };
    let path = std::path::PathBuf::from(path);
    // 只服务已授权路径（下载完成的文件、用户在对话框里选中的视频）。
    // 没有这层校验时 /serve 等于任意文件读取。
    if !api.state.is_servable(&path) {
        // 这类 403 只会在"文件确实存在、任务也已完成，但没登记进白名单"时出现，
        // 之前完全静默，只能靠播放器黑屏去猜。留一行日志，便于定位漏登记的分支。
        log::warn!(
            "[api] /serve denied (not servable): {}",
            path.to_string_lossy()
        );
        return (StatusCode::FORBIDDEN, "path is not servable").into_response();
    }
    let metadata = match tokio::fs::metadata(&path).await {
        Ok(meta) if meta.is_file() => meta,
        _ => return (StatusCode::NOT_FOUND, "file not found").into_response(),
    };

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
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
    }
    .to_string();

    let total = metadata.len();

    // 解析 Range: bytes=start-end(端点可省略)
    let (start, end, partial) = match headers
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("bytes="))
        .and_then(parse_range_header)
    {
        Some((s, e)) => (s, e, true),
        None => (0, total.saturating_sub(1), false),
    };

    if start > end || start >= total {
        // 越界 → 416
        return (
            StatusCode::RANGE_NOT_SATISFIABLE,
            [(header::CONTENT_RANGE, format!("bytes */{total}"))],
        )
            .into_response();
    }
    let end = end.min(total - 1);
    let length = end - start + 1;

    let file = match tokio::fs::File::open(&path).await {
        Ok(file) => file,
        Err(e) => {
            return (StatusCode::INTERNAL_SERVER_ERROR, format!("open file: {e}")).into_response()
        }
    };
    let mut file = file;
    if start > 0 {
        if let Err(e) = file.seek(std::io::SeekFrom::Start(start)).await {
            return (StatusCode::INTERNAL_SERVER_ERROR, format!("seek file: {e}")).into_response();
        }
    }

    // 已经声明了 Content-Length: length，body 就必须正好是 length 字节。
    // 只 seek 不截断会让有界 Range（例如 Chrome 探测用的 `bytes=0-1`）返回整个
    // 文件：HTTP/1.1 keep-alive 连接上多余字节会被当成下一个响应，表现为 seek
    // 或播放异常，且很难复现。
    let body = limited_body(file, length);

    let status = if partial {
        StatusCode::PARTIAL_CONTENT
    } else {
        StatusCode::OK
    };
    let mut response = Response::new(body);
    *response.status_mut() = status;
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, mime.try_into().unwrap());
    headers.insert(header::ACCEPT_RANGES, "bytes".try_into().unwrap());
    headers.insert(
        header::CONTENT_LENGTH,
        length.to_string().try_into().unwrap(),
    );
    if partial {
        headers.insert(
            header::CONTENT_RANGE,
            format!("bytes {start}-{end}/{total}").try_into().unwrap(),
        );
    }
    response
}

/// 把 `reader` 从当前位置起限制为最多 `length` 字节的响应体。
///
/// 抽成独立函数是为了能直接验证"声明的 Content-Length 与 body 实际长度一致"。
fn limited_body<R>(reader: R, length: u64) -> Body
where
    R: tokio::io::AsyncRead + Send + 'static,
{
    Body::from_stream(tokio_util::io::ReaderStream::new(reader.take(length)))
}

/// 解析 `start-end` 或 `start-`,返回 (start, end)。end 缺省时返回 u64::MAX,由调用方裁剪。
fn parse_range_header(spec: &str) -> Option<(u64, u64)> {
    let (start_str, end_str) = spec.split_once('-')?;
    let start: u64 = start_str.trim().parse().ok()?;
    // end 可省略(如 "bytes=0-"),缺省时返回 MAX,由调用方裁剪到文件大小
    let end: u64 = end_str.trim().parse().unwrap_or(u64::MAX);
    Some((start, end))
}

/// Broadcast file_types_changed to all connected SSE clients (called from lib.rs)
pub fn notify_file_types_changed(tx: &broadcast::Sender<()>) {
    let _ = tx.send(());
}

#[cfg(test)]
mod serve_tests {
    use super::*;

    /// 回归：`/serve` 声明 Content-Length: length 后，body 必须正好是 length 字节。
    /// 只 seek 不截断时，有界 Range（Chrome 的 `bytes=0-1` 探测）会返回整个文件。
    #[tokio::test]
    async fn bounded_body_is_truncated_to_declared_length() {
        let body = limited_body(std::io::Cursor::new(vec![0x47u8; 4096]), 2);
        let bytes = axum::body::to_bytes(body, usize::MAX).await.unwrap();
        assert_eq!(bytes.len(), 2);
    }

    /// `?token=` 只给两个「无法自定义请求头」的端点用：`<video src>` 和
    /// EventSource。其余端点必须走 `X-Koru-Token`——否则令牌会出现在 DOM、
    /// 代理日志、崩溃转储和用户截图里。
    #[test]
    fn query_token_is_only_accepted_for_streaming_endpoints() {
        assert!(allows_query_token("/serve"));
        assert!(allows_query_token("/api/events"));
        // 这些端点都能设置请求头，没有理由接受 URL 里的令牌。
        assert!(!allows_query_token("/download"));
        assert!(!allows_query_token("/tasks"));
        assert!(!allows_query_token("/api/file-types"));
        assert!(!allows_query_token("/health"));
    }

    #[tokio::test]
    async fn open_ended_body_streams_to_eof() {
        let body = limited_body(std::io::Cursor::new(vec![0x47u8; 1024]), 1024);
        let bytes = axum::body::to_bytes(body, usize::MAX).await.unwrap();
        assert_eq!(bytes.len(), 1024);
    }

    /// 跨端契约：扩展与 nmh 发来的 JSON 必须能被 `DownloadRequest` 原样接住。
    /// 这条测试是 nmh 静默丢 `outputFormat`/`subtitleUrls` 那次缺陷的护栏——
    /// serde 默认忽略未知字段，漏字段不会报错，只能靠断言关键字段非 None 发现。
    #[test]
    fn download_request_accepts_extension_and_nmh_payloads() {
        // 扩展主路径（service.ts:133-146）+ intercept.ts 多带的 mimeType
        let payload = serde_json::json!({
            "url": "https://x/a.mp4",
            "filename": "a.mp4",
            "platform": "bilibili",
            "pageUrl": "https://x/page",
            "audioUrl": "https://x/a.m4a",
            "requestHeaders": { "cookie": "k=v" },
            "audioRequestHeaders": { "referer": "https://x" },
            "referer": "https://x/page",
            "formatSelector": "bestvideo",
            "contentLength": 123,
            "outputFormat": "mp3",
            "subtitleUrls": "[]",
            "subtitleLangs": "zh",
            // intercept.ts 会多带这个键，必须被容忍
            "mimeType": "video/mp4"
        });
        let req: DownloadRequest =
            serde_json::from_value(payload).expect("extension payload must deserialize");
        assert_eq!(req.output_format.as_deref(), Some("mp3"));
        assert_eq!(req.subtitle_urls.as_deref(), Some("[]"));
        assert_eq!(req.subtitle_langs.as_deref(), Some("zh"));
        assert_eq!(req.audio_url.as_deref(), Some("https://x/a.m4a"));
    }
}

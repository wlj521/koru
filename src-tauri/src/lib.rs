mod api;
mod download;
mod media;
mod system;

mod task;
mod file_types;

use std::collections::HashMap;
use std::io::{BufReader, Read,BufRead};
use std::path::{Component, Path, PathBuf};
use std::process::Command;
#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;
use tauri_plugin_dialog::DialogExt;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use reqwest::header::{HeaderName, HeaderValue, ACCEPT, RANGE, REFERER, USER_AGENT};
use serde::Serialize;
use tauri::Manager;
use tokio::io::AsyncWriteExt;
use tokio::sync::Semaphore;
use uuid::Uuid;
#[cfg(target_os = "windows")]
use winreg::enums::HKEY_CURRENT_USER;
#[cfg(target_os = "windows")]
use winreg::RegKey;

use crate::download::engine::get_file_info;
use crate::download::types::{FileInfo, TaskStatus};
use crate::media::ffmpeg::Ffmpeg;
use crate::task::store::{TaskRow, TaskStore};

/// Real-time progress for a single download task
/// Updated by the download thread and read by the HTTP API for the extension
#[derive(Debug, Clone, Serialize, Default)]
pub(crate) struct DownloadProgress {
    pub total_bytes: u64,
    pub downloaded_bytes: u64,
    pub speed: String,
    pub eta: String,
    pub percent: f64,
    pub phase: String,
    pub message: String,
    /// YouTube: 视频流总字节
    pub video_total: u64,
    /// YouTube: 视频流已下载字节
    pub video_downloaded: u64,
    /// YouTube: 音频流总字节
    pub audio_total: u64,
    /// YouTube: 音频流已下载字节
    pub audio_downloaded: u64,
    /// YouTube: 合并阶段 ("waiting" / "merging" / "done")
    pub merge_phase: String,
}

#[derive(Clone)]
pub(crate) struct AppState {
    store: Arc<Mutex<TaskStore>>,
    ffmpeg: Ffmpeg,
    running: Arc<Mutex<HashMap<i64, Arc<AtomicBool>>>>,
    pending_downloads: Arc<Mutex<HashMap<String, PendingDownload>>>,
    extension_updated: Arc<AtomicBool>,
    pub(crate) task_progress: Arc<Mutex<HashMap<i64, DownloadProgress>>>,
    pub(crate) file_types_tx: tokio::sync::broadcast::Sender<()>,
}

const BROWSER_EXTENSION_ID: &str = "neiphjlhlemoegdnabobibnbkghhdpnl";
const NATIVE_HOST_NAME: &str = "com.videotool.native";
const NATIVE_HOST_EXE: &str = "video-tool-nmh.exe";
const BROWSER_USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36";
const MAX_SEGMENT_CONCURRENCY: usize = 4;
const MAX_SEGMENT_RETRIES: u32 = 3;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BrowserIntegrationInfo {
    extension_id: &'static str,
    extension_path: String,
    extension_installed: bool,
    native_host_path: String,
    native_manifest_path: String,
    chrome_registered: bool,
    edge_registered: bool,
}

impl AppState {
    fn new(store: TaskStore, ffmpeg: Ffmpeg, file_types_tx: tokio::sync::broadcast::Sender<()>) -> Self {
        Self {
            store: Arc::new(Mutex::new(store)),
            ffmpeg,
            running: Arc::new(Mutex::new(HashMap::new())),
            pending_downloads: Arc::new(Mutex::new(HashMap::new())),
            extension_updated: Arc::new(AtomicBool::new(false)),
            task_progress: Arc::new(Mutex::new(HashMap::new())),
            file_types_tx,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct PendingDownload {
    pub(crate) id: String,
    pub(crate) url: String,
    pub(crate) filename: Option<String>,
    pub(crate) save_path: Option<String>,
    pub(crate) platform: Option<String>,
    pub(crate) page_url: Option<String>,
    pub(crate) audio_url: Option<String>,
    pub(crate) referer: Option<String>,
    #[serde(skip_serializing)]
    pub(crate) request_headers: Option<HashMap<String, String>>,
    #[serde(skip_serializing)]
    pub(crate) audio_request_headers: Option<HashMap<String, String>>,
    pub(crate) format_selector: Option<String>,
    pub(crate) output_format: Option<String>,
    pub(crate) content_length: Option<u64>,
}

enum DownloadResult {
    Completed(u64),
    Paused,
}

#[derive(Default)]
pub(crate) struct DownloadExtras {
    audio_url: Option<String>,
    referer: Option<String>,
    request_headers: Option<HashMap<String, String>>,
    audio_request_headers: Option<HashMap<String, String>>,
    format_selector: Option<String>,
    output_format: Option<String>,
    content_length: Option<u64>,
}

#[tauri::command]
async fn fetch_file_info(url: String) -> Result<FileInfo, String> {
    let client = media_http_client()?;
    get_file_info(&client, &url).await
}

#[tauri::command]
async fn default_download_dir() -> Result<String, String> {
    Ok(default_download_dir_path().to_string_lossy().to_string())
}

#[tauri::command]
async fn choose_download_dir(app_handle: tauri::AppHandle, initial_dir: Option<String>) -> Result<Option<String>, String> {
    let mut builder = app_handle.dialog().file()
        .set_title("选择保存文件夹");

    if let Some(ref dir) = initial_dir {
        let path = PathBuf::from(dir);
        if path.is_dir() {
            builder = builder.set_directory(&path);
        }
    }

    match builder.blocking_pick_folder() {
        Some(folder) => {
            let path = folder.into_path().map_err(|e| e.to_string())?;
            Ok(Some(path.to_string_lossy().to_string()))
        }
        None => Ok(None),
    }
}

#[tauri::command]
async fn list_tasks(state: tauri::State<'_, AppState>) -> Result<Vec<TaskRow>, String> {
    state.store.lock().unwrap().list_tasks()
}

#[tauri::command]
async fn create_task(
    url: String,
    filename: String,
    save_path: String,
    platform: Option<String>,
    start_immediately: Option<bool>,
    state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
) -> Result<i64, String> {
    let start_immediately = start_immediately.unwrap_or(true);
    let id = create_download_task(
        state.inner().clone(),
        url,
        Some(filename),
        Some(save_path),
        platform,
        DownloadExtras::default(),
        start_immediately,
    )
    .await?;

    if start_immediately {
        open_download_progress_window(&app, id)?;
    }

    Ok(id)
}

#[tauri::command]
async fn get_pending_download(
    request_id: String,
    state: tauri::State<'_, AppState>,
) -> Result<PendingDownload, String> {
    state
        .pending_downloads
        .lock()
        .unwrap()
        .get(&request_id)
        .cloned()
        .ok_or_else(|| format!("pending download {request_id} not found"))
}

#[tauri::command]
async fn fetch_pending_file_info(
    request_id: String,
    state: tauri::State<'_, AppState>,
) -> Result<FileInfo, String> {
    let pending = state
        .pending_downloads
        .lock()
        .unwrap()
        .get(&request_id)
        .cloned()
        .ok_or_else(|| format!("pending download {request_id} not found"))?;
    let request_headers_json = serialize_request_headers(pending.request_headers.as_ref())?;
    let client = media_http_client()?;

    get_file_info_with_headers(
        &client,
        &pending.url,
        pending.platform.as_deref(),
        pending.referer.as_deref().or(pending.page_url.as_deref()),
        request_headers_json.as_deref(),
    )
    .await
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn confirm_pending_download(
    request_id: String,
    url: String,
    filename: String,
    save_path: String,
    platform: Option<String>,
    start_immediately: Option<bool>,
    state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
) -> Result<i64, String> {
    let pending = state
        .pending_downloads
        .lock()
        .unwrap()
        .get(&request_id)
        .cloned()
        .ok_or_else(|| format!("pending download {request_id} not found"))?;
    let start_immediately = start_immediately.unwrap_or(true);
    let id = create_download_task(
        state.inner().clone(),
        url,
        Some(filename),
        Some(save_path),
        platform
            .filter(|value| !value.trim().is_empty())
            .or(pending.platform),
        DownloadExtras {
            audio_url: pending.audio_url,
            referer: pending.referer.or(pending.page_url),
            request_headers: pending.request_headers,
            audio_request_headers: pending.audio_request_headers,
            format_selector: pending.format_selector,
            output_format: pending.output_format,
            content_length: pending.content_length,
        },
        start_immediately,
    )
    .await?;
    state.pending_downloads.lock().unwrap().remove(&request_id);

    if start_immediately {
        open_download_progress_window(&app, id)?;
    }

    Ok(id)
}

#[tauri::command]
async fn cancel_pending_download(
    request_id: String,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    state.pending_downloads.lock().unwrap().remove(&request_id);
    Ok(())
}

#[tauri::command]
async fn get_task(
    task_id: i64,
    state: tauri::State<'_, AppState>,
) -> Result<Option<TaskRow>, String> {
    let mut task = state.store.lock().unwrap().get_task(task_id)?;
    // Overlay in-memory yt-dlp progress (more accurate than SQLite for yt-dlp downloads)
    if let Some(ref mut task_data) = task {
        let progress = state.task_progress.lock().unwrap();
        if let Some(live) = progress.get(&task_id) {
            if live.total_bytes > 0 {
                task_data.total_size = task_data.total_size.max(live.total_bytes);
            }
            if live.downloaded_bytes > 0 {
                task_data.downloaded_size = live.downloaded_bytes.max(task_data.downloaded_size);
            }
            // YouTube 分阶段进度
            if live.video_total > 0 || live.audio_total > 0 {
                task_data.video_total = Some(live.video_total);
                task_data.video_downloaded = Some(live.video_downloaded);
                task_data.audio_total = Some(live.audio_total);
                task_data.audio_downloaded = Some(live.audio_downloaded);
                task_data.merge_phase = Some(live.merge_phase.clone());
            }
        }
    }
    Ok(task)
}

#[tauri::command]
async fn show_download_completed(task_id: i64, app: tauri::AppHandle) -> Result<(), String> {
    open_download_completed_window(&app, task_id)
}

pub(crate) async fn create_download_task(
    state: AppState,
    url: String,
    filename: Option<String>,
    save_path: Option<String>,
    platform: Option<String>,
    extras: DownloadExtras,
    start_immediately: bool,
) -> Result<i64, String> {
    let platform = platform.or_else(|| infer_platform_from_url(&url));
    let url = normalize_media_url(&url);
    let extras = DownloadExtras {
        audio_url: extras.audio_url.map(|value| normalize_media_url(&value)),
        referer: extras.referer,
        request_headers: extras.request_headers,
        audio_request_headers: extras.audio_request_headers,
        format_selector: extras.format_selector,
        output_format: extras.output_format,
        content_length: extras.content_length,
    };
    let request_headers_json = serialize_request_headers(extras.request_headers.as_ref())?;
    let audio_request_headers_json =
        serialize_request_headers(extras.audio_request_headers.as_ref())?;
    let client = media_http_client()?;
    let fallback_size = extras.content_length.unwrap_or(0);
    let info = get_file_info_with_headers(
        &client,
        &url,
        platform.as_deref(),
        extras.referer.as_deref(),
        request_headers_json.as_deref(),
    )
    .await
    .unwrap_or(FileInfo {
        size: fallback_size,
        accept_ranges: false,
        mime_type: None,
    });
    let total_size = if info.size > 0 {
        info.size
    } else {
        fallback_size
    };
    let filename = filename
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| infer_filename_from_url(&url));
    let filename = normalize_download_filename(
        &sanitize_filename(&filename),
        &url,
        platform.as_deref(),
        extras.audio_url.as_deref(),
        info.mime_type.as_deref(),
        extras.output_format.as_deref(),
    );
    let destination = resolve_destination(&filename, save_path.as_deref());
    let destination_text = destination.to_string_lossy().to_string();

    let id = state.store.lock().unwrap().insert_task(
        &url,
        &filename,
        &destination_text,
        total_size,
        choose_segment_count(total_size),
        info.mime_type.as_deref(),
        platform.as_deref(),
        extras.audio_url.as_deref(),
        extras.referer.as_deref(),
        request_headers_json.as_deref(),
        audio_request_headers_json.as_deref(),
        extras.format_selector.as_deref(),
    )?;

    if start_immediately {
        spawn_download(state, id)?;
    }

    Ok(id)
}

#[tauri::command]
async fn delete_task(task_id: i64, state: tauri::State<'_, AppState>) -> Result<(), String> {
    if let Some(cancel) = state.running.lock().unwrap().remove(&task_id) {
        cancel.store(true, Ordering::SeqCst);
    }
    state.store.lock().unwrap().delete_task(task_id)
}

#[tauri::command]
async fn pause_task(task_id: i64, state: tauri::State<'_, AppState>) -> Result<(), String> {
    if let Some(cancel) = state.running.lock().unwrap().get(&task_id) {
        cancel.store(true, Ordering::SeqCst);
    }
    state.store.lock().unwrap().mark_paused(task_id)
}

#[tauri::command]
async fn pause_all(state: tauri::State<'_, AppState>) -> Result<(), String> {
    pause_all_downloads(state.inner())
}

pub(crate) fn pause_all_downloads(state: &AppState) -> Result<(), String> {
    {
        let running = state.running.lock().unwrap();
        for cancel in running.values() {
            cancel.store(true, Ordering::SeqCst);
        }
    }

    let store = state.store.lock().unwrap();
    for task in store.list_tasks()? {
        if task.status == TaskStatus::Downloading {
            store.mark_paused(task.id)?;
        }
    }
    Ok(())
}

#[tauri::command]
async fn resume_task(
    task_id: i64,
    state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    let task = state
        .store
        .lock()
        .unwrap()
        .get_task(task_id)?
        .ok_or_else(|| format!("task {task_id} not found"))?;
    if task.status == TaskStatus::Completed {
        return Err("任务已完成，如需重新下载请使用“重新下载”".to_string());
    }

    spawn_download(state.inner().clone(), task_id)?;
    open_download_progress_window(&app, task_id)
}

#[tauri::command]
async fn restart_task(
    task_id: i64,
    state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    if let Some(cancel) = state.running.lock().unwrap().get(&task_id) {
        cancel.store(true, Ordering::SeqCst);
        state.store.lock().unwrap().mark_paused(task_id)?;
        return Err("任务正在暂停，请稍后再重新下载".to_string());
    }

    let task = state
        .store
        .lock()
        .unwrap()
        .get_task(task_id)?
        .ok_or_else(|| format!("task {task_id} not found"))?;
    let destination = task_file_path(&task);
    remove_download_artifacts(&destination);
    {
        let store = state.store.lock().unwrap();
        store.reset_for_restart(task_id)?;
    }
    spawn_download(state.inner().clone(), task_id)?;
    open_download_progress_window(&app, task_id)
}

#[tauri::command]
async fn open_task_file(task_id: i64, state: tauri::State<'_, AppState>) -> Result<(), String> {
    let task = state
        .store
        .lock()
        .unwrap()
        .get_task(task_id)?
        .ok_or_else(|| format!("task {task_id} not found"))?;
    let path = task_file_path(&task);
    if !path.exists() {
        return Err(format!("文件不存在：{}", path.to_string_lossy()));
    }
    open_path(&path)
}

#[tauri::command]
async fn open_user_guide(app: tauri::AppHandle) -> Result<(), String> {
    let guide_path = if cfg!(debug_assertions) {
        let resource_dir = app.path().resource_dir().map_err(|e| format!("resource dir: {e}"))?;
        resource_dir.join("resources/user-guide.html")
    } else {
        let exe_path = std::env::current_exe().map_err(|e| format!("exe path: {e}"))?;
        let exe_dir = exe_path.parent().ok_or("无法获取可执行文件目录")?;
        exe_dir.join("resources/user-guide.html")
    };

    if !guide_path.exists() {
        return Err(format!("使用指南不存在：{}", guide_path.to_string_lossy()));
    }
    open_path(&guide_path)
}

#[tauri::command]
async fn reveal_task_file(task_id: i64, state: tauri::State<'_, AppState>) -> Result<(), String> {
    let task = state
        .store
        .lock()
        .unwrap()
        .get_task(task_id)?
        .ok_or_else(|| format!("task {task_id} not found"))?;
    reveal_path(&task_file_path(&task))
}

#[tauri::command]
async fn check_ffmpeg(state: tauri::State<'_, AppState>) -> Result<bool, String> {
    Ok(state.ffmpeg.is_available())
}

#[tauri::command]
async fn browser_integration_info(app: tauri::AppHandle) -> Result<BrowserIntegrationInfo, String> {
    Ok(build_browser_integration_info(&app))
}

#[tauri::command]
async fn prepare_browser_integration(
    app: tauri::AppHandle,
) -> Result<BrowserIntegrationInfo, String> {
    Ok(build_browser_integration_info(&app))
}

#[tauri::command]
async fn reveal_browser_extension_dir(_app: tauri::AppHandle) -> Result<(), String> {
    let path = installed_extension_dir();
    if !path.join("manifest.json").is_file() {
        return Err("extension not installed; reinstall the application".to_string());
    }
    reveal_path(path.parent().unwrap_or(&path))
}

#[tauri::command]
async fn open_browser_extensions(browser: String) -> Result<(), String> {
    open_browser_extension_page(&browser)
}

#[tauri::command]
async fn check_extension_update(state: tauri::State<'_, AppState>) -> Result<bool, String> {
    Ok(state
        .extension_updated
        .swap(false, Ordering::Relaxed))
}

fn spawn_download(state: AppState, task_id: i64) -> Result<(), String> {
    {
        let running = state.running.lock().unwrap();
        if running.contains_key(&task_id) {
            return Ok(());
        }
    }

    let task = state
        .store
        .lock()
        .unwrap()
        .get_task(task_id)?
        .ok_or_else(|| format!("task {task_id} not found"))?;

    if task.status == TaskStatus::Completed {
        return Ok(());
    }

    let cancel = Arc::new(AtomicBool::new(false));
    state
        .running
        .lock()
        .unwrap()
        .insert(task_id, Arc::clone(&cancel));

    tauri::async_runtime::spawn(async move {
        let result = run_download_task(state.clone(), task, cancel).await;
        state.running.lock().unwrap().remove(&task_id);

        if let Err(error) = result {
            let _ = state.store.lock().unwrap().mark_failed(task_id, &error);
        }
    });

    Ok(())
}

async fn run_download_task(
    state: AppState,
    task: TaskRow,
    cancel: Arc<AtomicBool>,
) -> Result<(), String> {
    state.store.lock().unwrap().mark_downloading(task.id)?;

    let destination = task_file_path(&task);
    let result = if is_youtube_stream_pair_task(&task) {
        download_youtube_stream_pair(&state, &task, &destination, cancel).await?
    } else if matches!(task.platform.as_deref(), Some("youtube")) && is_youtube_media_url(&task.url) {
        download_direct_file(&state, &task, &destination, cancel).await?
    } else if matches!(task.platform.as_deref(), Some("youtube")) {
        download_youtube_with_yt_dlp(&state, &task, &destination, cancel).await?
    } else if is_bilibili_stream_pair_task(&task) {
        download_bilibili_stream_pair(&state, &task, &destination, cancel).await?
    } else if is_bilibili_page_task(&task) {
        download_bilibili_dash(&state, &task, &destination, cancel).await?
    } else {
        download_direct_file(&state, &task, &destination, cancel).await?
    };
    match result {
        DownloadResult::Completed(downloaded_size) => state
            .store
            .lock()
            .unwrap()
            .mark_completed(task.id, downloaded_size)?,
        DownloadResult::Paused => state.store.lock().unwrap().mark_paused(task.id)?,
    }

    Ok(())
}

async fn download_direct_file(
    state: &AppState,
    task: &TaskRow,
    destination: &Path,
    cancel: Arc<AtomicBool>,
) -> Result<DownloadResult, String> {
    let url = normalize_media_url(&task.url);
    if let Some(parent) = destination.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("create download directory: {e}"))?;
    }

    let client = media_http_client()?;
    let info = get_file_info_with_headers(
        &client,
        &url,
        task.platform.as_deref(),
        task.referer.as_deref(),
        task.request_headers.as_deref(),
    )
    .await
    .unwrap_or(FileInfo {
        size: task.total_size,
        accept_ranges: false,
        mime_type: task.mime_type.clone(),
    });
    let known_total = if info.size > 0 {
        info.size
    } else {
        task.total_size
    };
    if known_total != task.total_size {
        state
            .store
            .lock()
            .unwrap()
            .update_total_size(task.id, known_total)?;
    }

    let part_path = part_file_path(destination);
    let segment_dir = segment_dir_path(destination);
    let segment_count = if known_total > 0 {
        task.segments.max(choose_segment_count(known_total))
    } else {
        task.segments
    };
    let accepts_ranges = if known_total > 0 && segment_count > 1 {
        probe_range_support(
            &client,
            &url,
            task.platform.as_deref(),
            task.referer.as_deref(),
            task.request_headers.as_deref(),
        )
        .await
        .unwrap_or(info.accept_ranges)
    } else {
        info.accept_ranges
    };
    if segment_count != task.segments {
        state
            .store
            .lock()
            .unwrap()
            .update_segments(task.id, segment_count)?;
    }
    let has_single_part = tokio::fs::metadata(&part_path).await.is_ok();
    let has_segment_parts = tokio::fs::metadata(&segment_dir).await.is_ok();
    if known_total > 0
        && accepts_ranges
        && segment_count > 1
        && (!has_single_part || has_segment_parts)
    {
        return download_segmented_file(
            state,
            task,
            client,
            &url,
            task.platform.as_deref(),
            task.referer.as_deref(),
            task.request_headers.as_deref(),
            destination,
            known_total,
            segment_count,
            0,
            cancel,
        )
        .await;
    }

    let existing_size = tokio::fs::metadata(&part_path)
        .await
        .map(|meta| meta.len())
        .unwrap_or(0);
    let mut resume_from = if accepts_ranges && existing_size > 0 {
        existing_size
    } else {
        0
    };

    if known_total > 0 && resume_from >= known_total {
        finalize_part_file(&part_path, destination).await?;
        maybe_finalize_audio_output(state, task, destination).await?;
        return Ok(DownloadResult::Completed(known_total));
    }

    let mut request = apply_initial_media_range(
        apply_media_headers(
            client.get(&url),
            &url,
            task.platform.as_deref(),
            task.referer.as_deref(),
            task.request_headers.as_deref(),
        ),
        &url,
    );
    if resume_from > 0 {
        request = request.header(RANGE, format!("bytes={resume_from}-"));
    }

    let mut response = request
        .send()
        .await
        .map_err(|e| format!("download request failed: {e}"))?;
    let mut status = response.status();
    if should_retry_without_range(&url, status) {
        resume_from = 0;
        response = apply_media_headers(
            client.get(&url),
            &url,
            task.platform.as_deref(),
            task.referer.as_deref(),
            task.request_headers.as_deref(),
        )
        .send()
        .await
        .map_err(|e| format!("download retry failed: {e}"))?;
        status = response.status();
    }
    if resume_from > 0 && status != reqwest::StatusCode::PARTIAL_CONTENT {
        resume_from = 0;
    }
    if !status.is_success() && status != reqwest::StatusCode::PARTIAL_CONTENT {
        return Err(format!("download got HTTP {status}"));
    }

    let response_len = response.content_length().unwrap_or(0);
    let total_size = if known_total > 0 {
        known_total
    } else {
        resume_from + response_len
    };
    if total_size > 0 && total_size != task.total_size {
        state
            .store
            .lock()
            .unwrap()
            .update_total_size(task.id, total_size)?;
    }

    let mut file = if resume_from > 0 {
        tokio::fs::OpenOptions::new()
            .append(true)
            .open(&part_path)
            .await
            .map_err(|e| format!("open partial file: {e}"))?
    } else {
        tokio::fs::File::create(&part_path)
            .await
            .map_err(|e| format!("create partial file: {e}"))?
    };

    let mut downloaded = resume_from;
    state
        .store
        .lock()
        .unwrap()
        .update_progress(task.id, downloaded)?;
    let mut last_update = Instant::now();
    let mut stream = response.bytes_stream();

    while let Some(chunk) = stream.next().await {
        if cancel.load(Ordering::SeqCst) {
            file.flush()
                .await
                .map_err(|e| format!("flush paused file: {e}"))?;
            return Ok(DownloadResult::Paused);
        }

        let chunk = chunk.map_err(|e| format!("read download body: {e}"))?;
        file.write_all(&chunk)
            .await
            .map_err(|e| format!("write partial file: {e}"))?;
        downloaded += chunk.len() as u64;

        if last_update.elapsed() >= Duration::from_millis(350) {
            state
                .store
                .lock()
                .unwrap()
                .update_progress(task.id, downloaded)?;

            let total_size = if known_total > 0 { known_total } else { task.total_size };
            let percent = if total_size > 0 {
                (downloaded as f64 / total_size as f64 * 100.0).round()
            } else {
                0.0
            };

            state.task_progress.lock().unwrap().insert(
                task.id,
                DownloadProgress {
                    total_bytes: total_size,
                    downloaded_bytes: downloaded,
                    speed: String::new(),
                    eta: String::new(),
                    percent,
                    phase: "downloading".to_string(),
                    message: format!("Downloaded {:.1}%", percent),
                    ..Default::default()
                },
            );

            last_update = Instant::now();
        }
    }

    file.flush()
        .await
        .map_err(|e| format!("flush partial file: {e}"))?;
    state
        .store
        .lock()
        .unwrap()
        .update_progress(task.id, downloaded)?;

    if total_size > 0 && downloaded < total_size {
        return Err(format!(
            "download ended early: {downloaded}/{total_size} bytes"
        ));
    }

    finalize_part_file(&part_path, destination).await?;
    maybe_finalize_audio_output(state, task, destination).await?;
    Ok(DownloadResult::Completed(downloaded))
}

#[allow(clippy::too_many_arguments)]
async fn download_segmented_file(
    state: &AppState,
    task: &TaskRow,
    client: reqwest::Client,
    url: &str,
    platform: Option<&str>,
    referer: Option<&str>,
    request_headers: Option<&str>,
    destination: &Path,
    total_size: u64,
    segment_count: u32,
    progress_offset: u64,
    cancel: Arc<AtomicBool>,
) -> Result<DownloadResult, String> {
    let ranges = segment_ranges(total_size, segment_count);
    if ranges.len() <= 1 {
        return Err("segmented download requires at least two ranges".to_string());
    }

    let segment_dir = segment_dir_path(destination);
    tokio::fs::create_dir_all(&segment_dir)
        .await
        .map_err(|e| format!("create segment directory: {e}"))?;

    let mut existing_total = 0u64;
    for (index, start, end) in &ranges {
        let part_path = segment_part_path(&segment_dir, *index);
        existing_total += current_segment_size(&part_path, end - start + 1).await?;
    }

    state
        .store
        .lock()
        .unwrap()
        .update_progress(task.id, progress_offset + existing_total)?;

    if existing_total >= total_size {
        merge_segment_parts(destination, &segment_dir, &ranges).await?;
        let _ = tokio::fs::remove_dir_all(&segment_dir).await;
        maybe_finalize_audio_output(state, task, destination).await?;
        return Ok(DownloadResult::Completed(total_size));
    }

    let aggregate = Arc::new(AtomicU64::new(existing_total));
    let semaphore = Arc::new(Semaphore::new(MAX_SEGMENT_CONCURRENCY));
    let mut handles = Vec::with_capacity(ranges.len());

    for (index, start, end) in ranges.iter().copied() {
        let permit = Arc::clone(&semaphore);
        let client = client.clone();
        let url = url.to_string();
        let segment_dir = segment_dir.clone();
        let state = (*state).clone();
        let cancel = Arc::clone(&cancel);
        let aggregate = Arc::clone(&aggregate);
        let platform = platform.map(str::to_string);
        let referer = referer.map(str::to_string);
        let request_headers = request_headers.map(str::to_string);
        let task_id = task.id;

        handles.push(tauri::async_runtime::spawn(async move {
            let _permit = permit
                .acquire_owned()
                .await
                .map_err(|e| format!("acquire segment slot: {e}"))?;
            download_segment_part(
                &state,
                task_id,
                &client,
                &url,
                &segment_dir,
                index,
                start,
                end,
                platform.as_deref(),
                referer.as_deref(),
                request_headers.as_deref(),
                progress_offset,
                aggregate,
                cancel,
            )
            .await
        }));
    }

    let mut paused = false;
    let mut first_error = None;
    for handle in handles {
        match handle.await {
            Ok(Ok(SegmentResult::Completed)) => {}
            Ok(Ok(SegmentResult::Paused)) => paused = true,
            Ok(Err(error)) => {
                cancel.store(true, Ordering::SeqCst);
                if first_error.is_none() {
                    first_error = Some(error);
                }
            }
            Err(error) => {
                cancel.store(true, Ordering::SeqCst);
                if first_error.is_none() {
                    first_error = Some(format!("join segment task: {error}"));
                }
            }
        }
    }

    if let Some(error) = first_error {
        return Err(error);
    }

    let downloaded = aggregate.load(Ordering::SeqCst).min(total_size);
    state
        .store
        .lock()
        .unwrap()
        .update_progress(task.id, progress_offset + downloaded)?;

    if paused || cancel.load(Ordering::SeqCst) {
        return Ok(DownloadResult::Paused);
    }

    for (index, start, end) in &ranges {
        let part_path = segment_part_path(&segment_dir, *index);
        let expected = end - start + 1;
        let actual = current_segment_size(&part_path, expected).await?;
        if actual < expected {
            return Err(format!(
                "segment {index} ended early: {actual}/{expected} bytes"
            ));
        }
    }

    merge_segment_parts(destination, &segment_dir, &ranges).await?;
    let _ = tokio::fs::remove_dir_all(&segment_dir).await;
    maybe_finalize_audio_output(state, task, destination).await?;
    Ok(DownloadResult::Completed(total_size))
}

#[allow(clippy::too_many_arguments)]
async fn download_segment_part(
    state: &AppState,
    task_id: i64,
    client: &reqwest::Client,
    url: &str,
    segment_dir: &Path,
    index: u32,
    start: u64,
    end: u64,
    platform: Option<&str>,
    referer: Option<&str>,
    request_headers: Option<&str>,
    progress_offset: u64,
    aggregate: Arc<AtomicU64>,
    cancel: Arc<AtomicBool>,
) -> Result<SegmentResult, String> {
    let part_path = segment_part_path(segment_dir, index);
    let expected_size = end - start + 1;

    for attempt in 0..MAX_SEGMENT_RETRIES {
        if cancel.load(Ordering::SeqCst) {
            return Ok(SegmentResult::Paused);
        }

        let existing_size = current_segment_size(&part_path, expected_size).await?;
        if existing_size >= expected_size {
            return Ok(SegmentResult::Completed);
        }

        let resume_from = start + existing_size;
        let response =
            match apply_media_headers(client.get(url), url, platform, referer, request_headers)
                .header(RANGE, format!("bytes={resume_from}-{end}"))
                .send()
                .await
            {
                Ok(response) => response,
                Err(_error) if attempt + 1 < MAX_SEGMENT_RETRIES => {
                    let delay_ms = 250 * (1u64 << attempt);
                    tokio::time::sleep(Duration::from_millis(delay_ms)).await;
                    continue;
                }
                Err(error) => return Err(format!("segment {index} request failed: {error}")),
            };

        if response.status() != reqwest::StatusCode::PARTIAL_CONTENT {
            return Err(format!(
                "segment {index} range request got HTTP {}",
                response.status()
            ));
        }

        let mut file = tokio::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&part_path)
            .await
            .map_err(|e| format!("open segment {index}: {e}"))?;

        let mut written_this_attempt = 0u64;
        let mut last_update = Instant::now();
        let mut stream = response.bytes_stream();
        let mut read_error = None;

        while let Some(chunk) = stream.next().await {
            if cancel.load(Ordering::SeqCst) {
                file.flush()
                    .await
                    .map_err(|e| format!("flush paused segment {index}: {e}"))?;
                return Ok(SegmentResult::Paused);
            }

            let chunk = match chunk {
                Ok(chunk) => chunk,
                Err(error) => {
                    read_error = Some(error.to_string());
                    break;
                }
            };

            let remaining = expected_size.saturating_sub(existing_size + written_this_attempt);
            if remaining == 0 {
                break;
            }
            let write_len = remaining.min(chunk.len() as u64) as usize;
            file.write_all(&chunk[..write_len])
                .await
                .map_err(|e| format!("write segment {index}: {e}"))?;
            written_this_attempt += write_len as u64;
            let downloaded =
                aggregate.fetch_add(write_len as u64, Ordering::SeqCst) + write_len as u64;

            if last_update.elapsed() >= Duration::from_millis(350) {
                state
                    .store
                    .lock()
                    .unwrap()
                    .update_progress(task_id, progress_offset + downloaded)?;
                last_update = Instant::now();
            }

            if existing_size + written_this_attempt >= expected_size {
                break;
            }
        }

        file.flush()
            .await
            .map_err(|e| format!("flush segment {index}: {e}"))?;
        let actual = current_segment_size(&part_path, expected_size).await?;
        state
            .store
            .lock()
            .unwrap()
            .update_progress(task_id, progress_offset + aggregate.load(Ordering::SeqCst))?;

        if let Some(error) = read_error {
            if attempt + 1 < MAX_SEGMENT_RETRIES {
                let delay_ms = 250 * (1u64 << attempt);
                tokio::time::sleep(Duration::from_millis(delay_ms)).await;
                continue;
            }
            return Err(format!("read segment {index}: {error}"));
        }

        if actual >= expected_size {
            return Ok(SegmentResult::Completed);
        }

        if attempt + 1 < MAX_SEGMENT_RETRIES {
            let delay_ms = 250 * (1u64 << attempt);
            tokio::time::sleep(Duration::from_millis(delay_ms)).await;
        }
    }

    let actual = current_segment_size(&part_path, expected_size).await?;
    Err(format!(
        "segment {index} ended early: {actual}/{expected_size} bytes"
    ))
}

enum SegmentResult {
    Completed,
    Paused,
}

fn segment_ranges(total_size: u64, segment_count: u32) -> Vec<(u32, u64, u64)> {
    if total_size == 0 {
        return Vec::new();
    }

    let count = segment_count.max(1);
    let segment_size = total_size.div_ceil(u64::from(count));
    (0..count)
        .filter_map(|index| {
            let start = u64::from(index) * segment_size;
            if start >= total_size {
                return None;
            }
            let end = (start + segment_size - 1).min(total_size - 1);
            Some((index, start, end))
        })
        .collect()
}

async fn current_segment_size(path: &Path, expected_size: u64) -> Result<u64, String> {
    let Ok(meta) = tokio::fs::metadata(path).await else {
        return Ok(0);
    };

    if meta.len() <= expected_size {
        return Ok(meta.len());
    }

    let file = tokio::fs::OpenOptions::new()
        .write(true)
        .open(path)
        .await
        .map_err(|e| format!("open oversized segment: {e}"))?;
    file.set_len(expected_size)
        .await
        .map_err(|e| format!("truncate oversized segment: {e}"))?;
    Ok(expected_size)
}

async fn merge_segment_parts(
    destination: &Path,
    segment_dir: &Path,
    ranges: &[(u32, u64, u64)],
) -> Result<(), String> {
    let part_path = part_file_path(destination);
    if tokio::fs::metadata(&part_path).await.is_ok() {
        tokio::fs::remove_file(&part_path)
            .await
            .map_err(|e| format!("replace partial file: {e}"))?;
    }

    let mut output = tokio::fs::File::create(&part_path)
        .await
        .map_err(|e| format!("create merged partial file: {e}"))?;
    for (index, start, end) in ranges {
        let segment_path = segment_part_path(segment_dir, *index);
        let expected = end - start + 1;
        let actual = current_segment_size(&segment_path, expected).await?;
        if actual < expected {
            return Err(format!(
                "segment {index} is incomplete: {actual}/{expected} bytes"
            ));
        }

        let mut segment = tokio::fs::File::open(&segment_path)
            .await
            .map_err(|e| format!("open segment {index}: {e}"))?;
        tokio::io::copy(&mut segment, &mut output)
            .await
            .map_err(|e| format!("merge segment {index}: {e}"))?;
    }
    output
        .flush()
        .await
        .map_err(|e| format!("flush merged partial file: {e}"))?;

    finalize_part_file(&part_path, destination).await
}

async fn download_bilibili_stream_pair(
    state: &AppState,
    task: &TaskRow,
    destination: &Path,
    cancel: Arc<AtomicBool>,
) -> Result<DownloadResult, String> {
    let audio_url = task
        .audio_url
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| "B站音频流缺失".to_string())?;
    let referer = task.referer.as_deref();
    let video_temp = sidecar_path(destination, "video.m4s");
    let audio_temp = sidecar_path(destination, "audio.m4s");

    let video_download = download_media_to_file(DownloadMediaArgs {
        state,
        task,
        url: &task.url,
        destination: &video_temp,
        platform: Some("bilibili"),
        referer,
        request_headers: task.request_headers.as_deref(),
        progress_offset: 0,
        cancel: Arc::clone(&cancel),
    })
    .await?;
    let DownloadResult::Completed(video_size) = video_download else {
        return Ok(DownloadResult::Paused);
    };

    let audio_download = download_media_to_file(DownloadMediaArgs {
        state,
        task,
        url: audio_url,
        destination: &audio_temp,
        platform: Some("bilibili"),
        referer,
        request_headers: task.audio_request_headers
            .as_deref()
            .or(task.request_headers.as_deref()),
        progress_offset: video_size,
        cancel,
    })
    .await?;
    if matches!(audio_download, DownloadResult::Paused) {
        return Ok(DownloadResult::Paused);
    }

    if tokio::fs::metadata(destination).await.is_ok() {
        tokio::fs::remove_file(destination)
            .await
            .map_err(|e| format!("replace existing output: {e}"))?;
    }

    state
        .ffmpeg
        .merge_audio_video(&audio_temp, &video_temp, destination)
        .await?;

    let _ = tokio::fs::remove_file(&audio_temp).await;
    let _ = tokio::fs::remove_file(&video_temp).await;

    let final_size = tokio::fs::metadata(destination)
        .await
        .map(|meta| meta.len())
        .unwrap_or(video_size);
    state
        .store
        .lock()
        .unwrap()
        .update_progress(task.id, final_size)?;

    Ok(DownloadResult::Completed(final_size))
}

async fn download_youtube_stream_pair(
    state: &AppState,
    task: &TaskRow,
    destination: &Path,
    cancel: Arc<AtomicBool>,
) -> Result<DownloadResult, String> {
    let audio_url = task
        .audio_url
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| "YouTube audio stream is missing".to_string())?;
    let referer = task.referer.as_deref();
    let video_temp = sidecar_path(destination, "video.stream");
    let audio_temp = sidecar_path(destination, "audio.stream");
    let video_temp_clone = video_temp.clone();
    let audio_temp_clone = audio_temp.clone();

    // 设置初始合并状态
    state.task_progress.lock().unwrap().insert(
        task.id,
        DownloadProgress {
            phase: "downloading".to_string(),
            merge_phase: "waiting".to_string(),
            ..Default::default()
        },
    );

    // 后台进度更新任务：每 400ms 读取文件大小，更新 task_progress
    let state_clone = state.clone();
    let task_id = task.id;
    let video_temp_for_progress = video_temp.clone();
    let audio_temp_for_progress = audio_temp.clone();
    let progress_handle = tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_millis(400));
        loop {
            interval.tick().await;
            let video_size = tokio::fs::metadata(&video_temp_for_progress)
                .await
                .map(|m| m.len())
                .unwrap_or(0);
            let audio_size = tokio::fs::metadata(&audio_temp_for_progress)
                .await
                .map(|m| m.len())
                .unwrap_or(0);
            let total = video_size + audio_size;
            state_clone.task_progress.lock().unwrap().insert(
                task_id,
                DownloadProgress {
                    total_bytes: total,
                    downloaded_bytes: total,
                    speed: String::new(),
                    eta: String::new(),
                    percent: 0.0,
                    phase: "downloading".to_string(),
                    message: if audio_size > 0 {
                        "视频 + 音频下载中".to_string()
                    } else {
                        "视频下载中".to_string()
                    },
                    video_total: video_size,
                    video_downloaded: video_size,
                    audio_total: audio_size,
                    audio_downloaded: audio_size,
                    merge_phase: "waiting".to_string(),
                },
            );
            // 同时更新 SQLite 总进度
            let _ = state_clone
                .store
                .lock()
                .unwrap()
                .update_progress(task_id, total);
        }
    });

    // 并行下载视频流和音频流
    let video_handle = tokio::spawn({
        let state = state.clone();
        let task_clone = task.clone();
        let cancel = Arc::clone(&cancel);
        let url = task.url.clone();
        let referer = referer.map(|s| s.to_string());
        let headers = task.request_headers.clone();
        async move {
            download_media_to_file(DownloadMediaArgs {
                state: &state,
                task: &task_clone,
                url: &url,
                destination: &video_temp_clone,
                platform: Some("youtube"),
                referer: referer.as_deref(),
                request_headers: headers.as_deref(),
                progress_offset: 0,
                cancel,
            })
            .await
        }
    });

    let audio_handle = tokio::spawn({
        let state = state.clone();
        let task_clone = task.clone();
        let cancel = Arc::clone(&cancel);
        let audio_url = audio_url.to_string();
        let referer = referer.map(|s| s.to_string());
        let headers = task
            .audio_request_headers
            .as_deref()
            .or(task.request_headers.as_deref())
            .map(|s| s.to_string());
        async move {
            download_media_to_file(DownloadMediaArgs {
                state: &state,
                task: &task_clone,
                url: &audio_url,
                destination: &audio_temp_clone,
                platform: Some("youtube"),
                referer: referer.as_deref(),
                request_headers: headers.as_deref(),
                progress_offset: 0,
                cancel,
            })
            .await
        }
    });

    // 等待两个下载都完成
    let video_result = video_handle
        .await
        .map_err(|e| format!("video download task failed: {e}"))?;
    let audio_result = audio_handle
        .await
        .map_err(|e| format!("audio download task failed: {e}"))?;

    // 停止进度更新任务
    progress_handle.abort();

    // 解析结果
    let video_result = video_result.map_err(|e| format!("video download failed: {e}"))?;
    let audio_result = audio_result.map_err(|e| format!("audio download failed: {e}"))?;

    // 检查是否有暂停
    if matches!(video_result, DownloadResult::Paused)
        || matches!(audio_result, DownloadResult::Paused)
    {
        return Ok(DownloadResult::Paused);
    }

    let video_size = match video_result {
        DownloadResult::Completed(size) => size,
        _ => return Err("video download failed".to_string()),
    };
    let audio_size = match audio_result {
        DownloadResult::Completed(size) => size,
        _ => return Err("audio download failed".to_string()),
    };

    // 合并阶段
    let premerge_size = video_size + audio_size;
    state.task_progress.lock().unwrap().insert(
        task.id,
        DownloadProgress {
            total_bytes: premerge_size,
            downloaded_bytes: premerge_size,
            phase: "merging".to_string(),
            merge_phase: "merging".to_string(),
            message: "正在合并音视频...".to_string(),
            ..Default::default()
        },
    );

    if tokio::fs::metadata(destination).await.is_ok() {
        tokio::fs::remove_file(destination)
            .await
            .map_err(|e| format!("replace existing output: {e}"))?;
    }

    state
        .ffmpeg
        .merge_audio_video(&audio_temp, &video_temp, destination)
        .await?;

    let _ = tokio::fs::remove_file(&audio_temp).await;
    let _ = tokio::fs::remove_file(&video_temp).await;

    let final_size = tokio::fs::metadata(destination)
        .await
        .map(|meta| meta.len())
        .unwrap_or(video_size);
    state
        .store
        .lock()
        .unwrap()
        .update_progress(task.id, final_size)?;

    // 标记完成
    state.task_progress.lock().unwrap().insert(
        task.id,
        DownloadProgress {
            total_bytes: final_size,
            downloaded_bytes: final_size,
            percent: 100.0,
            phase: "completed".to_string(),
            merge_phase: "done".to_string(),
            message: "下载完成".to_string(),
            video_downloaded: video_size,
            ..Default::default()
        },
    );

    Ok(DownloadResult::Completed(final_size))
}

/// yt-dlp 进度解析结果
enum YtDlpProgressLine {
    /// `[download] Destination: <file>` — 开始下载某个轨道
    Destination(String),
    /// `[download] 12.3% of ~300.00MiB at 5.00MiB/s` — 某个轨道的进度
    DownloadProgress { total: u64, downloaded: u64 },
    /// `[Merger] Merging formats ...` — 开始合并
    Merging,
}

/// 解析 yt-dlp stderr 输出行
fn parse_yt_dlp_line(line: &str) -> Option<YtDlpProgressLine> {
    let line = line.trim();

    // [Merger] Merging formats into "output.mp4"
    if line.starts_with("[Merger]") || line.starts_with("[ffmpeg]") {
        return Some(YtDlpProgressLine::Merging);
    }

    // [download] Destination: video.f137.mp4
    if let Some(rest) = line.strip_prefix("[download]").and_then(|s| s.strip_prefix(" Destination:")) {
        return Some(YtDlpProgressLine::Destination(rest.trim().to_string()));
    }

    // [download]  12.3% of ~300.00MiB at 5.00MiB/s ETA 01:00
    if line.starts_with("[download]") && line.contains('%') && line.contains(" of ") {
        let after_prefix = &line["[download]".len()..];
        let pct_part = after_prefix.trim_start();
        let pct_str = pct_part.split('%').next()?.trim();
        let percent: f64 = pct_str.parse().ok()?;

        let after_pct = &pct_part[pct_part.find('%')? + 1..];
        let size_start = after_pct.find(" of ")? + " of ".len();
        let size_str = after_pct[size_start..]
            .split_whitespace()
            .next()?
            .trim_start_matches('~');
        let total = parse_yt_dlp_size(size_str)?;
        let downloaded = (percent / 100.0 * total as f64) as u64;

        return Some(YtDlpProgressLine::DownloadProgress { total, downloaded });
    }

    None
}

/// 按 `\r` 或 `\n` 分割的行读取器（yt-dlp 进度用 `\r` 覆写同一行）
struct CarriageReturnReader<R> {
    inner: BufReader<R>,
    buf: Vec<u8>,
}

impl<R: std::io::Read> CarriageReturnReader<R> {
    fn new(reader: R) -> Self {
        Self {
            inner: BufReader::new(reader),
            buf: Vec::with_capacity(4096),
        }
    }

    fn read_line_crlf(&mut self) -> std::io::Result<usize> {
        self.buf.clear();
        let mut byte = [0u8; 1];
        loop {
            match self.inner.read(&mut byte) {
                Ok(0) => {
                    if self.buf.is_empty() {
                        return Ok(0);
                    }
                    return Ok(self.buf.len());
                }
                Ok(_) => {
                    if byte[0] == b'\r' || byte[0] == b'\n' {
                        return Ok(self.buf.len());
                    }
                    self.buf.push(byte[0]);
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            }
        }
    }
}

/// 解析 yt-dlp 大小字符串（如 `300.00MiB`, `1.5GiB`, `50.00KiB`）为字节数
fn parse_yt_dlp_size(s: &str) -> Option<u64> {
    let s = s.trim();
    let (num_str, unit) = if let Some(pos) = s.find(|c: char| c.is_alphabetic()) {
        (&s[..pos], &s[pos..])
    } else {
        (s, "")
    };
    let num: f64 = num_str.parse().ok()?;
    let multiplier = match unit {
        "B" => 1.0,
        "KiB" | "KB" => 1024.0,
        "MiB" | "MB" => 1024.0 * 1024.0,
        "GiB" | "GB" => 1024.0 * 1024.0 * 1024.0,
        "TiB" | "TB" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
        _ => 1.0,
    };
    Some((num * multiplier) as u64)
}

async fn download_youtube_with_yt_dlp(
    state: &AppState,
    task: &TaskRow,
    destination: &Path,
    cancel: Arc<AtomicBool>,
) -> Result<DownloadResult, String> {
    let page_url = youtube_page_url_for_task(task).ok_or_else(|| {
        "YouTube page URL is missing; refresh the video page and start the download again"
            .to_string()
    })?;
    let yt_dlp = find_yt_dlp_binary().ok_or_else(|| {
        "yt-dlp not found; install yt-dlp or put yt-dlp.exe next to the app".to_string()
    })?;

    if let Some(parent) = destination.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("create download directory: {e}"))?;
    }
    if tokio::fs::metadata(destination).await.is_ok() {
        tokio::fs::remove_file(destination)
            .await
            .map_err(|e| format!("replace existing output: {e}"))?;
    }

    let format_selector = task
        .format_selector
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or("bv*+ba/b");

    // 使用 std::process::Command（确保 creation_flags 生效）
    let mut cmd = std::process::Command::new(&yt_dlp);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    // 禁用 Python 缓冲，让 stderr 进度行实时输出
    cmd.env("PYTHONUNBUFFERED", "1");
    // 从 destination 文件扩展名确定输出格式，确保与 filename 一致
    let merge_format = destination
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("mp4");
    cmd
        .arg("--no-playlist")
        .arg("--newline")
        .arg("--concurrent-fragments")
        .arg("8")
        .arg("--retries")
        .arg("10")
        .arg("--fragment-retries")
        .arg("10")
        .arg("--throttled-rate")
        .arg("100K")
        .arg("--ffmpeg-location")
        .arg(state.ffmpeg.binary())
        .arg("-f")
        .arg(format_selector)
        .arg("--merge-output-format")
        .arg(merge_format)
        .arg("-o")
        .arg(destination)
        .arg(&page_url);
    if let Some(proxy) = configured_proxy_url() {
        cmd.arg("--proxy").arg(proxy);
    }
    if let Some(referer) = task
        .referer
        .as_deref()
        .filter(|value| !value.trim().is_empty())
    {
        cmd.arg("--referer").arg(referer);
    }
    append_yt_dlp_std_headers_std(&mut cmd, task.request_headers.as_deref());

    let mut child = cmd
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("start yt-dlp: {e}"))?;

    // 读取 yt-dlp stderr 实时解析进度（区分视频/音频/合并阶段）
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let stderr_thread = stderr.map(|stderr| {
    std::thread::spawn(move || {
        let reader = BufReader::new(stderr);
        for line in reader.lines() {
        match line {
            Ok(line) => {
                eprintln!("{}", line);
            }
            Err(err) => {
                eprintln!("stderr read error: {}", err);
                break;
            }
        }
    }
    })
});
    let task_id_for_thread = task.id;
    let state_for_thread = state.clone();
    let stderr_log = Arc::new(Mutex::new(String::new()));
    let stderr_log_clone = stderr_log.clone();
    let mut stdout_thread  = stdout.map(|stdout| {
        std::thread::spawn(move || {
            let mut reader = CarriageReturnReader::new(stdout);
            // 0 = 尚未确定, 1 = 视频轨道, 2 = 音频轨道
            let mut track_index: u8 = 0;
            let mut video_total: u64 = 0;
            let mut video_downloaded: u64 = 0;
            let mut audio_total: u64 = 0;
            let mut audio_downloaded: u64 = 0;

            loop {
                match reader.read_line_crlf() {
                    Ok(0) => break,
                    Err(_) => break,
                    Ok(_) => {
                        let line = String::from_utf8_lossy(&reader.buf).to_string();
                        let trimmed = line.trim();
                        if trimmed.contains("ERROR") || trimmed.contains("error") {
                            stderr_log_clone.lock().unwrap().push_str(&line);
                            stderr_log_clone.lock().unwrap().push('\n');
                        }

                        match parse_yt_dlp_line(&line) {
                            Some(YtDlpProgressLine::Destination(_filename)) => {
                                track_index += 1;
                            }
                            Some(YtDlpProgressLine::DownloadProgress { total, downloaded, .. }) => {
                                if track_index == 1 {
                                    video_total = total;
                                    video_downloaded = downloaded;
                                } else if track_index >= 2 {
                                    audio_total = total;
                                    audio_downloaded = downloaded;
                                }
                                // 更新 SQLite（总进度 = 视频 + 音频已下载）
                                let _ = state_for_thread
                                    .store
                                    .lock()
                                    .unwrap()
                                    .update_progress(task_id_for_thread, video_downloaded + audio_downloaded);
                                // 更新内存进度（含分阶段信息）
                                let total_all = video_total + audio_total;
                                let downloaded_all = video_downloaded + audio_downloaded;
                                state_for_thread.task_progress.lock().unwrap().insert(
                                    task_id_for_thread,
                                    DownloadProgress {
                                        total_bytes: total_all,
                                        downloaded_bytes: downloaded_all,
                                        speed: String::new(),
                                        eta: String::new(),
                                        percent: if total_all > 0 {
                                            (downloaded_all as f64 / total_all as f64 * 100.0).round()
                                        } else {
                                            0.0
                                        },
                                        phase: "downloading".to_string(),
                                        message: if audio_total > 0 {
                                            format!("视频 {:.0}% · 音频 {:.0}%",
                                                if video_total > 0 { video_downloaded as f64 / video_total as f64 * 100.0 } else { 0.0 },
                                                audio_downloaded as f64 / audio_total as f64 * 100.0,
                                            )
                                        } else if video_total > 0 {
                                            format!("视频 {:.0}%", video_downloaded as f64 / video_total as f64 * 100.0)
                                        } else {
                                            String::new()
                                        },
                                        video_total,
                                        video_downloaded,
                                        audio_total,
                                        audio_downloaded,
                                        merge_phase: "waiting".to_string(),
                                    },
                                );
                            }
                            Some(YtDlpProgressLine::Merging) => {
                                state_for_thread.task_progress.lock().unwrap().insert(
                                    task_id_for_thread,
                                    DownloadProgress {
                                        total_bytes: video_total + audio_total,
                                        downloaded_bytes: video_total + audio_total,
                                        speed: String::new(),
                                        eta: String::new(),
                                        percent: 100.0,
                                        phase: "merging".to_string(),
                                        message: "正在合并音视频...".to_string(),
                                        video_total,
                                        video_downloaded,
                                        audio_total,
                                        audio_downloaded,
                                        merge_phase: "merging".to_string(),
                                    },
                                );
                            }
                            None => {}
                        }
                    }
                }
            }
        })
    });

    loop {
        if cancel.load(Ordering::SeqCst) {
            let _ = child.kill();
            return Ok(DownloadResult::Paused);
        }
        match child.try_wait().map_err(|e| format!("wait yt-dlp: {e}"))? {
            Some(status) => {
                if let Some(handle) = stdout_thread .take() {
                    let _ = handle.join();
                }
                if !status.success() {
                    let err_msg = stderr_log.lock().unwrap().trim().to_string();
                    return Err(format!(
                        "yt-dlp failed with exit code {:?}: {}",
                        status.code(),
                        if err_msg.is_empty() {
                            "unknown error".to_string()
                        } else {
                            err_msg
                        }
                    ));
                }
                break;
            }
            None => {
                tokio::time::sleep(Duration::from_millis(250)).await;
            }
        }
    }

    if let Some(handle) = stdout_thread {
        let _ = handle.join();
    }

    if let Some(handle) = stderr_thread {
        let _ = handle.join();
    }

    // yt-dlp 输出文件可能扩展名有变化，用 fallback 查找
    let (final_size, actual_path) = resolve_output_file_size(destination)
        .await
        .map_err(|e| format!("read yt-dlp output file: {e}"))?;
    // 如果 yt-dlp 改变了文件扩展名（如 .mp4 → .mkv），更新数据库中的 filename
    if let Some(ref actual) = actual_path {
        if let Some(actual_name) = actual.file_name().and_then(|n| n.to_str()) {
            let _ = state.store.lock().unwrap().update_filename(task.id, actual_name);
        }
    }
    state
        .store
        .lock()
        .unwrap()
        .update_progress(task.id, final_size)?;

    Ok(DownloadResult::Completed(final_size))
}

async fn download_bilibili_dash(
    state: &AppState,
    task: &TaskRow,
    destination: &Path,
    cancel: Arc<AtomicBool>,
) -> Result<DownloadResult, String> {
    let url = normalize_media_url(&task.url);
    if let Some(parent) = destination.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("create download directory: {e}"))?;
    }

    let client = media_http_client()?;
    let response = apply_media_headers(
        client.get(&url),
        &url,
        Some("bilibili"),
        Some(&url),
        task.request_headers.as_deref(),
    )
    .send()
    .await
    .map_err(|e| format!("fetch bilibili page: {e}"))?;

    if !response.status().is_success() {
        return Err(format!(
            "fetch bilibili page got HTTP {}",
            response.status()
        ));
    }

    let html = response
        .text()
        .await
        .map_err(|e| format!("read bilibili page: {e}"))?;
    let playinfo = extract_bilibili_playinfo(&html)
        .ok_or_else(|| "B站页面里没有找到 DASH 播放信息".to_string())?;
    let (videos, audios) = parse_bilibili_dash(&playinfo);
    let video = select_best_bilibili_video(&videos)
        .cloned()
        .ok_or_else(|| "B站播放信息里没有可下载的视频流".to_string())?;
    let audio = select_best_bilibili_audio(&audios).cloned();

    let video_temp = sidecar_path(destination, "video.m4s");
    let audio_temp = sidecar_path(destination, "audio.m4s");

    let video_download = download_media_to_file(DownloadMediaArgs {
        state,
        task,
        url: &video.url,
        destination: &video_temp,
        platform: Some("bilibili"),
        referer: Some(&task.url),
        request_headers: task.request_headers.as_deref(),
        progress_offset: 0,
        cancel: Arc::clone(&cancel),
    })
    .await?;
    let DownloadResult::Completed(video_size) = video_download else {
        return Ok(DownloadResult::Paused);
    };

    let has_audio = audio.is_some();
    if let Some(audio) = audio {
        let audio_download = download_media_to_file(DownloadMediaArgs {
            state,
            task,
            url: &audio.url,
            destination: &audio_temp,
            platform: Some("bilibili"),
            referer: Some(&task.url),
            request_headers: task.audio_request_headers
                .as_deref()
                .or(task.request_headers.as_deref()),
            progress_offset: video_size,
            cancel,
        })
        .await?;
        if matches!(audio_download, DownloadResult::Paused) {
            return Ok(DownloadResult::Paused);
        }
    }

    if tokio::fs::metadata(destination).await.is_ok() {
        tokio::fs::remove_file(destination)
            .await
            .map_err(|e| format!("replace existing output: {e}"))?;
    }

    if has_audio {
        state
            .ffmpeg
            .merge_audio_video(&audio_temp, &video_temp, destination)
            .await?;
        let _ = tokio::fs::remove_file(&audio_temp).await;
    } else {
        state.ffmpeg.remux_to_mp4(&video_temp, destination).await?;
    }
    let _ = tokio::fs::remove_file(&video_temp).await;

    let final_size = tokio::fs::metadata(destination)
        .await
        .map(|meta| meta.len())
        .unwrap_or(video_size);
    state
        .store
        .lock()
        .unwrap()
        .update_progress(task.id, final_size)?;

    Ok(DownloadResult::Completed(final_size))
}

struct DownloadMediaArgs<'a> {
    state: &'a AppState,
    task: &'a TaskRow,
    url: &'a str,
    destination: &'a Path,
    platform: Option<&'a str>,
    referer: Option<&'a str>,
    request_headers: Option<&'a str>,
    progress_offset: u64,
    cancel: Arc<AtomicBool>,
}

async fn download_media_to_file(args: DownloadMediaArgs<'_>) -> Result<DownloadResult, String> {
    let url = normalize_media_url(args.url);
    let url = url.as_str();
    if let Some(parent) = args.destination.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("create media directory: {e}"))?;
    }

    let client = media_http_client()?;
    let info = get_file_info_with_headers(&client, url, args.platform, args.referer, args.request_headers)
        .await
        .unwrap_or(FileInfo {
            size: 0,
            accept_ranges: false,
            mime_type: None,
        });
    let known_total = info.size;
    if known_total > 0 && args.progress_offset + known_total > args.task.total_size {
        args.state
            .store
            .lock()
            .unwrap()
            .update_total_size(args.task.id, args.progress_offset + known_total)?;
    }

    let segment_count = choose_segment_count(known_total);
    if segment_count > args.task.segments {
        args.state
            .store
            .lock()
            .unwrap()
            .update_segments(args.task.id, segment_count)?;
    }
    let accepts_ranges = if known_total > 0 && segment_count > 1 {
        probe_range_support(&client, url, args.platform, args.referer, args.request_headers)
            .await
            .unwrap_or(info.accept_ranges)
    } else {
        info.accept_ranges
    };

    let existing_size = tokio::fs::metadata(args.destination)
        .await
        .map(|meta| meta.len())
        .unwrap_or(0);
    if known_total > 0 && existing_size >= known_total {
        args.state
            .store
            .lock()
            .unwrap()
            .update_progress(args.task.id, args.progress_offset + known_total)?;
        return Ok(DownloadResult::Completed(known_total));
    }

    let segment_dir = segment_dir_path(args.destination);
    let has_segment_parts = tokio::fs::metadata(&segment_dir).await.is_ok();
    if known_total > 0
        && accepts_ranges
        && segment_count > 1
        && (existing_size == 0 || has_segment_parts)
    {
        return download_segmented_file(
            args.state,
            args.task,
            client.clone(),
            url,
            args.platform,
            args.referer,
            args.request_headers,
            args.destination,
            known_total,
            segment_count,
            args.progress_offset,
            args.cancel,
        )
        .await;
    }

    let mut resume_from = if accepts_ranges && existing_size > 0 {
        existing_size
    } else {
        0
    };

    if known_total > 0 && resume_from >= known_total {
        args.state
            .store
            .lock()
            .unwrap()
            .update_progress(args.task.id, args.progress_offset + known_total)?;
        return Ok(DownloadResult::Completed(known_total));
    }

    let mut request = apply_initial_media_range(
        apply_media_headers(client.get(url), url, args.platform, args.referer, args.request_headers),
        url,
    );
    if resume_from > 0 {
        request = request.header(RANGE, format!("bytes={resume_from}-"));
    }

    let mut response = request
        .send()
        .await
        .map_err(|e| format!("media request failed: {e}"))?;
    let mut status = response.status();
    if should_retry_without_range(url, status) {
        resume_from = 0;
        response = apply_media_headers(client.get(url), url, args.platform, args.referer, args.request_headers)
            .send()
            .await
            .map_err(|e| format!("media retry failed: {e}"))?;
        status = response.status();
    }
    if resume_from > 0 && status != reqwest::StatusCode::PARTIAL_CONTENT {
        resume_from = 0;
    }
    if !status.is_success() && status != reqwest::StatusCode::PARTIAL_CONTENT {
        return Err(format!("media request got HTTP {status}"));
    }

    let response_len = response.content_length().unwrap_or(0);
    let total_size = if known_total > 0 {
        known_total
    } else {
        resume_from + response_len
    };
    if total_size > 0 && args.progress_offset + total_size > args.task.total_size {
        args.state
            .store
            .lock()
            .unwrap()
            .update_total_size(args.task.id, args.progress_offset + total_size)?;
    }

    let mut file = if resume_from > 0 {
        tokio::fs::OpenOptions::new()
            .append(true)
            .open(args.destination)
            .await
            .map_err(|e| format!("open media temp file: {e}"))?
    } else {
        tokio::fs::File::create(args.destination)
            .await
            .map_err(|e| format!("create media temp file: {e}"))?
    };
    let mut downloaded = resume_from;
    args.state
        .store
        .lock()
        .unwrap()
        .update_progress(args.task.id, args.progress_offset + downloaded)?;
    let mut last_update = Instant::now();
    let mut stream = response.bytes_stream();

    while let Some(chunk) = stream.next().await {
        if args.cancel.load(Ordering::SeqCst) {
            file.flush()
                .await
                .map_err(|e| format!("flush paused media file: {e}"))?;
            return Ok(DownloadResult::Paused);
        }

        let chunk = chunk.map_err(|e| format!("read media body: {e}"))?;
        file.write_all(&chunk)
            .await
            .map_err(|e| format!("write media temp file: {e}"))?;
        downloaded += chunk.len() as u64;

        if last_update.elapsed() >= Duration::from_millis(350) {
            args.state
                .store
                .lock()
                .unwrap()
                .update_progress(args.task.id, args.progress_offset + downloaded)?;
            last_update = Instant::now();
        }
    }

    file.flush()
        .await
        .map_err(|e| format!("flush media temp file: {e}"))?;
    args.state
        .store
        .lock()
        .unwrap()
        .update_progress(args.task.id, args.progress_offset + downloaded)?;

    if total_size > 0 && downloaded < total_size {
        return Err(format!(
            "media download ended early: {downloaded}/{total_size} bytes"
        ));
    }

    Ok(DownloadResult::Completed(downloaded))
}

async fn finalize_part_file(part_path: &Path, destination: &Path) -> Result<(), String> {
    if tokio::fs::metadata(destination).await.is_ok() {
        tokio::fs::remove_file(destination)
            .await
            .map_err(|e| format!("replace existing file: {e}"))?;
    }
    tokio::fs::rename(part_path, destination)
        .await
        .map_err(|e| format!("finalize download: {e}"))?;
    Ok(())
}

fn is_audio_extraction_task(task: &TaskRow) -> bool {
    task.filename.to_ascii_lowercase().ends_with(".mp3")
        && matches!(
            task.platform.as_deref(),
            Some("douyin") | Some("youtube") | Some("bilibili") | Some("xiaohongshu")
        )
}

async fn maybe_finalize_audio_output(
    state: &AppState,
    task: &TaskRow,
    destination: &Path,
) -> Result<(), String> {
    if !is_audio_extraction_task(task) {
        return Ok(());
    }

    let mp3_temp = sidecar_path(destination, "audio.mp3");
    if tokio::fs::metadata(&mp3_temp).await.is_ok() {
        tokio::fs::remove_file(&mp3_temp)
            .await
            .map_err(|e| format!("replace temporary mp3: {e}"))?;
    }

    state
        .ffmpeg
        .extract_audio_to_mp3(destination, &mp3_temp)
        .await?;

    if tokio::fs::metadata(destination).await.is_ok() {
        tokio::fs::remove_file(destination)
            .await
            .map_err(|e| format!("replace audio output: {e}"))?;
    }

    tokio::fs::rename(&mp3_temp, destination)
        .await
        .map_err(|e| format!("finalize mp3 output: {e}"))?;
    Ok(())
}

fn choose_segment_count(size: u64) -> u32 {
    match size {
        0..=10_485_760 => 1,
        10_485_761..=104_857_600 => 4,
        104_857_601..=1_073_741_824 => 8,
        _ => 16,
    }
}

fn infer_filename_from_url(url: &str) -> String {
    let candidate = url
        .split('?')
        .next()
        .unwrap_or(url)
        .split('#')
        .next()
        .unwrap_or(url)
        .rsplit('/')
        .next()
        .unwrap_or("download");
    if candidate.trim().is_empty() {
        "download.bin".to_string()
    } else if candidate.contains('.') {
        candidate.to_string()
    } else {
        format!("{candidate}.bin")
    }
}

fn sanitize_filename(filename: &str) -> String {
    let basename = Path::new(filename)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(filename)
        .trim();
    let cleaned: String = basename
        .chars()
        .map(|ch| match ch {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            _ => ch,
        })
        .collect();

    if cleaned.is_empty() {
        "download.bin".to_string()
    } else {
        cleaned
    }
}

fn normalize_media_url(url: &str) -> String {
    if !is_youtube_media_url(url) {
        return url.to_string();
    }

    let Ok(mut parsed) = reqwest::Url::parse(url) else {
        return url.to_string();
    };
    let filtered_pairs = parsed
        .query_pairs()
        .filter(|(key, _)| !matches!(key.as_ref(), "range" | "rn" | "rbuf"))
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect::<Vec<_>>();
    parsed.set_query(None);
    if !filtered_pairs.is_empty() {
        let mut pairs = parsed.query_pairs_mut();
        for (key, value) in filtered_pairs {
            pairs.append_pair(&key, &value);
        }
    }
    parsed.to_string()
}

fn resolve_destination(filename: &str, save_path: Option<&str>) -> PathBuf {
    let Some(raw_path) = save_path.map(str::trim).filter(|value| !value.is_empty()) else {
        return default_download_dir_path().join(filename);
    };

    let raw_path = PathBuf::from(raw_path);
    let path = if raw_path.is_absolute() {
        raw_path
    } else {
        resolve_relative_path(&raw_path)
    };

    if path_looks_like_file(&path, filename) {
        path
    } else {
        path.join(filename)
    }
}

fn resolve_relative_path(path: &Path) -> PathBuf {
    let mut components = path.components();
    if let Some(Component::Normal(first)) = components.next() {
        let first = first.to_string_lossy();
        if first.eq_ignore_ascii_case("download")
            || first.eq_ignore_ascii_case("downloads")
            || first == "下载"
        {
            return default_download_dir_path().join(components.as_path());
        }
    }

    dirs_next::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(path)
}

fn path_looks_like_file(path: &Path, filename: &str) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(|name| name.eq_ignore_ascii_case(filename))
        .unwrap_or(false)
        || path.extension().is_some()
}

fn default_download_dir_path() -> PathBuf {
    dirs_next::download_dir()
        .or_else(dirs_next::home_dir)
        .unwrap_or_else(|| PathBuf::from("."))
}

fn media_http_client() -> Result<reqwest::Client, String> {
    let mut builder = reqwest::Client::builder();
    if let Some(proxy_url) = configured_proxy_url() {
        let proxy = reqwest::Proxy::all(&proxy_url)
            .map_err(|e| format!("configure proxy {proxy_url}: {e}"))?;
        builder = builder.proxy(proxy);
    }
    builder
        .build()
        .map_err(|e| format!("create HTTP client: {e}"))
}

fn configured_proxy_url() -> Option<String> {
    env_proxy_url().or_else(windows_internet_proxy_url)
}

fn env_proxy_url() -> Option<String> {
    ["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy"]
        .into_iter()
        .filter_map(|name| std::env::var(name).ok())
        .map(|value| value.trim().to_string())
        .find(|value| !value.is_empty())
        .map(normalize_proxy_url)
}

#[cfg(target_os = "windows")]
fn windows_internet_proxy_url() -> Option<String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let settings = hkcu
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Internet Settings")
        .ok()?;
    let proxy_enabled: u32 = settings.get_value("ProxyEnable").ok()?;
    if proxy_enabled == 0 {
        return None;
    }
    let proxy_server: String = settings.get_value("ProxyServer").ok()?;
    proxy_from_proxy_server(&proxy_server).map(normalize_proxy_url)
}

#[cfg(not(target_os = "windows"))]
fn windows_internet_proxy_url() -> Option<String> {
    None
}

fn proxy_from_proxy_server(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    if !trimmed.contains(';') {
        return Some(trimmed.to_string());
    }
    for key in ["https", "http", "socks"] {
        if let Some(proxy) = trimmed.split(';').find_map(|part| {
            let (name, proxy) = part.split_once('=')?;
            name.eq_ignore_ascii_case(key)
                .then(|| proxy.trim().to_string())
        }) {
            if !proxy.is_empty() {
                return Some(proxy);
            }
        }
    }
    None
}

fn normalize_proxy_url(value: String) -> String {
    if value.contains("://") {
        value
    } else {
        format!("http://{value}")
    }
}

async fn get_file_info_with_headers(
    client: &reqwest::Client,
    url: &str,
    platform: Option<&str>,
    referer: Option<&str>,
    request_headers: Option<&str>,
) -> Result<FileInfo, String> {
    let resp = apply_media_headers(client.head(url), url, platform, referer, request_headers)
        .send()
        .await
        .map_err(|e| format!("HEAD request failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("HEAD request got HTTP {}", resp.status()));
    }

    let size = resp
        .headers()
        .get(reqwest::header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0);

    let accept_ranges = resp
        .headers()
        .get(reqwest::header::ACCEPT_RANGES)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.eq_ignore_ascii_case("bytes"))
        .unwrap_or(false);

    let mime_type = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.to_string());

    Ok(FileInfo {
        size,
        accept_ranges,
        mime_type,
    })
}

fn apply_media_headers(
    request: reqwest::RequestBuilder,
    url: &str,
    platform: Option<&str>,
    referer: Option<&str>,
    request_headers: Option<&str>,
) -> reqwest::RequestBuilder {
    let forwarded_headers = request_headers.and_then(parse_forwarded_request_headers);
    let request = if forwarded_has_header(&forwarded_headers, USER_AGENT) {
        request
    } else {
        request.header(USER_AGENT, BROWSER_USER_AGENT)
    };
    let request = if forwarded_has_header(&forwarded_headers, ACCEPT) {
        request
    } else {
        request.header(ACCEPT, "*/*")
    };

    let referer = referer
        .filter(|value| !value.trim().is_empty())
        .map(str::to_string)
        .or_else(|| default_media_referer(url, platform).map(str::to_string));

    let request = if let Some(referer) =
        referer.filter(|_| !forwarded_has_header(&forwarded_headers, REFERER))
    {
        request.header(REFERER, referer)
    } else {
        request
    };

    let request = if let Some(origin) = default_media_origin(url, platform)
        .filter(|_| !forwarded_has_header_name(&forwarded_headers, "origin"))
    {
        request.header("Origin", origin)
    } else {
        request
    };

    apply_forwarded_request_headers(request, forwarded_headers)
}

fn apply_forwarded_request_headers(
    request: reqwest::RequestBuilder,
    request_headers: Option<Vec<(HeaderName, HeaderValue)>>,
) -> reqwest::RequestBuilder {
    let Some(headers) = request_headers else {
        return request;
    };

    headers.into_iter().fold(request, |request, (name, value)| {
        request.header(name, value)
    })
}

fn forwarded_has_header(
    headers: &Option<Vec<(HeaderName, HeaderValue)>>,
    target: HeaderName,
) -> bool {
    headers
        .as_ref()
        .is_some_and(|headers| headers.iter().any(|(name, _)| name == target))
}

fn forwarded_has_header_name(
    headers: &Option<Vec<(HeaderName, HeaderValue)>>,
    target: &str,
) -> bool {
    headers
        .as_ref()
        .is_some_and(|headers| headers.iter().any(|(name, _)| name.as_str() == target))
}

fn parse_forwarded_request_headers(headers: &str) -> Option<Vec<(HeaderName, HeaderValue)>> {
    let value = serde_json::from_str::<HashMap<String, String>>(headers).ok()?;
    let headers = value
        .into_iter()
        .filter_map(|(name, value)| {
            let lower = name.to_ascii_lowercase();
            if !is_forwarded_request_header_allowed(&lower) {
                return None;
            }
            let name = HeaderName::from_bytes(lower.as_bytes()).ok()?;
            let value = HeaderValue::from_str(&value).ok()?;
            Some((name, value))
        })
        .collect::<Vec<_>>();
    (!headers.is_empty()).then_some(headers)
}

fn is_forwarded_request_header_allowed(name: &str) -> bool {
    matches!(
        name,
        "accept"
            | "accept-language"
            | "cookie"
            | "origin"
            | "referer"
            | "user-agent"
            | "x-client-data"
            | "x-goog-visitor-id"
            | "x-youtube-client-name"
            | "x-youtube-client-version"
    )
}

fn serialize_request_headers(
    headers: Option<&HashMap<String, String>>,
) -> Result<Option<String>, String> {
    headers
        .filter(|value| !value.is_empty())
        .map(serde_json::to_string)
        .transpose()
        .map_err(|e| format!("serialize request headers: {e}"))
}

fn apply_initial_media_range(
    request: reqwest::RequestBuilder,
    url: &str,
) -> reqwest::RequestBuilder {
    if is_bilibili_media_url(url) || is_youtube_media_url(url) {
        request.header(RANGE, "bytes=0-")
    } else {
        request
    }
}

async fn probe_range_support(
    client: &reqwest::Client,
    url: &str,
    platform: Option<&str>,
    referer: Option<&str>,
    request_headers: Option<&str>,
) -> Result<bool, String> {
    let response = apply_media_headers(client.get(url), url, platform, referer, request_headers)
        .header(RANGE, "bytes=0-0")
        .send()
        .await
        .map_err(|e| format!("range probe failed: {e}"))?;
    Ok(response.status() == reqwest::StatusCode::PARTIAL_CONTENT)
}

fn should_retry_without_range(url: &str, status: reqwest::StatusCode) -> bool {
    (is_bilibili_media_url(url) || is_youtube_media_url(url))
        && matches!(
            status,
            reqwest::StatusCode::BAD_REQUEST
                | reqwest::StatusCode::FORBIDDEN
                | reqwest::StatusCode::RANGE_NOT_SATISFIABLE
        )
}

fn default_media_referer(url: &str, platform: Option<&str>) -> Option<&'static str> {
    let lower = url.to_ascii_lowercase();
    match platform.unwrap_or_default() {
        "bilibili" => Some("https://www.bilibili.com/"),
        "xiaohongshu" => Some("https://www.xiaohongshu.com/"),
        "douyin" => Some("https://www.douyin.com/"),
        "youtube" => Some("https://www.youtube.com/"),
        _ if lower.contains("bilivideo.com") => Some("https://www.bilibili.com/"),
        _ if lower.contains("xhscdn.com") || lower.contains("sns-video") => {
            Some("https://www.xiaohongshu.com/")
        }
        _ if lower.contains("douyinvod.com") => Some("https://www.douyin.com/"),
        _ => None,
    }
}

fn default_media_origin(url: &str, platform: Option<&str>) -> Option<&'static str> {
    let lower = url.to_ascii_lowercase();
    match platform.unwrap_or_default() {
        "bilibili" => Some("https://www.bilibili.com"),
        "xiaohongshu" => Some("https://www.xiaohongshu.com"),
        "douyin" => Some("https://www.douyin.com"),
        "youtube" => Some("https://www.youtube.com"),
        _ if lower.contains("bilivideo.com") => Some("https://www.bilibili.com"),
        _ if lower.contains("xhscdn.com") || lower.contains("sns-video") => {
            Some("https://www.xiaohongshu.com")
        }
        _ if lower.contains("douyinvod.com") => Some("https://www.douyin.com"),
        _ => None,
    }
}

fn normalize_download_filename(
    filename: &str,
    url: &str,
    platform: Option<&str>,
    audio_url: Option<&str>,
    mime_type: Option<&str>,
    output_format: Option<&str>,
) -> String {
    let lower_name = filename.to_ascii_lowercase();
    let lower_url = url.to_ascii_lowercase();
    if matches!(platform, Some("youtube")) {
        // 1. 优先用 output_format（扩展显式传来的格式）
        // 2. 其次用 filename 已有的视频扩展名（扩展已根据流类型设好）
        // 3. 最后 fallback 到 URL 推断
        let extension = output_format
            .filter(|f| *f == "mkv" || *f == "mp4")
            .or_else(|| existing_video_extension(&lower_name))
            .unwrap_or_else(|| youtube_output_extension(url, audio_url, mime_type));
        if lower_name.ends_with(".m4s")
            || lower_name.ends_with(".m4a")
            || lower_name.ends_with(".bin")
            || !lower_name.contains('.')
            || lower_url.contains("youtube.com/watch")
            || lower_url.contains("googlevideo.com")
            || lower_url.contains("youtube.com/videoplayback")
        {
            return force_extension(filename, extension);
        }
    }

    let needs_mp4 = matches!(
        platform,
        Some("bilibili") | Some("xiaohongshu") | Some("douyin")
    ) && (lower_name.ends_with(".m4s")
        || lower_name.ends_with(".m4a")
        || lower_name.ends_with(".bin")
        || !lower_name.contains('.')
        || lower_url.contains("bilibili.com/video/")
        || lower_url.contains("bilibili.com/bangumi/play/"));

    if needs_mp4 {
        force_extension(filename, "mp4")
    } else {
        filename.to_string()
    }
}

fn existing_video_extension(lower_name: &str) -> Option<&'static str> {
    if lower_name.ends_with(".mkv") { return Some("mkv"); }
    if lower_name.ends_with(".mp4") { return Some("mp4"); }
    if lower_name.ends_with(".webm") { return Some("webm"); }
    None
}

fn youtube_output_extension(
    url: &str,
    audio_url: Option<&str>,
    mime_type: Option<&str>,
) -> &'static str {
    let audio = audio_url.unwrap_or_default();
    if contains_webm(url) || contains_webm(audio) || mime_type.is_some_and(contains_webm) {
        "mkv"
    } else {
        "mp4"
    }
}

fn contains_webm(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    lower.contains("webm")
        || lower.contains("mime=video%2fwebm")
        || lower.contains("mime=audio%2fwebm")
}

fn infer_platform_from_url(url: &str) -> Option<String> {
    let lower = url.to_ascii_lowercase();
    if lower.contains("bilibili.com") || lower.contains("bilivideo.com") {
        Some("bilibili".to_string())
    } else if lower.contains("xiaohongshu.com")
        || lower.contains("xhscdn.com")
        || lower.contains("sns-video")
    {
        Some("xiaohongshu".to_string())
    } else if lower.contains("douyin.com") || lower.contains("douyinvod.com") {
        Some("douyin".to_string())
    } else if lower.contains("youtube.com") || lower.contains("googlevideo.com") {
        Some("youtube".to_string())
    } else {
        None
    }
}

fn force_extension(filename: &str, extension: &str) -> String {
    let stem = Path::new(filename)
        .file_stem()
        .and_then(|value| value.to_str())
        .filter(|value| !value.trim().is_empty())
        .unwrap_or("video");
    format!("{stem}.{extension}")
}

fn youtube_page_url_for_task(task: &TaskRow) -> Option<String> {
    [task.url.as_str(), task.referer.as_deref().unwrap_or_default()]
        .into_iter()
        .find(|value| is_youtube_page_url(value))
        .map(str::to_string)
}

pub(crate) fn is_youtube_page_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.contains("youtube.com/watch")
        || lower.contains("youtube.com/shorts/")
        || lower.contains("youtube.com/live/")
        || lower.contains("youtube.com/embed/")
        || lower.contains("youtu.be/")
}

fn find_yt_dlp_binary() -> Option<String> {
    let mut candidates = vec![
        PathBuf::from("yt-dlp"),
        PathBuf::from("yt-dlp.exe"),
        PathBuf::from("yt-dlp/yt-dlp.exe"),
        PathBuf::from("../yt-dlp/yt-dlp.exe"),
        PathBuf::from("ffmpeg/yt-dlp.exe"),
        PathBuf::from("../ffmpeg/yt-dlp.exe"),
        PathBuf::from("_up_/ffmpeg/yt-dlp.exe"),
    ];

    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        let local_app_data = PathBuf::from(local_app_data);
        let vt = local_app_data.join("VideoTool");
        candidates.push(vt.join("yt-dlp.exe"));
        candidates.push(vt.join("ffmpeg").join("yt-dlp.exe"));
        candidates.push(vt.join("_up_").join("ffmpeg").join("yt-dlp.exe"));
        candidates.push(
            local_app_data
                .join("Microsoft")
                .join("WinGet")
                .join("Links")
                .join("yt-dlp.exe"),
        );
    }

    if let Ok(current_exe) = std::env::current_exe() {
        for ancestor in current_exe.ancestors().take(8) {
            candidates.push(ancestor.join("yt-dlp.exe"));
            candidates.push(ancestor.join("ffmpeg").join("yt-dlp.exe"));
            candidates.push(ancestor.join("_up_").join("ffmpeg").join("yt-dlp.exe"));
        }
    }

    candidates
        .into_iter()
        .find(|name| yt_dlp_binary_is_usable(name))
        .map(|path| path.to_string_lossy().to_string())
}

fn yt_dlp_binary_is_usable(path: &Path) -> bool {
    let mut cmd = Command::new(path);
    cmd.arg("--version");
    #[cfg(target_os = "windows")]
    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    cmd.output()
        .is_ok_and(|output| output.status.success())
}

fn append_yt_dlp_std_headers_std(command: &mut std::process::Command, headers: Option<&str>) {
    let Some(headers) = headers.and_then(|value| serde_json::from_str::<HashMap<String, String>>(value).ok()) else {
        return;
    };

    for (name, value) in headers {
        let lower = name.to_ascii_lowercase();
        if !matches!(
            lower.as_str(),
            "accept-language"
                | "cookie"
                | "user-agent"
                | "x-goog-visitor-id"
                | "x-youtube-client-name"
                | "x-youtube-client-version"
        ) {
            continue;
        }
        let value = value.replace(['\r', '\n'], " ").trim().to_string();
        if value.is_empty() {
            continue;
        }
        command.arg("--add-header").arg(format!("{lower}: {value}"));
    }
}

async fn resolve_output_file_size(destination: &Path) -> Result<(u64, Option<PathBuf>), String> {
    // 先尝试目标路径
    if let Ok(meta) = tokio::fs::metadata(destination).await {
        return Ok((meta.len(), None));
    }

    // yt-dlp 可能改变了扩展名，在父目录找最新文件
    if let Some(parent) = destination.parent() {
        let mut dir = tokio::fs::read_dir(parent)
            .await
            .map_err(|e| format!("read output dir: {e}"))?;
        let mut latest: Option<(std::time::SystemTime, u64, std::path::PathBuf)> = None;
        while let Ok(Some(entry)) = dir.next_entry().await {
            if let Ok(meta) = entry.metadata().await {
                if meta.is_file() {
                    if let Ok(modified) = meta.modified() {
                        let elapsed = modified.elapsed().ok();
                        // 只考虑最近 60 秒内修改的文件
                        if elapsed.map(|d| d.as_secs() < 60).unwrap_or(false) {
                            let size = meta.len();
                            if size > 0 {
                                match &latest {
                                    None => latest = Some((modified, size, entry.path())),
                                    Some((prev_time, _, _)) if modified > *prev_time => {
                                        latest = Some((modified, size, entry.path()));
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                }
            }
        }
        if let Some((_, size, path)) = latest {
            // 如果实际文件路径与 destination 不同，返回实际路径以便更新数据库
            let actual = if path != destination { Some(path) } else { None };
            return Ok((size, actual));
        }
    }

    // 实在找不到就尝试重新读取目标路径，返回准确错误
    tokio::fs::metadata(destination)
        .await
        .map(|meta| (meta.len(), None))
        .map_err(|e| format!("找不到输出文件: {e}"))
}

fn is_bilibili_page_task(task: &TaskRow) -> bool {
    matches!(task.platform.as_deref(), Some("bilibili")) && is_bilibili_page_url(&task.url)
}

fn is_bilibili_stream_pair_task(task: &TaskRow) -> bool {
    matches!(task.platform.as_deref(), Some("bilibili"))
        && is_bilibili_media_url(&task.url)
        && task.audio_url.as_deref().is_some_and(is_bilibili_media_url)
}

fn is_youtube_stream_pair_task(task: &TaskRow) -> bool {
    matches!(task.platform.as_deref(), Some("youtube"))
        && is_youtube_media_url(&task.url)
        && task.audio_url.as_deref().is_some_and(is_youtube_media_url)
}

fn is_bilibili_page_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.contains("bilibili.com/video/") || lower.contains("bilibili.com/bangumi/play/")
}

fn is_bilibili_media_url(url: &str) -> bool {
    url.to_ascii_lowercase().contains("bilivideo.com")
}

pub(crate) fn is_youtube_media_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.contains("googlevideo.com") || lower.contains("youtube.com/videoplayback")
}

fn extract_bilibili_playinfo(html: &str) -> Option<String> {
    let re =
        regex::Regex::new(r#"(?s)window\.__playinfo__\s*=\s*(\{.*?\})\s*;?\s*</script>"#).ok()?;
    let captures = re.captures(html)?;
    Some(
        captures
            .get(1)?
            .as_str()
            .trim()
            .trim_end_matches(';')
            .to_string(),
    )
}

#[derive(Debug, Clone)]
struct DashStream {
    #[allow(dead_code)]
    id: u64,
    url: String,
    #[allow(dead_code)]
    width: u64,
    height: u64,
    codecid: u64,
    bandwidth: u64,
}

fn parse_bilibili_dash(api_response: &str) -> (Vec<DashStream>, Vec<DashStream>) {
    let json: serde_json::Value =
        serde_json::from_str(api_response).ok().unwrap_or(serde_json::Value::Null);
    let dash = &json["data"]["dash"];

    let videos: Vec<DashStream> = dash["video"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| {
                    Some(DashStream {
                        id: v["id"].as_u64()?,
                        url: v["baseUrl"].as_str()?.to_string(),
                        width: v["width"].as_u64().unwrap_or(0),
                        height: v["height"].as_u64().unwrap_or(0),
                        codecid: v["codecid"].as_u64().unwrap_or(0),
                        bandwidth: v["bandwidth"].as_u64().unwrap_or(0),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let audios: Vec<DashStream> = dash["audio"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| {
                    Some(DashStream {
                        id: v["id"].as_u64()?,
                        url: v["baseUrl"].as_str()?.to_string(),
                        width: 0,
                        height: 0,
                        codecid: v["codecid"].as_u64().unwrap_or(0),
                        bandwidth: v["bandwidth"].as_u64().unwrap_or(0),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    (videos, audios)
}

fn select_best_bilibili_video(videos: &[DashStream]) -> Option<&DashStream> {
    fn codec_priority(codecid: u64) -> u32 {
        match codecid {
            13 => 3,
            12 => 2,
            7 => 1,
            _ => 0,
        }
    }
    let mut sorted: Vec<&DashStream> = videos.iter().collect();
    sorted.sort_by(|a, b| {
        let a_priority = codec_priority(a.codecid);
        let b_priority = codec_priority(b.codecid);
        b_priority.cmp(&a_priority).then(b.height.cmp(&a.height))
    });
    sorted.first().copied()
}

fn select_best_bilibili_audio(audios: &[DashStream]) -> Option<&DashStream> {
    audios.iter().max_by_key(|a| a.bandwidth)
}

fn sidecar_path(path: &Path, suffix: &str) -> PathBuf {
    let mut value = path.as_os_str().to_os_string();
    value.push(".");
    value.push(suffix);
    PathBuf::from(value)
}

fn remove_download_artifacts(destination: &Path) {
    remove_single_download_artifact(destination);
    for suffix in ["video.m4s", "audio.m4s", "video.stream", "audio.stream", "audio.mp3"] {
        let sidecar = sidecar_path(destination, suffix);
        remove_single_download_artifact(&sidecar);
    }
}

fn remove_single_download_artifact(path: &Path) {
    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_file(part_file_path(path));
    let _ = std::fs::remove_dir_all(segment_dir_path(path));
}

fn build_browser_integration_info(_app: &tauri::AppHandle) -> BrowserIntegrationInfo {
    let extension_path = installed_extension_dir();
    let native_host_path = native_host_install_path();
    let native_manifest_path = native_manifest_path();

    BrowserIntegrationInfo {
        extension_id: BROWSER_EXTENSION_ID,
        extension_installed: extension_path.join("manifest.json").is_file()
            && extension_path.join("dist").is_dir(),
        extension_path: extension_path.to_string_lossy().to_string(),
        native_host_path: native_host_path.to_string_lossy().to_string(),
        native_manifest_path: native_manifest_path.to_string_lossy().to_string(),
        chrome_registered: native_host_registry_matches(
            r"Software\Google\Chrome\NativeMessagingHosts\com.videotool.native",
            &native_manifest_path,
        ),
        edge_registered: native_host_registry_matches(
            r"Software\Microsoft\Edge\NativeMessagingHosts\com.videotool.native",
            &native_manifest_path,
        ),
    }
}

/// Check if bundled extension version differs from installed version.
/// Returns true if an update notification is needed.
fn auto_update_extension(app: &tauri::AppHandle) -> bool {
    // Read bundled version from resources/extension/manifest.json
    let bundled_version = app
        .path()
        .resource_dir()
        .ok()
        .and_then(|r| std::fs::read_to_string(r.join("extension").join("manifest.json")).ok())
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v.get("version")?.as_str().map(String::from));

    // Read installed version from %LOCALAPPDATA%\VideoTool\Extension\version.txt
    let installed_version = installed_extension_dir()
        .join("version.txt")
        .exists()
        .then(|| {
            std::fs::read_to_string(installed_extension_dir().join("version.txt"))
                .ok()
                .map(|s| s.trim().to_string())
        })
        .flatten();

    !matches!(
            (bundled_version, installed_version),
            (Some(bundled), Some(installed)) if bundled == installed
        )
}

pub(crate) fn video_tool_data_dir() -> PathBuf {
    dirs_next::data_local_dir()
        .or_else(dirs_next::home_dir)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("VideoTool")
}

fn installed_extension_dir() -> PathBuf {
    video_tool_data_dir().join("Extension")
}

fn native_host_install_dir() -> PathBuf {
    video_tool_data_dir().join("NativeMessagingHosts")
}

fn native_host_install_path() -> PathBuf {
    native_host_install_dir().join(NATIVE_HOST_EXE)
}

fn native_manifest_path() -> PathBuf {
    native_host_install_dir().join(format!("{NATIVE_HOST_NAME}.json"))
}

fn native_host_registry_matches(key: &str, manifest_path: &Path) -> bool {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let Ok(reg_key) = hkcu.open_subkey(key) else {
        return false;
    };
    let Ok(value): Result<String, _> = reg_key.get_value("") else {
        return false;
    };
    value
        .to_lowercase()
        .contains(&manifest_path.to_string_lossy().to_lowercase())
}

#[cfg(not(target_os = "windows"))]
fn native_host_registry_matches(_key: &str, _manifest_path: &Path) -> bool {
    false
}

fn open_browser_extension_page(browser: &str) -> Result<(), String> {
    let normalized = browser.to_ascii_lowercase();
    let is_edge = normalized == "edge" || normalized == "msedge";
    let url = if is_edge {
        "edge://extensions/"
    } else {
        "chrome://extensions/"
    };

    #[cfg(target_os = "windows")]
    let launched = Command::new("cmd")
        .args([
            "/C",
            "start",
            "",
            if is_edge { "msedge" } else { "chrome" },
            url,
        ])
        .spawn();

    #[cfg(target_os = "macos")]
    let launched = Command::new("open")
        .args([
            "-a",
            if is_edge {
                "Microsoft Edge"
            } else {
                "Google Chrome"
            },
            url,
        ])
        .spawn();

    #[cfg(all(unix, not(target_os = "macos")))]
    let launched = Command::new(if is_edge {
        "microsoft-edge"
    } else {
        "google-chrome"
    })
    .arg(url)
    .spawn();

    launched
        .map(|_| ())
        .map_err(|e| format!("open browser extensions: {e}"))
}

pub(crate) fn queue_pending_download(state: &AppState, mut pending: PendingDownload) -> String {
    if pending.id.trim().is_empty() {
        pending.id = Uuid::new_v4().to_string();
    }
    let id = pending.id.clone();
    state
        .pending_downloads
        .lock()
        .unwrap()
        .insert(id.clone(), pending);
    id
}

pub(crate) fn remove_pending_download(state: &AppState, request_id: &str) {
    state.pending_downloads.lock().unwrap().remove(request_id);
}

pub(crate) fn open_download_request_window(
    app: &tauri::AppHandle,
    request_id: &str,
) -> Result<(), String> {
    open_download_window(
        app,
        &format!("download-request-{request_id}"),
        "下载文件信息",
        900.0,
        380.0,
        true,
    )
}

fn open_download_progress_window(app: &tauri::AppHandle, task_id: i64) -> Result<(), String> {
    open_download_window(
        app,
        &format!("download-progress-{task_id}"),
        "下载状态",
        900.0,
        400.0,
        true,
    )
}

fn open_download_completed_window(app: &tauri::AppHandle, task_id: i64) -> Result<(), String> {
    open_download_window(
        app,
        &format!("download-complete-{task_id}"),
        "下载完成",
        740.0,
        320.0,
        true,
    )
}

fn open_download_window(
    app: &tauri::AppHandle,
    label: &str,
    title: &str,
    width: f64,
    height: f64,
    temporarily_raise: bool,
) -> Result<(), String> {
    if let Some(window) = app.get_webview_window(label) {
        focus_download_window(window, temporarily_raise);
        return Ok(());
    }

    let window =
        tauri::WebviewWindowBuilder::new(app, label, tauri::WebviewUrl::App("index.html".into()))
            .title(title)
            .inner_size(width, height)
            .min_inner_size(width, 200.0)
            .resizable(true)
            .center()
            .focused(true)
            .always_on_top(temporarily_raise)
            .build()
            .map_err(|e| format!("open download window: {e}"))?;

    // Set popup window icon — use 64x64 tarui-desktop-64.png for sharp taskbar rendering
    if let Ok(resource_dir) = app.path().resource_dir() {
        let icon_path = resource_dir.join("icons/tarui-desktop-64.png");
        if let Ok(icon) = tauri::image::Image::from_path(&icon_path) {
            let _ = window.set_icon(icon);
        }
    }

    focus_download_window(window, temporarily_raise);
    Ok(())
}

fn focus_download_window(window: tauri::WebviewWindow, temporarily_raise: bool) {
    if temporarily_raise {
        let _ = window.set_always_on_top(true);
    }
    let _ = window.show();
    let _ = window.unminimize();
    let _ = window.set_focus();

    if temporarily_raise {
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_millis(650)).await;
            let _ = window.set_always_on_top(false);
        });
    }
}

fn task_file_path(task: &TaskRow) -> PathBuf {
    let save_path = PathBuf::from(&task.save_path);
    if path_looks_like_file(&save_path, &task.filename) {
        save_path
    } else {
        save_path.join(&task.filename)
    }
}

fn part_file_path(destination: &Path) -> PathBuf {
    let mut value = destination.as_os_str().to_os_string();
    value.push(".part");
    PathBuf::from(value)
}

fn segment_dir_path(destination: &Path) -> PathBuf {
    let mut value = destination.as_os_str().to_os_string();
    value.push(".parts");
    PathBuf::from(value)
}

fn segment_part_path(segment_dir: &Path, index: u32) -> PathBuf {
    segment_dir.join(format!("part_{index:04}"))
}

fn open_path(path: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    let launched = Command::new("rundll32.exe")
        .arg("url.dll,FileProtocolHandler")
        .arg(path)
        .spawn();

    #[cfg(target_os = "macos")]
    let launched = Command::new("open").arg(path).spawn();

    #[cfg(all(unix, not(target_os = "macos")))]
    let launched = Command::new("xdg-open").arg(path).spawn();

    launched.map(|_| ()).map_err(|e| format!("open path: {e}"))
}

fn reveal_path(path: &Path) -> Result<(), String> {
    let target = if path.exists() {
        path.to_path_buf()
    } else {
        path.parent()
            .map(Path::to_path_buf)
            .filter(|parent| parent.exists())
            .ok_or_else(|| format!("文件位置不存在：{}", path.to_string_lossy()))?
    };

    #[cfg(target_os = "windows")]
    let launched = if target.is_file() {
        Command::new("explorer")
            .arg("/select,")
            .arg(&target)
            .spawn()
    } else {
        Command::new("explorer").arg(&target).spawn()
    };

    #[cfg(target_os = "macos")]
    let launched = if target.is_file() {
        Command::new("open")
            .args(["-R", &target.to_string_lossy()])
            .spawn()
    } else {
        Command::new("open").arg(&target).spawn()
    };

    #[cfg(all(unix, not(target_os = "macos")))]
    let launched = Command::new("xdg-open")
        .arg(if target.is_file() {
            target.parent().unwrap_or_else(|| Path::new("."))
        } else {
            &target
        })
        .spawn();

    launched
        .map(|_| ())
        .map_err(|e| format!("reveal path: {e}"))
}

#[tauri::command]
fn get_file_types() -> crate::file_types::FileTypesConfig {
    crate::file_types::load_config()
}

#[tauri::command]
fn save_file_types(config: crate::file_types::FileTypesConfig, state: tauri::State<'_, AppState>) -> Result<(), String> {
    crate::file_types::save_config(&config);
    api::server::notify_file_types_changed(&state.file_types_tx);
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let db_path = dirs_next::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("VideoTool")
        .join("tasks.db");

    std::fs::create_dir_all(db_path.parent().unwrap()).ok();

    let store = TaskStore::open(&db_path).expect("failed to init store");
    let ffmpeg = Ffmpeg::new();
    let (file_types_tx, _) = tokio::sync::broadcast::channel::<()>(4);
    let app_state = AppState::new(store, ffmpeg, file_types_tx);
    let api_state = app_state.clone();
    let window_event_state = app_state.clone();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_shell::init())
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            fetch_file_info,
            default_download_dir,
            choose_download_dir,
            list_tasks,
            create_task,
            get_pending_download,
            fetch_pending_file_info,
            confirm_pending_download,
            cancel_pending_download,
            get_task,
            show_download_completed,
            delete_task,
            pause_task,
            pause_all,
            resume_task,
            restart_task,
            open_task_file,
            reveal_task_file,
            check_ffmpeg,
            browser_integration_info,
            prepare_browser_integration,
            reveal_browser_extension_dir,
            open_browser_extensions,
            check_extension_update,
            open_user_guide,
            get_file_types,
            save_file_types,
        ])
        .setup(move |app| {
            let port = 17320u16;
            let api_state = api_state.clone();
            let app_handle = app.handle().clone();

            // Set window icon
            if let Some(window) = app.get_webview_window("main") {
                if let Ok(resource_dir) = app.path().resource_dir() {
                    let icon_path = resource_dir.join("icons/icon.png");
                    if let Ok(icon) = tauri::image::Image::from_path(&icon_path) {
                        let _ = window.set_icon(icon);
                    }
                }
            }

            // Auto-update extension on startup
            if auto_update_extension(app.handle()) {
                app_handle
                    .state::<AppState>()
                    .extension_updated
                    .store(true, Ordering::Relaxed);
            }

            tauri::async_runtime::spawn(async move {
                api::server::start_server(port, api_state, app_handle).await;
            });
            #[cfg(desktop)]
            system::tray::setup_tray(app.handle())?;
            Ok(())
        })
        .on_window_event(move |window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let label = window.label();
                if label == "main" {
                    let _ = window.hide();
                    api.prevent_close();
                } else if let Some(request_id) = label.strip_prefix("download-request-") {
                    remove_pending_download(&window_event_state, request_id);
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

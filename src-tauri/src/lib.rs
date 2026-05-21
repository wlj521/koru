mod api;
mod download;
mod extractor;
mod media;
mod system;
mod task;

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use reqwest::header::RANGE;
use serde::Serialize;
use tauri::Manager;
use tokio::io::AsyncWriteExt;

use crate::download::engine::get_file_info;
use crate::download::types::{FileInfo, TaskStatus};
use crate::media::ffmpeg::Ffmpeg;
use crate::task::store::{TaskRow, TaskStore};

#[derive(Clone)]
pub(crate) struct AppState {
    store: Arc<Mutex<TaskStore>>,
    ffmpeg: Ffmpeg,
    running: Arc<Mutex<HashMap<i64, Arc<AtomicBool>>>>,
}

const BROWSER_EXTENSION_ID: &str = "neiphjlhlemoegdnabobibnbkghhdpnl";
const NATIVE_HOST_NAME: &str = "com.videotool.native";
const NATIVE_HOST_EXE: &str = "video-tool-nmh.exe";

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

#[derive(Serialize)]
struct NativeHostManifest {
    name: &'static str,
    description: &'static str,
    path: String,
    #[serde(rename = "type")]
    kind: &'static str,
    allowed_origins: Vec<String>,
}

impl AppState {
    fn new(store: TaskStore, ffmpeg: Ffmpeg) -> Self {
        Self {
            store: Arc::new(Mutex::new(store)),
            ffmpeg,
            running: Arc::new(Mutex::new(HashMap::new())),
        }
    }
}

enum DownloadResult {
    Completed(u64),
    Paused,
}

#[tauri::command]
async fn fetch_file_info(url: String) -> Result<FileInfo, String> {
    let client = reqwest::Client::new();
    get_file_info(&client, &url).await
}

#[tauri::command]
async fn default_download_dir() -> Result<String, String> {
    Ok(default_download_dir_path().to_string_lossy().to_string())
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
) -> Result<i64, String> {
    create_download_task(
        state.inner().clone(),
        url,
        Some(filename),
        Some(save_path),
        platform,
        start_immediately.unwrap_or(true),
    )
    .await
}

pub(crate) async fn create_download_task(
    state: AppState,
    url: String,
    filename: Option<String>,
    save_path: Option<String>,
    platform: Option<String>,
    start_immediately: bool,
) -> Result<i64, String> {
    let client = reqwest::Client::new();
    let info = get_file_info(&client, &url).await.unwrap_or(FileInfo {
        size: 0,
        accept_ranges: false,
        mime_type: None,
    });
    let filename = filename
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| infer_filename_from_url(&url));
    let filename = sanitize_filename(&filename);
    let destination = resolve_destination(&filename, save_path.as_deref());
    let destination_text = destination.to_string_lossy().to_string();

    let id = state.store.lock().unwrap().insert_task(
        &url,
        &filename,
        &destination_text,
        info.size,
        choose_segment_count(info.size),
        info.mime_type.as_deref(),
        platform.as_deref(),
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
async fn resume_task(task_id: i64, state: tauri::State<'_, AppState>) -> Result<(), String> {
    spawn_download(state.inner().clone(), task_id)
}

#[tauri::command]
async fn restart_task(task_id: i64, state: tauri::State<'_, AppState>) -> Result<(), String> {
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
    let part = part_file_path(&destination);
    let _ = std::fs::remove_file(&destination);
    let _ = std::fs::remove_file(&part);
    state.store.lock().unwrap().update_progress(task_id, 0)?;
    spawn_download(state.inner().clone(), task_id)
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
async fn browser_integration_info(
    app: tauri::AppHandle,
) -> Result<BrowserIntegrationInfo, String> {
    Ok(build_browser_integration_info(&app))
}

#[tauri::command]
async fn prepare_browser_integration(
    app: tauri::AppHandle,
) -> Result<BrowserIntegrationInfo, String> {
    prepare_browser_extension_files(&app)?;
    register_native_messaging_host(&app)?;
    Ok(build_browser_integration_info(&app))
}

#[tauri::command]
async fn reveal_browser_extension_dir(app: tauri::AppHandle) -> Result<(), String> {
    let path = if installed_extension_dir().join("manifest.json").is_file() {
        installed_extension_dir()
    } else {
        prepare_browser_extension_files(&app)?
    };
    reveal_path(&path)
}

#[tauri::command]
async fn open_browser_extensions(browser: String) -> Result<(), String> {
    open_browser_extension_page(&browser)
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
    let result = download_direct_file(&state, &task, &destination, cancel).await?;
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
    if let Some(parent) = destination.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("create download directory: {e}"))?;
    }

    let client = reqwest::Client::new();
    let info = get_file_info(&client, &task.url).await.unwrap_or(FileInfo {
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
    let existing_size = tokio::fs::metadata(&part_path)
        .await
        .map(|meta| meta.len())
        .unwrap_or(0);
    let mut resume_from = if info.accept_ranges && existing_size > 0 {
        existing_size
    } else {
        0
    };

    if known_total > 0 && resume_from >= known_total {
        finalize_part_file(&part_path, destination).await?;
        return Ok(DownloadResult::Completed(known_total));
    }

    let mut request = client.get(&task.url);
    if resume_from > 0 {
        request = request.header(RANGE, format!("bytes={resume_from}-"));
    }

    let response = request
        .send()
        .await
        .map_err(|e| format!("download request failed: {e}"))?;
    let status = response.status();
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
            chrome_native_host_registry_key(),
            &native_manifest_path,
        ),
        edge_registered: native_host_registry_matches(
            edge_native_host_registry_key(),
            &native_manifest_path,
        ),
    }
}

fn prepare_browser_extension_files(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let source = find_extension_source_dir(app)?;
    let destination = installed_extension_dir();
    std::fs::create_dir_all(&destination).map_err(|e| format!("create extension dir: {e}"))?;

    copy_required_file(
        &source.join("manifest.json"),
        &destination.join("manifest.json"),
    )?;
    for icon in ["icon16.png", "icon48.png", "icon128.png"] {
        copy_optional_file(&source.join(icon), &destination.join(icon))?;
    }
    let dist_destination = destination.join("dist");
    if dist_destination.is_dir() {
        std::fs::remove_dir_all(&dist_destination)
            .map_err(|e| format!("clear extension dist: {e}"))?;
    }
    copy_dir_contents(&source.join("dist"), &dist_destination)?;

    Ok(destination)
}

fn register_native_messaging_host(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let source = find_native_host_source(app)?;
    let install_dir = native_host_install_dir();
    let host_path = native_host_install_path();
    std::fs::create_dir_all(&install_dir).map_err(|e| format!("create native host dir: {e}"))?;

    let same_file = std::fs::canonicalize(&source).ok() == std::fs::canonicalize(&host_path).ok();
    if !same_file {
        std::fs::copy(&source, &host_path).map_err(|e| format!("copy native host: {e}"))?;
    }

    let manifest_path = native_manifest_path();
    let manifest = NativeHostManifest {
        name: NATIVE_HOST_NAME,
        description: "Video Tool Native Messaging Host",
        path: host_path.to_string_lossy().to_string(),
        kind: "stdio",
        allowed_origins: vec![format!("chrome-extension://{BROWSER_EXTENSION_ID}/")],
    };
    let manifest_json =
        serde_json::to_string_pretty(&manifest).map_err(|e| format!("serialize manifest: {e}"))?;
    std::fs::write(&manifest_path, manifest_json).map_err(|e| format!("write manifest: {e}"))?;

    register_native_host_registry(&manifest_path)?;
    Ok(manifest_path)
}

fn find_extension_source_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    for root in browser_integration_candidate_roots(app) {
        let candidate = root.join("extension");
        if candidate.join("manifest.json").is_file() && candidate.join("dist").is_dir() {
            return Ok(candidate);
        }
    }
    Err("extension source not found; run `cd extension && pnpm build` first".to_string())
}

fn find_native_host_source(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let mut candidates = Vec::new();
    for root in browser_integration_candidate_roots(app) {
        candidates.push(root.join("nmh").join(NATIVE_HOST_EXE));
        candidates.push(
            root.join("nmh")
                .join("target")
                .join("release")
                .join(NATIVE_HOST_EXE),
        );
    }
    candidates.push(native_host_install_path());

    candidates
        .into_iter()
        .find(|candidate| candidate.is_file())
        .ok_or_else(|| {
            "native host executable not found; run `cd nmh && cargo build --release` first"
                .to_string()
        })
}

fn browser_integration_candidate_roots(app: &tauri::AppHandle) -> Vec<PathBuf> {
    let mut roots = Vec::new();

    if let Ok(resource_dir) = app.path().resource_dir() {
        roots.push(resource_dir.clone());
        roots.push(resource_dir.join("resources"));
    }

    if let Ok(current_dir) = std::env::current_dir() {
        roots.push(current_dir);
    }

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    roots.push(manifest_dir.clone());
    if let Some(parent) = manifest_dir.parent() {
        roots.push(parent.to_path_buf());
    }

    if let Ok(current_exe) = std::env::current_exe() {
        for ancestor in current_exe.ancestors().take(8) {
            roots.push(ancestor.to_path_buf());
            roots.push(ancestor.join("resources"));
        }
    }

    roots
}

fn copy_required_file(source: &Path, destination: &Path) -> Result<(), String> {
    if !source.is_file() {
        return Err(format!("source file not found: {}", source.to_string_lossy()));
    }
    if let Some(parent) = destination.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("create file parent: {e}"))?;
    }
    std::fs::copy(source, destination).map_err(|e| format!("copy file: {e}"))?;
    Ok(())
}

fn copy_optional_file(source: &Path, destination: &Path) -> Result<(), String> {
    if source.is_file() {
        copy_required_file(source, destination)?;
    }
    Ok(())
}

fn copy_dir_contents(source: &Path, destination: &Path) -> Result<(), String> {
    if !source.is_dir() {
        return Err(format!("source directory not found: {}", source.to_string_lossy()));
    }
    std::fs::create_dir_all(destination).map_err(|e| format!("create directory: {e}"))?;
    for entry in std::fs::read_dir(source).map_err(|e| format!("read directory: {e}"))? {
        let entry = entry.map_err(|e| format!("read directory entry: {e}"))?;
        let source_path = entry.path();
        let destination_path = destination.join(entry.file_name());
        if source_path.is_dir() {
            copy_dir_contents(&source_path, &destination_path)?;
        } else {
            copy_required_file(&source_path, &destination_path)?;
        }
    }
    Ok(())
}

fn video_tool_data_dir() -> PathBuf {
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

fn chrome_native_host_registry_key() -> &'static str {
    r"HKCU\Software\Google\Chrome\NativeMessagingHosts\com.videotool.native"
}

fn edge_native_host_registry_key() -> &'static str {
    r"HKCU\Software\Microsoft\Edge\NativeMessagingHosts\com.videotool.native"
}

#[cfg(target_os = "windows")]
fn register_native_host_registry(manifest_path: &Path) -> Result<(), String> {
    let manifest_path = manifest_path.to_string_lossy().to_string();
    for key in [
        chrome_native_host_registry_key(),
        edge_native_host_registry_key(),
    ] {
        let status = Command::new("reg.exe")
            .args(["add", key, "/ve", "/t", "REG_SZ", "/d", &manifest_path, "/f"])
            .status()
            .map_err(|e| format!("run reg.exe: {e}"))?;
        if !status.success() {
            return Err(format!("register native host failed: {key}"));
        }
    }
    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn register_native_host_registry(_manifest_path: &Path) -> Result<(), String> {
    Err("native messaging registration is only implemented for Windows".to_string())
}

#[cfg(target_os = "windows")]
fn native_host_registry_matches(key: &str, manifest_path: &Path) -> bool {
    let Ok(output) = Command::new("reg.exe").args(["query", key, "/ve"]).output() else {
        return false;
    };
    if !output.status.success() {
        return false;
    }
    let stdout = String::from_utf8_lossy(&output.stdout).to_lowercase();
    stdout.contains(&manifest_path.to_string_lossy().to_lowercase())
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

fn open_path(path: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    let launched = Command::new("cmd")
        .args(["/C", "start", "", &path.to_string_lossy()])
        .spawn();

    #[cfg(target_os = "macos")]
    let launched = Command::new("open").arg(path).spawn();

    #[cfg(all(unix, not(target_os = "macos")))]
    let launched = Command::new("xdg-open").arg(path).spawn();

    launched
        .map(|_| ())
        .map_err(|e| format!("open path: {e}"))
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
            .arg(format!("/select,\"{}\"", target.to_string_lossy()))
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let db_path = dirs_next::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("video-tool")
        .join("tasks.db");

    std::fs::create_dir_all(db_path.parent().unwrap()).ok();

    let store = TaskStore::open(&db_path).expect("failed to init store");
    let ffmpeg = Ffmpeg::new();
    let app_state = AppState::new(store, ffmpeg);
    let api_state = app_state.clone();

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            fetch_file_info,
            default_download_dir,
            list_tasks,
            create_task,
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
        ])
        .setup(move |app| {
            let port = 17320u16;
            let api_state = api_state.clone();
            tauri::async_runtime::spawn(async move {
                api::server::start_server(port, api_state).await;
            });
            #[cfg(desktop)]
            system::tray::setup_tray(app.handle())?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let _ = window.hide();
                api.prevent_close();
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

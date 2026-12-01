mod api;
mod download;
mod editor;
mod file_types;
mod media;
mod native_titlebar;
mod player;
mod system;
mod task;
mod utils;
mod window;

// Re-exports for modules that previously accessed these via crate root
pub(crate) use utils::url::{is_youtube_media_url, is_youtube_page_url};
pub(crate) use window::{
    open_download_request_window, queue_pending_download, remove_pending_download,
};

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use serde::Serialize;
use tauri::{Emitter, Manager};
use tauri_plugin_dialog::DialogExt;

use crate::download::engine::{choose_segment_count, spawn_download};
use crate::download::http::{
    get_file_info_with_headers, media_http_client, serialize_request_headers,
};
use crate::download::types::{DownloadProgress, FileInfo, TaskStatus};
use crate::editor::{cancel_editor_export, export_edit, open_editor};
use crate::media::ffmpeg::Ffmpeg;
use crate::media::transcode::{cancel_task_transcode, run_task_transcode, MediaJobs};
use crate::player::commands::{
    collect_video_files, list_audio_tasks, list_video_tasks, open_player_window, open_video_player,
    probe_video_info,
};
use crate::task::import::import_local_videos;
use crate::task::store::{TaskRow, TaskStore};
use crate::utils::browser::{
    auto_update_extension, build_browser_integration_info, open_browser_extension_page, open_path,
    reveal_path, BrowserIntegrationInfo,
};
use crate::utils::filename::{
    infer_filename_from_url, normalize_download_filename, sanitize_filename,
};
use crate::utils::mutex::SafeLock;
use crate::utils::path::{
    default_download_dir_path, installed_extension_dir, normalize_manifest_destination,
    remove_download_artifacts, resolve_destination, task_file_path,
};
use crate::utils::url::{infer_platform_from_url, normalize_media_url};
use crate::window::{open_download_completed_window, open_download_progress_window};

/// 一个正在运行的任务。
///
/// `cancel` 由外部置位；`handle` 只在任务真正 spawn 之后才有值——占位插入发生在
/// spawn 之前（为了在同一把锁内完成"判重 + 占位"），所以这里必须是 Option。
pub(crate) struct RunningDownload {
    pub(crate) cancel: Arc<AtomicBool>,
    pub(crate) handle: Option<tauri::async_runtime::JoinHandle<()>>,
}

#[derive(Clone)]
pub(crate) struct AppState {
    store: Arc<Mutex<TaskStore>>,
    ffmpeg: Ffmpeg,
    running: Arc<Mutex<HashMap<i64, RunningDownload>>>,
    /// 右键菜单转码任务的取消标志表：job_id -> cancel flag
    media_jobs: MediaJobs,
    pending_downloads: Arc<Mutex<HashMap<String, PendingDownload>>>,
    extension_updated: Arc<AtomicBool>,
    pub(crate) task_progress: Arc<Mutex<HashMap<i64, DownloadProgress>>>,
    pub(crate) file_types_tx: tokio::sync::broadcast::Sender<()>,
    app_handle: Arc<Mutex<Option<tauri::AppHandle>>>,
    theme_colors: Arc<RwLock<native_titlebar::ThemeColors>>,
    /// `/serve` 允许读取的绝对路径（小写）。
    ///
    /// 只收录两类来源：下载完成任务的落盘路径，以及用户在原生文件对话框里
    /// 主动选中的本地视频。这样 loopback 端口不再是一个"任意文件读取"原语。
    pub(crate) servable_paths: Arc<Mutex<ServableSet>>,
}

impl AppState {
    fn new(
        store: TaskStore,
        ffmpeg: Ffmpeg,
        file_types_tx: tokio::sync::broadcast::Sender<()>,
    ) -> Self {
        Self {
            store: Arc::new(Mutex::new(store)),
            ffmpeg,
            running: Arc::new(Mutex::new(HashMap::new())),
            media_jobs: Arc::new(Mutex::new(HashMap::new())),
            pending_downloads: Arc::new(Mutex::new(HashMap::new())),
            extension_updated: Arc::new(AtomicBool::new(false)),
            task_progress: Arc::new(Mutex::new(HashMap::new())),
            file_types_tx,
            app_handle: Arc::new(Mutex::new(None)),
            servable_paths: Arc::new(Mutex::new(ServableSet::default())),
            // Default wubai light theme colors
            theme_colors: Arc::new(RwLock::new(native_titlebar::ThemeColors {
                background: [255, 255, 255],
                text: [26, 29, 33],
                primary: [37, 99, 235],
            })),
        }
    }

    fn set_app_handle(&self, handle: tauri::AppHandle) {
        *self.app_handle.safe_lock() = Some(handle);
    }

    pub(crate) fn emit_tasks_changed(&self) {
        if let Some(handle) = self.app_handle.safe_lock().as_ref() {
            let _ = handle.emit("tasks-changed", ());
        }
    }

    /// 永久登记一个允许由 `/serve` 读取的文件（下载完成、转码输出）。
    pub(crate) fn allow_servable(&self, path: &std::path::Path) {
        self.servable_paths.safe_lock().allow(path);
    }

    /// 批量永久登记。
    pub(crate) fn allow_servable_many<'a>(
        &self,
        paths: impl IntoIterator<Item = &'a std::path::Path>,
    ) {
        let mut servable = self.servable_paths.safe_lock();
        for path in paths {
            servable.allow(path);
        }
    }

    /// 会话级批量登记（播放器选中的文件夹）。播放器关闭时用 [`revoke_servable_session`] 撤销。
    pub(crate) fn allow_servable_session<'a>(
        &self,
        session: &str,
        paths: impl IntoIterator<Item = &'a std::path::Path>,
    ) {
        let mut servable = self.servable_paths.safe_lock();
        for path in paths {
            servable.allow_for_session(session, path);
        }
    }

    pub(crate) fn revoke_servable_session(&self, session: &str) {
        self.servable_paths.safe_lock().revoke_session(session);
    }

    /// 该路径是否已被授权。Windows 路径大小写不敏感，统一小写比较。
    pub(crate) fn is_servable(&self, path: &std::path::Path) -> bool {
        self.servable_paths.safe_lock().is_servable(path)
    }

    /// 占位：同一任务已在运行时返回 false。
    ///
    /// 判重与插入必须在同一把锁内完成，否则两个并发的 resume 都能通过检查，
    /// 于是同一任务跑两份、同时写同一个 `.part`（历史缺陷）。
    pub(crate) fn try_reserve_download(&self, task_id: i64, cancel: Arc<AtomicBool>) -> bool {
        let mut running = self.running.safe_lock();
        if running.contains_key(&task_id) {
            return false;
        }
        running.insert(
            task_id,
            RunningDownload {
                cancel,
                handle: None,
            },
        );
        true
    }

    /// 下载任务真正 spawn 之后登记 JoinHandle，供删除/退出时等待它退出。
    pub(crate) fn attach_download_handle(
        &self,
        task_id: i64,
        handle: tauri::async_runtime::JoinHandle<()>,
    ) {
        // entry 不存在说明任务已在 attach 之前结束并清理，handle 直接丢弃即可。
        if let Some(entry) = self.running.safe_lock().get_mut(&task_id) {
            entry.handle = Some(handle);
        }
    }

    /// 任务收尾：移除运行标记并清掉内存进度快照。
    ///
    /// 进度快照原先只插不删，进程活得越久 map 越大；任务结束后它的进度没有消费者，
    /// 留着只是内存泄漏。
    pub(crate) fn finish_download(&self, task_id: i64) {
        self.running.safe_lock().remove(&task_id);
        self.task_progress.safe_lock().remove(&task_id);
    }

    pub(crate) fn download_cancel_flag(&self, task_id: i64) -> Option<Arc<AtomicBool>> {
        self.running
            .safe_lock()
            .get(&task_id)
            .map(|entry| Arc::clone(&entry.cancel))
    }

    /// 更新内存进度并推给前端。
    ///
    /// 所有下载路径都走这里：前端不必再靠 `get_task` 轮询拿进度，
    /// 也避免"写了内存但忘了发事件"的分叉。
    pub(crate) fn publish_task_progress(&self, task_id: i64, progress: DownloadProgress) {
        let mut map = self.task_progress.safe_lock();
        map.insert(task_id, progress.clone());
        drop(map);
        if let Some(handle) = self.app_handle.safe_lock().as_ref() {
            let _ = handle.emit(
                "task-progress",
                TaskProgressEvent {
                    id: task_id,
                    progress,
                },
            );
        }
    }

    /// 置取消并等待下载任务退出（最多 `timeout`），返回是否在超时前退出。
    ///
    /// 不删除 entry：由任务自己的 `finish_download` 清理。否则等待期间新一次
    /// resume 会立刻通过判重，和还没退出的旧任务同时写文件。
    pub(crate) async fn cancel_download_and_wait(
        &self,
        task_id: i64,
        timeout: std::time::Duration,
    ) -> bool {
        let handle = {
            let mut running = self.running.safe_lock();
            match running.get_mut(&task_id) {
                Some(entry) => {
                    entry.cancel.store(true, Ordering::SeqCst);
                    entry.handle.take()
                }
                // 没有运行中的任务，直接可删。
                None => return true,
            }
        };
        let Some(handle) = handle else {
            // 任务还没 spawn 完（占位阶段），它启动后会立刻看到 cancel。
            return true;
        };
        let mut handle = handle;
        match tokio::time::timeout(timeout, &mut handle).await {
            Ok(_) => true,
            Err(_) => {
                // 5 秒还没退出（ffmpeg/磁盘 IO 卡住）：强制 abort 并把运行标记清掉，
                // 否则这个任务会永久占着 running 表，后续 resume/restart 全部被挡住。
                handle.abort();
                self.finish_download(task_id);
                log::warn!("[koru] task {task_id} aborted after {timeout:?}");
                false
            }
        }
    }

    /// 所有运行中任务置取消并标 paused（暂停全部 / 托盘退出用）。
    pub(crate) fn pause_all_running(&self) -> Result<(), String> {
        let ids: Vec<i64> = {
            let mut running = self.running.safe_lock();
            for entry in running.values_mut() {
                entry.cancel.store(true, Ordering::SeqCst);
            }
            running.keys().copied().collect()
        };
        let store = self.store.safe_lock();
        for id in ids {
            store.mark_paused(id)?;
        }
        Ok(())
    }
}

fn normalize_servable_key(path: &std::path::Path) -> String {
    path.to_string_lossy().to_lowercase()
}

/// `/serve` 的可读路径集合。
///
/// 分两种来源：
/// - **永久**：下载完成的文件、转码输出。它们本来就是任务产物，随任务生命周期存在。
/// - **会话级**：播放器让用户选的文件夹（会递归展开其中所有视频）。播放器关掉就撤销，
///   否则「选过一次文件夹」等于把整个目录永久暴露给 loopback 端口。
///
/// 同一路径可能同时被两者授权：撤销会话时必须检查是否还有永久授权，不能直接删。
#[derive(Default)]
pub(crate) struct ServableSet {
    permanent: HashSet<String>,
    sessions: HashMap<String, HashSet<String>>,
}

impl ServableSet {
    /// 永久授权。
    pub(crate) fn allow(&mut self, path: &std::path::Path) {
        self.permanent.insert(normalize_servable_key(path));
    }

    /// 会话级授权。`session` 标识一次播放会话。
    pub(crate) fn allow_for_session(&mut self, session: &str, path: &std::path::Path) {
        self.sessions
            .entry(session.to_string())
            .or_default()
            .insert(normalize_servable_key(path));
    }

    /// 结束一个会话，撤销它授予的全部路径。
    pub(crate) fn revoke_session(&mut self, session: &str) {
        self.sessions.remove(session);
    }

    pub(crate) fn is_servable(&self, path: &std::path::Path) -> bool {
        let key = normalize_servable_key(path);
        self.permanent.contains(&key) || self.sessions.values().any(|set| set.contains(&key))
    }
}

/// 删除任务前是否必须拒绝。
///
/// `cancel_download_and_wait` 超时后会 abort 任务并返回 false，但 ffmpeg 子进程
/// 可能仍在写文件（tokio 的 `Child` drop 不杀进程）。此时若继续删文件，Windows
/// 上大概率失败，而 `remove_download_artifacts` 内部全是 `let _ =` 静默吞错——
/// 结果正是注释想避免的「DB 行已删、GB 级孤儿文件留在盘上」。
///
/// 不删文件时任务没停也无所谓：清 DB 行和进度与文件句柄无关。
fn should_refuse_delete(delete_files: bool, stopped: bool) -> bool {
    delete_files && !stopped
}

#[cfg(test)]
mod delete_task_tests {
    use super::should_refuse_delete;

    #[test]
    fn refuses_file_deletion_when_download_did_not_stop() {
        assert!(should_refuse_delete(true, false));
    }

    #[test]
    fn allows_file_deletion_when_download_stopped() {
        assert!(!should_refuse_delete(true, true));
    }

    #[test]
    fn allows_db_only_deletion_even_if_download_did_not_stop() {
        assert!(!should_refuse_delete(false, false));
    }
}

#[cfg(test)]
mod servable_tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn windows_paths_compare_case_insensitively() {
        let mut set = ServableSet::default();
        set.allow(Path::new("D:\\Downloads\\Clip.MP4"));

        assert!(set.is_servable(Path::new("D:\\Downloads\\Clip.MP4")));
        assert!(set.is_servable(Path::new("d:\\downloads\\clip.mp4")));
    }

    #[test]
    fn unregistered_paths_are_rejected() {
        let mut set = ServableSet::default();
        set.allow(Path::new("D:\\Downloads\\Clip.mp4"));

        // 同目录的其它文件不应被放行
        assert!(!set.is_servable(Path::new("D:\\Downloads\\Other.mp4")));
        // 典型的越权尝试：系统文件
        assert!(!set.is_servable(Path::new("C:\\Windows\\win.ini")));
        // 相似前缀不能误命中
        assert!(!set.is_servable(Path::new("D:\\Downloads\\Clip.mp4.bak")));
    }

    /// 播放器选中的文件夹会递归登记其中所有视频。播放会话结束时必须撤销，
    /// 否则「选过一次文件夹」= 「该文件夹永久可被 loopback 端口读取」。
    #[test]
    fn session_grants_are_revoked_when_the_playback_session_ends() {
        let mut set = ServableSet::default();
        // 下载完成的文件是永久的
        set.allow(Path::new("D:\\Downloads\\done.mp4"));
        // 播放器选中的是会话级
        set.allow_for_session("player", Path::new("D:\\Movies\\a.mp4"));
        set.allow_for_session("player", Path::new("D:\\Movies\\b.mp4"));

        assert!(set.is_servable(Path::new("D:\\Movies\\a.mp4")));

        set.revoke_session("player");

        assert!(!set.is_servable(Path::new("D:\\Movies\\a.mp4")));
        assert!(!set.is_servable(Path::new("D:\\Movies\\b.mp4")));
        // 永久授权不受影响
        assert!(set.is_servable(Path::new("D:\\Downloads\\done.mp4")));
    }

    /// 同一文件既被永久授权又被会话授权时，撤销会话不能把永久授权一起删掉。
    #[test]
    fn revoking_a_session_keeps_grants_from_other_sources() {
        let mut set = ServableSet::default();
        set.allow(Path::new("D:\\Downloads\\clip.mp4"));
        set.allow_for_session("player", Path::new("D:\\Downloads\\clip.mp4"));

        set.revoke_session("player");

        assert!(
            set.is_servable(Path::new("D:\\Downloads\\clip.mp4")),
            "下载完成的文件必须仍然可播放"
        );
    }

    /// 撤销一个会话不能影响另一个会话（例如视频播放器与转码任务同时开着）。
    #[test]
    fn revoking_one_session_leaves_others_intact() {
        let mut set = ServableSet::default();
        set.allow_for_session("player", Path::new("D:\\Movies\\a.mp4"));
        set.allow_for_session("transcode", Path::new("D:\\Out\\b.mp4"));

        set.revoke_session("player");

        assert!(!set.is_servable(Path::new("D:\\Movies\\a.mp4")));
        assert!(set.is_servable(Path::new("D:\\Out\\b.mp4")));
    }
}

/// 进度事件载荷：`id` 指明任务，其余字段与 `DownloadProgress` 平铺，
/// 前端可以直接按字段合并到列表行/进度窗，无需再发一次 IPC。
#[derive(Clone, Serialize)]
pub(crate) struct TaskProgressEvent {
    pub(crate) id: i64,
    #[serde(flatten)]
    pub(crate) progress: DownloadProgress,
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
    pub(crate) subtitle_urls: Option<String>,
    pub(crate) subtitle_langs: Option<String>,
    /// 创建下载时解析到的内网目标提示。产品决策是"只提示不拦截"，
    /// 因此这里只给确认窗口展示，不参与任何校验。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) target_warning: Option<String>,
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
    subtitle_urls: Option<String>,
    subtitle_langs: Option<String>,
}

// ---------------------------------------------------------------------------
// IPC Commands
// ---------------------------------------------------------------------------

#[tauri::command]
async fn fetch_file_info(url: String) -> Result<FileInfo, String> {
    if url.starts_with("blob:") {
        return Err("blob: URL cannot be downloaded".to_string());
    }
    let client = media_http_client()?;
    get_file_info_with_headers(&client, &url, None, None, None).await
}

#[tauri::command]
async fn default_download_dir() -> Result<String, String> {
    Ok(default_download_dir_path().to_string_lossy().to_string())
}

#[tauri::command]
async fn choose_download_dir(
    app_handle: tauri::AppHandle,
    initial_dir: Option<String>,
) -> Result<Option<String>, String> {
    let mut builder = app_handle.dialog().file().set_title("选择保存文件夹");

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
    // rusqlite 是同步 API。直接在当前 async 上下文里跑，会把 tokio worker
    // 连同正在进行的下载任务一起卡住（前端每 5 秒就拉一次这个接口）。
    // 与 api/server.rs 的 /tasks 保持一致，走 spawn_blocking。
    let store = state.store.clone();
    tokio::task::spawn_blocking(move || store.safe_lock().list_tasks())
        .await
        .map_err(|error| format!("list tasks: {error}"))?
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
        .safe_lock()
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
    subtitle_langs: Option<String>,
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
            subtitle_urls: pending.subtitle_urls,
            subtitle_langs,
        },
        start_immediately,
    )
    .await?;
    state.pending_downloads.safe_lock().remove(&request_id);
    state.emit_tasks_changed();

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
    state.pending_downloads.safe_lock().remove(&request_id);
    Ok(())
}

#[tauri::command]
async fn get_task(
    task_id: i64,
    state: tauri::State<'_, AppState>,
) -> Result<Option<TaskRow>, String> {
    // 进度窗口每 600ms 调一次；同步查库会把 tokio worker 卡住。
    let store = state.store.clone();
    let mut task = tokio::task::spawn_blocking(move || store.safe_lock().get_task(task_id))
        .await
        .map_err(|error| format!("get task: {error}"))??;
    // Overlay in-memory yt-dlp progress (more accurate than SQLite for yt-dlp downloads)
    if let Some(ref mut task_data) = task {
        let progress = state.task_progress.safe_lock();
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
            // HLS VOD 进度 overlay
            if live.total_segments > 0 {
                task_data.hls_total_segments = Some(live.total_segments);
                task_data.hls_completed_segments = Some(live.completed_segments);
                task_data.hls_total_duration = Some(live.total_duration);
                task_data.hls_finished_duration = Some(live.finished_duration);
            }
        }
    }
    Ok(task)
}

#[tauri::command]
async fn show_download_completed(task_id: i64, app: tauri::AppHandle) -> Result<(), String> {
    open_download_completed_window(&app, task_id)
}

/// 删除单个任务。单个与批量删除共用，保证两条路径的等待/拒绝语义一致。
async fn delete_one(state: &AppState, task_id: i64, delete_files: bool) -> Result<(), String> {
    // 先让下载任务停下并等它真正退出，再动文件：ffmpeg/分片写入还持有目标文件时，
    // Windows 上删除会失败，而 remove_download_artifacts 会静默吞掉错误，
    // 结果是 DB 行已删、GB 级孤儿文件留在盘上。
    let stopped = state
        .cancel_download_and_wait(task_id, std::time::Duration::from_secs(5))
        .await;
    if should_refuse_delete(delete_files, stopped) {
        return Err("任务仍在停止中，请稍后重试（未删除任何文件）".to_string());
    }
    // 需要先取出任务行才能算出磁盘文件路径,删 DB 后就取不到了
    if delete_files {
        let destination = {
            let store = state.store.safe_lock();
            store.get_task(task_id)?.map(|task| task_file_path(&task))
        };
        // 分片目录可能有上千个文件。在 tokio worker 上同步递归删除会卡住整个下载
        // 运行时（连带正在跑的分片任务），所以丢给阻塞线程池，并且不持有 DB 锁。
        if let Some(destination) = destination {
            tokio::task::spawn_blocking(move || remove_download_artifacts(&destination))
                .await
                .map_err(|error| format!("remove download artifacts: {error}"))?;
        }
    }
    state.store.safe_lock().delete_task(task_id)?;
    state.task_progress.safe_lock().remove(&task_id);
    Ok(())
}

#[tauri::command]
async fn delete_task(
    task_id: i64,
    delete_files: bool,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    delete_one(state.inner(), task_id, delete_files).await?;
    state.emit_tasks_changed();
    Ok(())
}

/// 批量删除。逐条串行 IPC 会让前端每删一条就重算一次全表，几百个任务时
/// 界面会卡住几分钟；这里一次调用完成，前端只需刷新一次。
#[tauri::command]
async fn delete_tasks(
    task_ids: Vec<i64>,
    delete_files: bool,
    state: tauri::State<'_, AppState>,
) -> Result<Vec<i64>, String> {
    let mut failed = Vec::new();
    for task_id in task_ids {
        // 单条失败不中断整批：某个任务的文件仍被占用时，其余任务照常删。
        if delete_one(state.inner(), task_id, delete_files)
            .await
            .is_err()
        {
            failed.push(task_id);
        }
    }
    state.emit_tasks_changed();
    Ok(failed)
}

#[tauri::command]
async fn pause_task(task_id: i64, state: tauri::State<'_, AppState>) -> Result<(), String> {
    if let Some(cancel) = state.download_cancel_flag(task_id) {
        cancel.store(true, Ordering::SeqCst);
    }
    state.store.safe_lock().mark_paused(task_id)?;
    state.emit_tasks_changed();
    Ok(())
}

#[tauri::command]
async fn pause_all(state: tauri::State<'_, AppState>) -> Result<(), String> {
    pause_all_downloads(state.inner())?;
    state.emit_tasks_changed();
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
        .safe_lock()
        .get_task(task_id)?
        .ok_or_else(|| format!("task {task_id} not found"))?;
    if task.status == TaskStatus::Completed {
        return Err("任务已完成，如需重新下载请使用'重新下载'".to_string());
    }

    spawn_download(state.inner().clone(), task_id)?;
    state.emit_tasks_changed();
    open_download_progress_window(&app, task_id)
}

#[tauri::command]
async fn restart_task(
    task_id: i64,
    state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    if state.download_cancel_flag(task_id).is_some() {
        // 旧任务是"正在暂停"而不是"已停止"：等它真正退出再重开，
        // 省掉用户"等几秒再点一次"的来回（超时仍按原样拒绝）。
        state
            .cancel_download_and_wait(task_id, std::time::Duration::from_secs(5))
            .await;
        if state.download_cancel_flag(task_id).is_some() {
            return Err("任务正在停止，请稍后再重新下载".to_string());
        }
    }

    let task = state
        .store
        .safe_lock()
        .get_task(task_id)?
        .ok_or_else(|| format!("task {task_id} not found"))?;
    if task.source == "local" || task.source == "generated" {
        return Err("本地文件不能重新下载，请重新导入或重新导出".to_string());
    }
    let destination = task_file_path(&task);
    // 同 delete_task：递归删分片目录不能占用 tokio worker
    tokio::task::spawn_blocking(move || remove_download_artifacts(&destination))
        .await
        .map_err(|error| format!("remove download artifacts: {error}"))?;
    {
        let store = state.store.safe_lock();
        store.reset_for_restart(task_id)?;
    }
    spawn_download(state.inner().clone(), task_id)?;
    state.emit_tasks_changed();
    open_download_progress_window(&app, task_id)
}

#[tauri::command]
async fn open_task_file(task_id: i64, state: tauri::State<'_, AppState>) -> Result<(), String> {
    let task = state
        .store
        .safe_lock()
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
        let resource_dir = app
            .path()
            .resource_dir()
            .map_err(|e| format!("resource dir: {e}"))?;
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
        .safe_lock()
        .get_task(task_id)?
        .ok_or_else(|| format!("task {task_id} not found"))?;
    reveal_path(&task_file_path(&task))
}

#[tauri::command]
async fn check_ffmpeg(state: tauri::State<'_, AppState>) -> Result<bool, String> {
    Ok(state.ffmpeg.is_available())
}

/// 本地 API 的端口与令牌，供 `<audio>`/`<video>` 拼 `/serve` 地址。
///
/// 这两个标签的 `src` 无法自定义请求头，所以令牌只能走查询参数
/// （服务端 `/serve` 对 `?token=` 和 `X-Koru-Token` 都接受）。
/// 走 IPC 下发而不是让前端读文件，是因为前端没有文件系统权限。
#[tauri::command]
fn api_credentials() -> crate::api::server::ApiCredentials {
    crate::api::server::api_credentials()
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
    Ok(state.extension_updated.swap(false, Ordering::Relaxed))
}

#[tauri::command]
fn get_file_types() -> crate::file_types::FileTypesConfig {
    crate::file_types::load_config()
}

#[tauri::command]
fn save_file_types(
    config: crate::file_types::FileTypesConfig,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    crate::file_types::save_config(&config);
    api::server::notify_file_types_changed(&state.file_types_tx);
    Ok(())
}

#[tauri::command]
async fn list_subtitles(
    url: String,
    platform: Option<String>,
    page_url: Option<String>,
    _state: tauri::State<'_, AppState>,
) -> Result<Vec<crate::download::types::SubtitleTrack>, String> {
    let platform = platform.or_else(|| infer_platform_from_url(&url));

    match platform.as_deref() {
        Some("youtube") => {
            let page = page_url.as_deref().unwrap_or(&url);
            if !is_youtube_page_url(page) {
                return Ok(Vec::new());
            }
            download::ytdlp::list_youtube_subtitles(page, None).await
        }
        Some("bilibili") => {
            let page = page_url.as_deref().unwrap_or(&url);
            if !page.contains("bilibili.com/video/") && !page.contains("bilibili.com/bangumi/") {
                return Ok(Vec::new());
            }
            let client = media_http_client()?;
            let response = client
                .get(page)
                .header("User-Agent", download::types::BROWSER_USER_AGENT)
                .header("Referer", "https://www.bilibili.com")
                .send()
                .await
                .map_err(|e| format!("fetch bilibili page: {e}"))?;
            let html = response
                .text()
                .await
                .map_err(|e| format!("read page: {e}"))?;
            let playinfo = match download::platforms::extract_bilibili_playinfo(&html) {
                Some(p) => p,
                None => return Ok(Vec::new()),
            };
            Ok(download::platforms::extract_bilibili_subtitles(&playinfo))
        }
        _ => Ok(Vec::new()),
    }
}

// ---------------------------------------------------------------------------
// Core business logic (IPC-facing)
// ---------------------------------------------------------------------------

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
    // --- CNTV 预处理：h5e/enc/enc2 → 反查普通 hls_url ---
    let (url, cntv_title) =
        match crate::download::cntv::resolve_cntv_url(&url, extras.referer.as_deref()).await {
            Ok(resolved) => (resolved.url, resolved.title),
            Err(e) => return Err(e),
        };
    // --- CNTV 预处理结束 ---
    let extras = DownloadExtras {
        audio_url: extras.audio_url.map(|value| normalize_media_url(&value)),
        referer: extras.referer,
        request_headers: extras.request_headers,
        audio_request_headers: extras.audio_request_headers,
        format_selector: extras.format_selector,
        output_format: extras.output_format,
        content_length: extras.content_length,
        subtitle_urls: extras.subtitle_urls,
        subtitle_langs: extras.subtitle_langs,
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
        .or(cntv_title)
        .unwrap_or_else(|| infer_filename_from_url(&url));
    let filename = normalize_download_filename(
        &sanitize_filename(&filename),
        &url,
        platform.as_deref(),
        extras.audio_url.as_deref(),
        info.mime_type.as_deref(),
        extras.output_format.as_deref(),
    );
    let destination = normalize_manifest_destination(
        resolve_destination(&filename, save_path.as_deref()),
        &filename,
    );
    let destination_text = destination.to_string_lossy().to_string();

    let id = state.store.safe_lock().insert_task(&task::store::NewTask {
        url: &url,
        filename: &filename,
        save_path: &destination_text,
        total_size,
        segments: choose_segment_count(total_size),
        mime_type: info.mime_type.as_deref(),
        platform: platform.as_deref(),
        audio_url: extras.audio_url.as_deref(),
        referer: extras.referer.as_deref(),
        request_headers: request_headers_json.as_deref(),
        audio_request_headers: audio_request_headers_json.as_deref(),
        format_selector: extras.format_selector.as_deref(),
        subtitle_urls: extras.subtitle_urls.as_deref(),
        subtitle_langs: extras.subtitle_langs.as_deref(),
    })?;

    if start_immediately {
        spawn_download(state, id)?;
    }

    Ok(id)
}

pub(crate) fn pause_all_downloads(state: &AppState) -> Result<(), String> {
    // 先置取消并标 paused（含那些已在跑但状态还没落库的），再兜底扫一遍 DB。
    state.pause_all_running()?;

    let store = state.store.safe_lock();
    for task in store.list_tasks()? {
        if task.status == TaskStatus::Downloading {
            store.mark_paused(task.id)?;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Application entry point
// ---------------------------------------------------------------------------

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let db_path = dirs_next::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Koru")
        .join("tasks.db");

    std::fs::create_dir_all(db_path.parent().unwrap()).ok();

    let store = TaskStore::open(&db_path).expect("failed to init store");
    let ffmpeg = Ffmpeg::new();
    let (file_types_tx, _) = tokio::sync::broadcast::channel::<()>(4);
    let app_state = AppState::new(store, ffmpeg, file_types_tx);
    let api_state = app_state.clone();
    let window_event_state = app_state.clone();

    tauri::Builder::default()
        // release 构建是 windows_subsystem = "windows"，没有控制台可写；前端
        // DevTools 在 release 下也关闭。没有文件日志时，用户报「下载失败」我们
        // 手里只有一个 UI 文案。这里把日志落到 %LOCALAPPDATA%\Koru\logs\。
        .plugin(
            tauri_plugin_log::Builder::new()
                // 用显式目录而不是 `LogDir`：后者按 identifier 落到
                // `%LOCALAPPDATA%\com.koru.desktop\logs`，与数据目录 `Koru` 分叉，
                // 卸载钩子（删 `%LOCALAPPDATA%\Koru`）就清不掉日志。
                .target(tauri_plugin_log::Target::new(
                    tauri_plugin_log::TargetKind::Folder {
                        path: crate::utils::path::koru_data_dir().join("logs"),
                        file_name: Some("koru".to_string()),
                    },
                ))
                .target(tauri_plugin_log::Target::new(
                    tauri_plugin_log::TargetKind::Stdout,
                ))
                .level(log::LevelFilter::Info)
                .max_file_size(5 * 1024 * 1024)
                // 只留最近 5 个文件：KeepAll 会让日志无限增长，长期运行的机器
                // 上几十 MB 的日志对排障也没帮助。
                .rotation_strategy(tauri_plugin_log::RotationStrategy::KeepSome(5))
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                // A second launch (double-clicking the icon) fires this in the
                // already-running instance. Restore from minimized / tray-hidden
                // BEFORE focusing — set_focus() alone can't bring back a window
                // that is minimized or hidden on Windows.
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            fetch_file_info,
            default_download_dir,
            choose_download_dir,
            list_tasks,
            import_local_videos,
            open_editor,
            export_edit,
            cancel_editor_export,
            create_task,
            get_pending_download,
            fetch_pending_file_info,
            confirm_pending_download,
            cancel_pending_download,
            get_task,
            show_download_completed,
            delete_task,
            delete_tasks,
            pause_task,
            pause_all,
            resume_task,
            restart_task,
            open_task_file,
            reveal_task_file,
            check_ffmpeg,
            api_credentials,
            browser_integration_info,
            prepare_browser_integration,
            reveal_browser_extension_dir,
            open_browser_extensions,
            check_extension_update,
            open_user_guide,
            get_file_types,
            save_file_types,
            list_subtitles,
            run_task_transcode,
            cancel_task_transcode,
            native_titlebar::apply_native_titlebar_theme,
            open_player_window,
            list_audio_tasks,
            list_video_tasks,
            collect_video_files,
            probe_video_info,
            open_video_player,
        ])
        .setup(move |app| {
            let port = 17320u16;
            let api_state = api_state.clone();
            let app_handle = app.handle().clone();

            // Store AppHandle in AppState for event emission
            api_state.set_app_handle(app_handle.clone());

            // 启动时把上次进程残留的 downloading 归为 paused：下载线程已随进程消失，
            // 不会再有完成/失败回调，不回收的话任务会永远显示"下载中"。
            if let Ok(recovered) = api_state.store.safe_lock().recover_interrupted() {
                if recovered > 0 {
                    log::info!("[koru] {recovered} interrupted task(s) marked paused");
                }
            }

            // 启动时把历史已完成任务登记进 /serve 白名单，
            // 否则重启后播放器读不到上一轮下载的文件。
            if let Ok(tasks) = api_state.store.safe_lock().list_tasks() {
                let completed: Vec<_> = tasks
                    .iter()
                    .filter(|task| task.status == crate::download::types::TaskStatus::Completed)
                    .map(crate::utils::path::task_file_path)
                    .collect();
                api_state.allow_servable_many(completed.iter().map(|path| path.as_path()));
            }

            // Set window icon
            if let Some(window) = app.get_webview_window("main") {
                if let Ok(resource_dir) = app.path().resource_dir() {
                    let icon_path = resource_dir.join("icons/icon.png");
                    if let Ok(icon) = tauri::image::Image::from_path(&icon_path) {
                        let _ = window.set_icon(icon);
                    }
                }
                // Apply default (wubai light) titlebar colors so the native chrome matches the theme on first paint
                let default_colors = native_titlebar::ThemeColors {
                    background: [255, 255, 255],
                    text: [26, 29, 33],
                    primary: [37, 99, 235],
                };
                native_titlebar::apply_to_all(app.handle(), &default_colors);
            }

            // Auto-update extension on startup
            if auto_update_extension(app.handle()) {
                app_handle
                    .state::<AppState>()
                    .extension_updated
                    .store(true, Ordering::Relaxed);
            }

            #[cfg(not(target_os = "windows"))]
            if let Err(error) = crate::utils::browser::ensure_native_host_registered(app.handle()) {
                log::warn!("[browser] native host registration failed: {error}");
            }

            tauri::async_runtime::spawn(async move {
                api::server::start_server(port, api_state, app_handle).await;
            });
            #[cfg(desktop)]
            system::tray::setup_tray(app.handle())?;
            Ok(())
        })
        .plugin(
            tauri::plugin::Builder::<tauri::Wry, ()>::new("koru-webview2-settings")
                .on_webview_ready(|_webview| {
                    // Hide WebView2's default context menu (Refresh / Inspect / Back...)
                    // and, outside dev builds, the DevTools themselves.
                    // Runs at webview creation, before the first navigation, so
                    // the setting applies to the very first context menu.
                    #[cfg(target_os = "windows")]
                    let _ = _webview.with_webview(|platform_webview| unsafe {
                        if let Ok(core_webview) = platform_webview.controller().CoreWebView2() {
                            if let Ok(settings) = core_webview.Settings() {
                                let _ = settings.SetAreDefaultContextMenusEnabled(false);
                                if !cfg!(debug_assertions) {
                                    let _ = settings.SetAreDevToolsEnabled(false);
                                }
                            }
                        }
                    });
                })
                .build(),
        )
        .on_window_event(move |window, event| {
            match event {
                tauri::WindowEvent::CloseRequested { api, .. } => {
                    let label = window.label();
                    if label == "main" {
                        let _ = window.hide();
                        api.prevent_close();
                    } else if let Some(request_id) = label.strip_prefix("download-request-") {
                        remove_pending_download(&window_event_state, request_id);
                    } else if label == player::commands::PLAYER_SERVABLE_SESSION {
                        // 视频播放器关闭：撤销它递归登记的那批文件。
                        // 否则「选过一次文件夹」= 该目录永久可被 /serve 读取。
                        window_event_state
                            .revoke_servable_session(player::commands::PLAYER_SERVABLE_SESSION);
                        log::info!("[serve] 视频播放器已关闭，撤销本次会话的文件授权");
                    }
                }
                tauri::WindowEvent::Focused(true) => {
                    // Windows may reset titlebar colors on focus changes — reapply cached theme
                    if let Ok(colors) = window_event_state.theme_colors.read() {
                        native_titlebar::apply(window, &colors);
                    }
                }
                _ => {}
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

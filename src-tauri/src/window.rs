use std::time::Duration;
use uuid::Uuid;

use tauri::Manager;

use crate::utils::mutex::SafeLock;
use crate::AppState;
use crate::PendingDownload;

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
    state.pending_downloads.safe_lock().remove(request_id);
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

pub(crate) fn open_download_progress_window(
    app: &tauri::AppHandle,
    task_id: i64,
) -> Result<(), String> {
    open_download_window(
        app,
        &format!("download-progress-{task_id}"),
        "下载状态",
        900.0,
        400.0,
        true,
    )
}

pub(crate) fn open_download_completed_window(
    app: &tauri::AppHandle,
    task_id: i64,
) -> Result<(), String> {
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

mod api;
mod download;
mod extractor;
mod media;
mod system;
mod task;

use std::path::PathBuf;
use std::sync::Mutex;

use tauri::Manager;

use crate::download::engine::get_file_info;
use crate::download::types::FileInfo;
use crate::media::ffmpeg::Ffmpeg;
use crate::task::store::TaskStore;

struct AppDatabase {
    store: Mutex<TaskStore>,
    ffmpeg: Ffmpeg,
}

#[tauri::command]
async fn fetch_file_info(url: String) -> Result<FileInfo, String> {
    let client = reqwest::Client::new();
    get_file_info(&client, &url).await
}

#[tauri::command]
async fn list_tasks(state: tauri::State<'_, AppDatabase>) -> Result<Vec<crate::task::store::TaskRow>, String> {
    state.store.lock().unwrap().list_tasks()
}

#[tauri::command]
async fn create_task(
    url: String,
    filename: String,
    save_path: String,
    platform: Option<String>,
    state: tauri::State<'_, AppDatabase>,
) -> Result<i64, String> {
    let client = reqwest::Client::new();
    let info = get_file_info(&client, &url).await?;

    state
        .store
        .lock()
        .unwrap()
        .insert_task(&url, &filename, &save_path, info.size, 4, info.mime_type.as_deref(), platform.as_deref())
}

#[tauri::command]
async fn delete_task(task_id: i64, state: tauri::State<'_, AppDatabase>) -> Result<(), String> {
    state.store.lock().unwrap().delete_task(task_id)
}

#[tauri::command]
async fn check_ffmpeg(state: tauri::State<'_, AppDatabase>) -> Result<bool, String> {
    Ok(state.ffmpeg.is_available())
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

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .manage(AppDatabase { store: Mutex::new(store), ffmpeg })
        .invoke_handler(tauri::generate_handler![
            fetch_file_info,
            list_tasks,
            create_task,
            delete_task,
            check_ffmpeg,
        ])
        .setup(|app| {
            let port = 17320u16;
            tauri::async_runtime::spawn(async move {
                api::server::start_server(port).await;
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

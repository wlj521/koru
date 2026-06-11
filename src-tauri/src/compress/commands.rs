use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tauri::{Emitter, Manager};

use crate::compress::engine::CompressEngine;
use crate::compress::store::{CompressParams, CompressStore};
use crate::media::ffmpeg::Ffmpeg;
use crate::utils::mutex::SafeLock;

#[derive(Clone)]
#[allow(dead_code)]
pub(crate) struct CompressState {
    pub store: Arc<Mutex<CompressStore>>,
    pub engine: CompressEngine,
    pub running: Arc<Mutex<std::collections::HashMap<i64, Arc<AtomicBool>>>>,
}

impl CompressState {
    #[allow(dead_code)]
    pub fn new(store: CompressStore, ffmpeg: &Ffmpeg) -> Self {
        Self {
            store: Arc::new(Mutex::new(store)),
            engine: CompressEngine::new(ffmpeg.binary().to_string()),
            running: Arc::new(Mutex::new(std::collections::HashMap::new())),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct CompressTaskInfo {
    pub id: i64,
    pub input_path: String,
    pub output_path: String,
    pub filename: String,
    pub preset: Option<String>,
    pub params: Option<CompressParams>,
    pub status: String,
    pub file_size: u64,
    pub progress: f64,
    pub error_message: Option<String>,
    pub created_at: String,
}

#[allow(dead_code)]
fn start_compress_task(
    state: &CompressState,
    task_id: i64,
    input_path: String,
    output_path: String,
    params: CompressParams,
    app: tauri::AppHandle,
) -> Result<(), String> {
    {
        let running = state.running.safe_lock();
        if running.contains_key(&task_id) {
            return Ok(());
        }
    }

    let cancel = Arc::new(AtomicBool::new(false));
    state
        .running
        .safe_lock()
        .insert(task_id, Arc::clone(&cancel));

    state.store.safe_lock().update_status(task_id, "compressing")?;

    let engine_bin = state.engine.binary().to_string();
    let store = Arc::clone(&state.store);
    let running = Arc::clone(&state.running);

    tauri::async_runtime::spawn(async move {
        let input = std::path::PathBuf::from(&input_path);
        let output = std::path::PathBuf::from(&output_path);

        let result = if input.exists() {
            let engine = CompressEngine::new(engine_bin);
            engine.compress(&input, &output, &params).await
        } else {
            Err(format!("input file not found: {input_path}"))
        };

        let _ = running.safe_lock().remove(&task_id);

        if cancel.load(Ordering::SeqCst) {
            let _ = store.safe_lock().update_status(task_id, "pending");
        } else if let Err(error) = result {
            let _ = store.safe_lock().mark_failed(task_id, &error);
        } else {
            let _ = store.safe_lock().mark_completed(task_id);
        }

        let _ = app.emit("compress-tasks-changed", ());
    });

    Ok(())
}

#[tauri::command]
#[allow(dead_code)]
pub(crate) async fn open_compress_window(app: tauri::AppHandle) -> Result<(), String> {
    let label = "compress";
    if let Some(window) = app.get_webview_window(label) {
        let _ = window.show();
        let _ = window.set_focus();
        return Ok(());
    }

    tauri::WebviewWindowBuilder::new(
        &app,
        label,
        tauri::WebviewUrl::App("index.html".into()),
    )
    .title("视频压缩")
    .inner_size(900.0, 600.0)
    .min_inner_size(700.0, 400.0)
    .resizable(true)
    .center()
    .focused(true)
    .build()
    .map_err(|e| format!("open compress window: {e}"))?;

    Ok(())
}

#[tauri::command]
#[allow(dead_code)]
pub(crate) async fn add_compress_tasks(
    files: Vec<String>,
    params: CompressParams,
    state: tauri::State<'_, CompressState>,
) -> Result<Vec<i64>, String> {
    let store = state.store.safe_lock();
    let mut ids = Vec::new();

    for input_path in &files {
        let input = std::path::PathBuf::from(input_path);
        let filename = input
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "unknown".into());

        let output_dir = input
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| ".".into());

        let output_filename = format!("compressed_{filename}");
        let output_path = std::path::Path::new(&output_dir)
            .join(&output_filename)
            .to_string_lossy()
            .into_owned();

        let id = store.insert_task(
            input_path,
            &output_path,
            &filename,
            Some(&params.mode),
            Some(&params),
        )?;
        ids.push(id);
    }

    Ok(ids)
}

#[tauri::command]
#[allow(dead_code)]
pub(crate) async fn start_compress(
    task_ids: Vec<i64>,
    state: tauri::State<'_, CompressState>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    let tasks: Vec<_> = {
        let store = state.store.safe_lock();
        task_ids
            .iter()
            .filter_map(|id| store.get_task(*id).ok().flatten())
            .collect()
    };

    for task in tasks {
        let params = task.params.clone().unwrap_or(CompressParams {
            mode: "compress".into(),
            encoder: None,
            crf: Some(23),
            preset: Some("medium".into()),
            resolution: None,
            fps: None,
            audio_codec: None,
            audio_bitrate: None,
            audio_sample_rate: None,
        });
        start_compress_task(
            &state,
            task.id,
            task.input_path,
            task.output_path,
            params,
            app.clone(),
        )?;
    }

    let _ = app.emit("compress-tasks-changed", ());
    Ok(())
}

#[tauri::command]
#[allow(dead_code)]
pub(crate) async fn cancel_compress(
    task_id: i64,
    state: tauri::State<'_, CompressState>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    if let Some(cancel) = state.running.safe_lock().remove(&task_id) {
        cancel.store(true, Ordering::SeqCst);
    }
    state.store.safe_lock().update_status(task_id, "pending")?;
    let _ = app.emit("compress-tasks-changed", ());
    Ok(())
}

#[tauri::command]
#[allow(dead_code)]
pub(crate) async fn list_compress_tasks(
    state: tauri::State<'_, CompressState>,
) -> Result<Vec<CompressTaskInfo>, String> {
    let tasks = state.store.safe_lock().list_tasks()?;
    Ok(tasks
        .into_iter()
        .map(|t| CompressTaskInfo {
            id: t.id,
            input_path: t.input_path,
            output_path: t.output_path,
            filename: t.filename,
            preset: t.preset,
            params: t.params,
            status: t.status,
            file_size: t.file_size,
            progress: t.progress,
            error_message: t.error_message,
            created_at: t.created_at,
        })
        .collect())
}

#[tauri::command]
#[allow(dead_code)]
pub(crate) async fn cleanup_compress_tasks(
    state: tauri::State<'_, CompressState>,
    app: tauri::AppHandle,
) -> Result<u64, String> {
    let count = state.store.safe_lock().delete_done_tasks()?;
    let _ = app.emit("compress-tasks-changed", ());
    Ok(count)
}

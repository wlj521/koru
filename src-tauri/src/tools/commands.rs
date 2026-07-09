use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use tauri::{Emitter, Manager};

use crate::media::ffmpeg::Ffmpeg;
use crate::tools::engine::ToolEngine;
use crate::tools::store::{ToolParams, ToolStore, ToolTaskRow};
use crate::utils::mutex::SafeLock;

#[derive(Clone)]
pub(crate) struct ToolState {
    pub store: Arc<Mutex<ToolStore>>,
    pub engine: ToolEngine,
    pub running: Arc<Mutex<std::collections::HashMap<i64, Arc<AtomicBool>>>>,
}

impl ToolState {
    pub fn new(store: ToolStore, ffmpeg: &Ffmpeg) -> Self {
        Self {
            store: Arc::new(Mutex::new(store)),
            engine: ToolEngine::new(ffmpeg.binary().to_string()),
            running: Arc::new(Mutex::new(std::collections::HashMap::new())),
        }
    }
}

fn start_tool_task(
    state: &ToolState,
    task_id: i64,
    input_path: String,
    output_path: String,
    params: ToolParams,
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

    state
        .store
        .safe_lock()
        .update_status(task_id, "processing")?;
    state.store.safe_lock().update_progress(task_id, 0.0)?;

    // Emit immediately so UI shows the task as compressing with 0%
    let _ = app.emit("tools-tasks-changed", ());

    let engine_bin = state.engine.binary().to_string();
    let store = Arc::clone(&state.store);
    let running = Arc::clone(&state.running);
    let app_clone = app.clone();

    tauri::async_runtime::spawn(async move {
        let input = std::path::PathBuf::from(&input_path);
        let output = std::path::PathBuf::from(&output_path);

        let result = if input.exists() {
            let engine = ToolEngine::new(engine_bin);

            // Probe duration for progress tracking
            let source_duration = engine.probe(&input).await.ok().and_then(|i| i.duration);

            // Pass probed duration to engine for progress tracking
            let store_clone = Arc::clone(&store);
            let tid = task_id;
            let last_emit = Arc::new(Mutex::new(Instant::now()));
            let last_pct = Arc::new(AtomicU32::new(0));
            let app_cb = app_clone.clone();
            let cancel_flag = Arc::clone(&cancel);
            engine
                .process_with_progress(
                    &input,
                    &output,
                    &params,
                    source_duration,
                    Some(move |progress| {
                        let _ = store_clone.safe_lock().update_progress(tid, progress);
                        let pct = progress as u32;
                        let old_pct = last_pct.fetch_max(pct, Ordering::Relaxed);
                        let pct_changed = old_pct < pct;
                        let mut last = last_emit.safe_lock();
                        if pct_changed || last.elapsed().as_secs() >= 2 {
                            *last = Instant::now();
                            let _ = app_cb.emit("tools-tasks-changed", ());
                        }
                    }),
                    Some(cancel_flag),
                )
                .await
        } else {
            Err(format!("input file not found: {input_path}"))
        };

        let _ = running.safe_lock().remove(&task_id);

        if cancel.load(Ordering::SeqCst) {
            let _ = store.safe_lock().update_status(task_id, "pending");
            let _ = std::fs::remove_file(&output);
        } else if let Err(error) = result {
            let _ = store.safe_lock().mark_failed(task_id, &error);
        } else {
            let _ = store.safe_lock().mark_completed(task_id);
        }

        let _ = app.emit("tools-tasks-changed", ());
    });

    Ok(())
}

#[tauri::command]
pub(crate) async fn open_tools_window(app: tauri::AppHandle) -> Result<(), String> {
    let label = "tools";
    if let Some(window) = app.get_webview_window(label) {
        let _ = window.show();
        let _ = window.set_focus();
        return Ok(());
    }

    let window =
        tauri::WebviewWindowBuilder::new(&app, label, tauri::WebviewUrl::App("index.html".into()))
            .title("Koru 工具")
            .inner_size(950.0, 560.0)
            .min_inner_size(700.0, 400.0)
            .resizable(true)
            .center()
            .focused(true)
            .build()
            .map_err(|e| format!("open compress window: {e}"))?;

    if let Ok(resource_dir) = app.path().resource_dir() {
        let icon_path = resource_dir.join("icons/tarui-desktop-64.png");
        if let Ok(icon) = tauri::image::Image::from_path(&icon_path) {
            let _ = window.set_icon(icon);
        }
    }

    Ok(())
}

#[tauri::command]
pub(crate) async fn add_tool_tasks(
    files: Vec<String>,
    params: ToolParams,
    target_format: Option<String>,
    state: tauri::State<'_, ToolState>,
) -> Result<Vec<i64>, String> {
    let mut ids = Vec::new();

    for input_path in &files {
        let input = std::path::PathBuf::from(input_path);
        let filename = input
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "unknown".into());

        let file_size = input.metadata().map(|m| m.len()).unwrap_or(0);

        let output_dir = input
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| ".".into());

        let mut stem = input
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let ext = input
            .extension()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();

        // Determine output extension based on mode
        let output_ext = if params.mode == "extract_audio" {
            match params.audio_codec.as_deref() {
                Some("libmp3lame") => "mp3",
                Some("aac") => "m4a",
                Some("libopus") => "opus",
                Some("libvorbis") => "ogg",
                Some("flac") => "flac",
                _ => "mp3",
            }
        } else if params.mode == "convert" {
            target_format.as_deref().unwrap_or("mp4")
        } else {
            ext.as_str()
        };

        // Build output filename
        let output_path = loop {
            let name = format!("output_{stem}.{output_ext}");
            let candidate = std::path::Path::new(&output_dir).join(name);
            if !candidate.exists() {
                break candidate.to_string_lossy().into_owned();
            }
            stem.push('_');
        };

        let store = state.store.safe_lock();
        let id = store.insert_task(
            input_path,
            &output_path,
            &filename,
            Some(&params.mode),
            Some(&params),
            file_size,
        )?;
        ids.push(id);
    }

    Ok(ids)
}

fn compute_output_ext(params: &ToolParams, target_format: Option<&str>, input_ext: &str) -> String {
    if params.mode == "extract_audio" {
        match params.audio_codec.as_deref() {
            Some("libmp3lame") => "mp3".into(),
            Some("aac") => "m4a".into(),
            Some("libopus") => "opus".into(),
            Some("libvorbis") => "ogg".into(),
            Some("flac") => "flac".into(),
            _ => "mp3".into(),
        }
    } else if params.mode == "convert" {
        target_format.unwrap_or(input_ext).into()
    } else {
        input_ext.into()
    }
}

#[tauri::command]
pub(crate) async fn start_tools(
    task_ids: Vec<i64>,
    params: Option<ToolParams>,
    target_format: Option<String>,
    state: tauri::State<'_, ToolState>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    // If params provided from UI, update all pending tasks first
    if let Some(ref p) = params {
        state.store.safe_lock().update_params(&task_ids, p)?;
    }

    let tasks: Vec<_> = {
        let store = state.store.safe_lock();
        task_ids
            .iter()
            .filter_map(|id| store.get_task(*id).ok().flatten())
            .collect()
    };

    for task in tasks {
        let params = task.params.clone().unwrap_or(ToolParams {
            mode: "convert".into(),
            audio_codec: None,
            audio_bitrate: None,
            audio_sample_rate: None,
            audio_channels: None,
        });

        // Regenerate output path based on current params
        let input = std::path::Path::new(&task.input_path);
        let input_ext = input
            .extension()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let output_ext = compute_output_ext(&params, target_format.as_deref(), &input_ext);

        let output_dir = input
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| ".".into());
        let mut stem = input
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let output_path = loop {
            let name = format!("output_{stem}.{output_ext}");
            let candidate = std::path::Path::new(&output_dir).join(name);
            if !candidate.exists() {
                break candidate.to_string_lossy().into_owned();
            }
            stem.push('_');
        };

        // Update output path in DB if it changed
        if output_path != task.output_path {
            state
                .store
                .safe_lock()
                .update_output_path(task.id, &output_path)?;
        }

        start_tool_task(
            &state,
            task.id,
            task.input_path,
            output_path,
            params,
            app.clone(),
        )?;
    }

    let _ = app.emit("tools-tasks-changed", ());
    Ok(())
}

#[tauri::command]
pub(crate) async fn cancel_tool(
    task_id: i64,
    state: tauri::State<'_, ToolState>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    if let Some(cancel) = state.running.safe_lock().remove(&task_id) {
        cancel.store(true, Ordering::SeqCst);
    }
    state.store.safe_lock().update_status(task_id, "pending")?;
    let _ = app.emit("tools-tasks-changed", ());
    Ok(())
}

#[tauri::command]
pub(crate) async fn list_tool_tasks(
    state: tauri::State<'_, ToolState>,
) -> Result<Vec<ToolTaskRow>, String> {
    state.store.safe_lock().list_tasks()
}

#[tauri::command]
pub(crate) async fn cleanup_tool_tasks(
    state: tauri::State<'_, ToolState>,
    app: tauri::AppHandle,
) -> Result<u64, String> {
    let count = state.store.safe_lock().delete_done_tasks()?;
    let _ = app.emit("tools-tasks-changed", ());
    Ok(count)
}

#[tauri::command]
pub(crate) async fn delete_tool_task(
    task_id: i64,
    state: tauri::State<'_, ToolState>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    state.store.safe_lock().delete_task(task_id)?;
    let _ = app.emit("tools-tasks-changed", ());
    Ok(())
}

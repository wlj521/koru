use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use tauri::{Emitter, Manager};

use crate::compress::engine::{CompressEngine, VideoProbeInfo};
use crate::compress::store::{CompressParams, CompressStore, CompressTaskRow};
use crate::media::ffmpeg::Ffmpeg;
use crate::utils::mutex::SafeLock;

#[derive(Clone)]
pub(crate) struct CompressState {
    pub store: Arc<Mutex<CompressStore>>,
    pub engine: CompressEngine,
    pub running: Arc<Mutex<std::collections::HashMap<i64, Arc<AtomicBool>>>>,
}

impl CompressState {
    pub fn new(store: CompressStore, ffmpeg: &Ffmpeg) -> Self {
        Self {
            store: Arc::new(Mutex::new(store)),
            engine: CompressEngine::new(ffmpeg.binary().to_string()),
            running: Arc::new(Mutex::new(std::collections::HashMap::new())),
        }
    }
}

fn start_compress_task(
    state: &CompressState,
    task_id: i64,
    input_path: String,
    output_path: String,
    mut params: CompressParams,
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
    state.store.safe_lock().update_progress(task_id, 0.0)?;

    // Emit immediately so UI shows the task as compressing with 0%
    let _ = app.emit("compress-tasks-changed", ());

    let engine_bin = state.engine.binary().to_string();
    let store = Arc::clone(&state.store);
    let running = Arc::clone(&state.running);
    let app_clone = app.clone();

    tauri::async_runtime::spawn(async move {
        let input = std::path::PathBuf::from(&input_path);
        let output = std::path::PathBuf::from(&output_path);

        let result = if input.exists() {
            let engine = CompressEngine::new(engine_bin);

            // Probe source BEFORE spawning ffmpeg (avoids Windows file-lock issues)
            let probe_result = engine.probe(&input).await;
            let probe_info = match probe_result {
                Ok(info) => Some(info),
                Err(e) => {
                    eprintln!("[compress] WARN: ffprobe failed for {}: {}", input.display(), e);
                    None
                }
            };
            let file_size = std::fs::metadata(&input).map(|m| m.len()).unwrap_or(0);

            // Get duration: prefer ffprobe, fallback to estimating from bitrate + file_size
            let source_duration = probe_info.as_ref().and_then(|i| i.duration);
            let source_bitrate = probe_info.as_ref().and_then(|i| i.bitrate);
            let duration = source_duration.or_else(|| {
                // Fallback: estimate duration from file_size / bitrate
                if let (Some(br), true) = (source_bitrate, file_size > 0) {
                    if br > 0 {
                        let est = (file_size as f64 * 8.0) / br as f64;
                        eprintln!("[compress] probe duration missing, estimated {:.1}s from bitrate {}bps + size {}B", est, br, file_size);
                        return Some(est);
                    }
                }
                None
            });

            eprintln!("[compress] task={task_id} mode={} file_size={}",
                params.mode, file_size);

            // Pass probed duration to engine for progress tracking
            let source_duration = duration;

            let store_clone = Arc::clone(&store);
            let tid = task_id;
            let last_emit = Arc::new(Mutex::new(Instant::now()));
            let last_pct = Arc::new(AtomicU32::new(0));
            let app_cb = app_clone.clone();
            let cancel_flag = Arc::clone(&cancel);
            engine
                .compress_with_progress(&input, &output, &params, source_duration, Some(move |progress| {
                    let _ = store_clone.safe_lock().update_progress(tid, progress);
                    let pct = progress as u32;
                    let old_pct = last_pct.fetch_max(pct, Ordering::Relaxed);
                    let pct_changed = old_pct < pct;
                    let mut last = last_emit.safe_lock();
                    if pct_changed || last.elapsed().as_secs() >= 2 {
                        *last = Instant::now();
                        let _ = app_cb.emit("compress-tasks-changed", ());
                    }
                }), Some(cancel_flag))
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

        let _ = app.emit("compress-tasks-changed", ());
    });

    Ok(())
}

#[tauri::command]
pub(crate) async fn open_compress_window(app: tauri::AppHandle) -> Result<(), String> {
    let label = "compress";
    if let Some(window) = app.get_webview_window(label) {
        let _ = window.show();
        let _ = window.set_focus();
        return Ok(());
    }

    let window = tauri::WebviewWindowBuilder::new(
        &app,
        label,
        tauri::WebviewUrl::App("index.html".into()),
    )
    .title("Koru 工具")
    .inner_size(950.0, 680.0)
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
pub(crate) async fn add_compress_tasks(
    files: Vec<String>,
    params: CompressParams,
    target_format: Option<String>,
    state: tauri::State<'_, CompressState>,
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

        let mut stem = input.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let ext = input.extension().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();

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
            let name = format!("compressed_{stem}.{output_ext}");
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

#[tauri::command]
pub(crate) async fn start_compress(
    task_ids: Vec<i64>,
    params: Option<CompressParams>,
    state: tauri::State<'_, CompressState>,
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
        let params = task.params.clone().unwrap_or(CompressParams {
            mode: "convert".into(),
            audio_codec: None,
            audio_bitrate: None,
            audio_sample_rate: None,
            audio_channels: None,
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
pub(crate) async fn list_compress_tasks(
    state: tauri::State<'_, CompressState>,
) -> Result<Vec<CompressTaskRow>, String> {
    state.store.safe_lock().list_tasks()
}

#[tauri::command]
pub(crate) async fn cleanup_compress_tasks(
    state: tauri::State<'_, CompressState>,
    app: tauri::AppHandle,
) -> Result<u64, String> {
    let count = state.store.safe_lock().delete_done_tasks()?;
    let _ = app.emit("compress-tasks-changed", ());
    Ok(count)
}

#[tauri::command]
pub(crate) async fn delete_compress_task(
    task_id: i64,
    state: tauri::State<'_, CompressState>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    state.store.safe_lock().delete_task(task_id)?;
    let _ = app.emit("compress-tasks-changed", ());
    Ok(())
}

#[tauri::command]
pub(crate) async fn probe_video(
    path: String,
    state: tauri::State<'_, CompressState>,
) -> Result<VideoProbeInfo, String> {
    let engine = CompressEngine::new(state.engine.binary().to_string());
    engine.probe(std::path::Path::new(&path)).await
}

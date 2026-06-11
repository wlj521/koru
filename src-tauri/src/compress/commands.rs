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

            eprintln!("[compress] task={task_id} mode={} duration={:?} bitrate={:?} file_size={} target_ratio={:?}",
                params.mode, duration, source_bitrate, file_size, params.target_ratio);

            if params.mode == "compress" {
                if let Some(ratio) = params.target_ratio {
                    // --- Ratio-based compression with adaptive quality ---
                    if let Some(dur) = duration {
                        if dur > 0.0 && file_size > 0 {
                            // Use file_size/duration for accurate average bitrate
                            // (ffprobe's format.bit_rate can be inflated by container overhead)
                            let source_total_bps = ((file_size as f64 * 8.0) / dur) as u64;
                            let probe_audio_bps = probe_info.as_ref()
                                .and_then(|i| i.audio_bitrate)
                                .unwrap_or(192_000);

                            eprintln!("[compress] source_bps={} (ffprobe={:?}) probe_audio={}",
                                source_total_bps, source_bitrate, probe_audio_bps);

                            // --- Step 1: Adaptive audio bitrate ---
                            let target_total_bps = (source_total_bps as f64 * ratio) as u64;
                            let audio_bps = if target_total_bps <= 300_000 {
                                64_000
                            } else if target_total_bps <= 600_000 {
                                96_000
                            } else if target_total_bps <= 1_000_000 {
                                128_000
                            } else {
                                // Use probed audio bitrate to match source
                                probe_audio_bps
                            };

                            // --- Step 2: Calculate video bitrate ---
                            // We want: output_file = source_file * ratio
                            // output = (target_video + audio) * duration / 8
                            // target_video = source_total * ratio - audio
                            let target_video_bps = ((source_total_bps as f64 * ratio) as u64)
                                .saturating_sub(audio_bps);

                            // Safety: video bitrate should not exceed source video bitrate
                            let source_video_bps = source_total_bps.saturating_sub(probe_audio_bps);
                            let video_bps = target_video_bps.min(source_video_bps);
                            let video_kbps = video_bps / 1000;

                            // --- Step 3: Adaptive resolution scaling ---
                            let source_width = probe_info.as_ref().and_then(|i| i.width).unwrap_or(1920);
                            let source_res_rank = if source_width >= 1920 { 5 }
                                else if source_width >= 1280 { 3 }  // 720p
                                else if source_width >= 640 { 2 }   // 480p
                                else { 1 }; // 360p

                            let auto_resolution = if video_kbps >= 2000 {
                                None // keep original resolution
                            } else if video_kbps >= 1000 {
                                Some("1080p")
                            } else if video_kbps >= 500 {
                                Some("720p")
                            } else if video_kbps >= 200 {
                                Some("480p")
                            } else {
                                Some("360p")
                            };

                            // Only override if auto-scaling reduces resolution
                            // (never upscale, and respect source resolution limit)
                            let should_downscale = match (auto_resolution, params.resolution.as_deref()) {
                                (Some(auto), Some(user)) => {
                                    res_rank(auto) < res_rank(user) && res_rank(auto) <= source_res_rank
                                }
                                (Some(auto), None) => res_rank(auto) <= source_res_rank,
                                _ => false,
                            };

                            if should_downscale {
                                if let Some(r) = auto_resolution {
                                    params.resolution = Some(r.into());
                                }
                            }

                            // Set audio bitrate
                            let audio_kbps = audio_bps / 1000;
                            params.audio_bitrate = Some(format!("{}k", audio_kbps));

                            eprintln!("[compress] ratio={ratio} dur={dur:.1}s source={}kbps target_video={}kbps audio={}kbps resolution={:?}",
                                source_total_bps / 1000, video_kbps, audio_kbps, params.resolution);

                            if video_kbps > 0 {
                                params.video_bitrate = Some(format!("{}k", video_kbps));
                                params.crf = None;
                                params.maxrate = None;
                            }
                        } else {
                            eprintln!("[compress] WARN: ratio set but dur={dur:.1} file_size={file_size}, skipping");
                        }
                    } else {
                        eprintln!("[compress] WARN: ratio={ratio} but no duration, falling back to CRF");
                        if params.crf.is_none() {
                            params.crf = Some(28);
                        }
                    }
                } else if let Some(src_bitrate) = source_bitrate {
                    // --- Legacy fallback: no target_ratio, use CRF + bitrate cap ---
                    let crf = params.crf.unwrap_or(28);
                    let src_kbps = src_bitrate / 1000;
                    if src_kbps > 0 {
                        if crf >= 34 {
                            let target = (src_kbps as f64 * 0.15) as u64;
                            if target > 0 {
                                params.video_bitrate = Some(format!("{}k", target));
                                params.crf = None;
                            }
                        } else if crf >= 26 {
                            let target = (src_kbps as f64 * 0.30) as u64;
                            if target > 0 {
                                params.video_bitrate = Some(format!("{}k", target));
                                params.crf = None;
                            }
                        } else {
                            let maxrate = (src_kbps as f64 * 0.40) as u64;
                            if maxrate > 0 {
                                params.maxrate = Some(format!("{}k", maxrate));
                            }
                        }
                    }
                }
            }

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
    .title("视频压缩")
    .inner_size(900.0, 600.0)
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
            "mp4"
        } else {
            ext.as_str()
        };

        // Build output filename with percentage prefix for compress mode
        let output_path = loop {
            let name = if params.mode == "compress" {
                if let Some(ratio) = params.target_ratio {
                    let pct = (ratio * 100.0).round() as u32;
                    format!("[{}%]_{stem}.{output_ext}", pct)
                } else {
                    format!("compressed_{stem}.{output_ext}")
                }
            } else {
                format!("compressed_{stem}.{output_ext}")
            };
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
            mode: "compress".into(),
            encoder: None,
            crf: Some(23),
            preset: Some("medium".into()),
            resolution: None,
            fps: None,
            audio_codec: None,
            audio_bitrate: None,
            audio_sample_rate: None,
            video_bitrate: None,
            maxrate: None,
            target_ratio: None,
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

/// Rank resolution strings for comparison (higher = better quality).
fn res_rank(res: &str) -> u8 {
    match res {
        "360p" => 1,
        "480p" => 2,
        "720p" => 3,
        "1080p" => 4,
        "original" | "1440p" | "2160p" | "4k" => 5,
        _ => 5,
    }
}

#[tauri::command]
pub(crate) async fn probe_video(
    path: String,
    state: tauri::State<'_, CompressState>,
) -> Result<VideoProbeInfo, String> {
    let engine = CompressEngine::new(state.engine.binary().to_string());
    engine.probe(std::path::Path::new(&path)).await
}

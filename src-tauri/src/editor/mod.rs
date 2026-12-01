//! 独立剪辑窗口与导出命令。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use tauri::Emitter;
use tokio::process::Command;

use crate::media::ffmpeg::ffprobe_path_from;
use crate::media::transcode::run_ffmpeg;
use crate::task::store::TaskStore;
use crate::utils::mutex::SafeLock;
use crate::AppState;

#[derive(Deserialize)]
pub(crate) struct EditClip {
    pub source: String,
    pub start: f64,
    pub end: f64,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProgressPayload {
    job_id: String,
    progress: f64,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DonePayload {
    job_id: String,
    ok: bool,
    cancelled: bool,
    error: Option<String>,
    task_id: Option<i64>,
    output_path: Option<String>,
}

#[derive(Clone)]
struct SourceInfo {
    width: u64,
    height: u64,
    fps: f64,
    has_audio: bool,
}

#[tauri::command]
pub(crate) async fn open_editor(app: tauri::AppHandle, file_path: String) -> Result<(), String> {
    use tauri::Manager;

    let label = "editor";
    if let Some(window) = app.get_webview_window(label) {
        let _ = window.show();
        let _ = window.set_focus();
        let _ = app.emit("editor-load-file", &file_path);
        return Ok(());
    }

    let encoded = urlencoding::encode(&file_path);
    let url = format!("index.html?mode=editor&file={encoded}");
    let window = tauri::WebviewWindowBuilder::new(&app, label, tauri::WebviewUrl::App(url.into()))
        .title("Koru 剪辑")
        .inner_size(1280.0, 800.0)
        .min_inner_size(960.0, 600.0)
        .resizable(true)
        .center()
        .focused(true)
        .build()
        .map_err(|e| format!("open editor window: {e}"))?;

    if let Ok(resource_dir) = app.path().resource_dir() {
        let icon_path = resource_dir.join("icons/tarui-desktop-64.png");
        if let Ok(icon) = tauri::image::Image::from_path(&icon_path) {
            let _ = window.set_icon(icon);
        }
    }

    Ok(())
}

#[tauri::command]
pub(crate) async fn export_edit(
    clips: Vec<EditClip>,
    job_id: String,
    output_path: Option<String>,
    state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    if clips.is_empty() {
        return Err("没有可导出的片段".to_string());
    }
    for clip in &clips {
        if !Path::new(&clip.source).is_file() {
            return Err(format!("文件不存在：{}", clip.source));
        }
        if !clip.start.is_finite() || !clip.end.is_finite() || clip.end <= clip.start + 0.01 {
            return Err("片段时间范围无效".to_string());
        }
    }

    let ffmpeg_bin = state.ffmpeg.binary().to_string();
    let store = state.store.clone();
    let jobs = state.media_jobs.clone();
    let cancel = Arc::new(AtomicBool::new(false));
    jobs.safe_lock().insert(job_id.clone(), Arc::clone(&cancel));
    let serve_state = state.inner().clone();

    tauri::async_runtime::spawn(async move {
        let result = export_job(
            &ffmpeg_bin,
            &clips,
            &job_id,
            output_path.as_deref(),
            Arc::clone(&cancel),
            &app,
        )
        .await;
        jobs.safe_lock().remove(&job_id);

        let cancelled = cancel.load(Ordering::SeqCst);
        let payload = match result {
            _ if cancelled => DonePayload {
                job_id: job_id.clone(),
                ok: false,
                cancelled: true,
                error: None,
                task_id: None,
                output_path: None,
            },
            Ok(output) => match insert_generated_record(&store, &output) {
                Ok(task_id) => {
                    serve_state.allow_servable(&output);
                    serve_state.emit_tasks_changed();
                    DonePayload {
                        job_id: job_id.clone(),
                        ok: true,
                        cancelled: false,
                        error: None,
                        task_id: Some(task_id),
                        output_path: Some(output.to_string_lossy().into_owned()),
                    }
                }
                Err(error) => DonePayload {
                    job_id: job_id.clone(),
                    ok: false,
                    cancelled: false,
                    error: Some(error),
                    task_id: None,
                    output_path: None,
                },
            },
            Err(error) => DonePayload {
                job_id: job_id.clone(),
                ok: false,
                cancelled: false,
                error: Some(error),
                task_id: None,
                output_path: None,
            },
        };

        let _ = app.emit("editor-export-done", payload);
    });

    Ok(())
}

#[tauri::command]
pub(crate) async fn cancel_editor_export(
    job_id: String,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    if let Some(flag) = state.media_jobs.safe_lock().get(&job_id) {
        flag.store(true, Ordering::SeqCst);
    }
    Ok(())
}

async fn export_job(
    ffmpeg_bin: &str,
    clips: &[EditClip],
    job_id: &str,
    output_path: Option<&str>,
    cancel: Arc<AtomicBool>,
    app: &tauri::AppHandle,
) -> Result<PathBuf, String> {
    let ffprobe_bin = ffprobe_path_from(ffmpeg_bin);
    let mut cache: HashMap<PathBuf, SourceInfo> = HashMap::new();
    let mut infos = Vec::with_capacity(clips.len());

    for clip in clips {
        let path = PathBuf::from(&clip.source);
        if !cache.contains_key(&path) {
            let info = probe_source(&ffprobe_bin, &path).await?;
            cache.insert(path.clone(), info);
        }
        infos.push(
            cache
                .get(&path)
                .cloned()
                .ok_or_else(|| format!("读取视频信息失败：{}", path.to_string_lossy()))?,
        );
    }

    let target = infos
        .first()
        .cloned()
        .ok_or_else(|| "没有可导出的片段".to_string())?;
    let has_audio = infos.iter().any(|info| info.has_audio);
    let total_duration: f64 = clips
        .iter()
        .map(|clip| (clip.end - clip.start).max(0.01))
        .sum();
    let output = resolve_output_path(output_path, Path::new(&clips[0].source))?;
    if paths_equal(&output, Path::new(&clips[0].source)) {
        return Err("导出路径不能与源文件相同".to_string());
    }
    let args = build_args(clips, &infos, &target, has_audio, &output);

    let progress_job_id = job_id.to_string();
    let app_cb = app.clone();
    let ff = run_ffmpeg(
        ffmpeg_bin,
        &args,
        Some(total_duration),
        Arc::clone(&cancel),
        move |progress| {
            let _ = app_cb.emit(
                "editor-export-progress",
                ProgressPayload {
                    job_id: progress_job_id.clone(),
                    progress,
                },
            );
        },
    )
    .await;

    if cancel.load(Ordering::SeqCst) {
        let _ = std::fs::remove_file(&output);
        return Ok(output);
    }
    if let Err(error) = ff {
        let _ = std::fs::remove_file(&output);
        return Err(error);
    }

    Ok(output)
}

fn resolve_output_path(output_path: Option<&str>, source: &Path) -> Result<PathBuf, String> {
    let Some(raw_path) = output_path.map(str::trim).filter(|value| !value.is_empty()) else {
        return build_output_path(source);
    };

    let mut path = PathBuf::from(raw_path);
    let is_mp4 = path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("mp4"));
    if !is_mp4 {
        path.set_extension("mp4");
    }

    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() && !parent.is_dir() {
            return Err(format!("导出目录不存在：{}", parent.to_string_lossy()));
        }
    }

    Ok(path)
}

fn paths_equal(left: &Path, right: &Path) -> bool {
    normalize_for_compare(left) == normalize_for_compare(right)
}

fn normalize_for_compare(path: &Path) -> String {
    let resolved = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let text = resolved.to_string_lossy().into_owned();
    #[cfg(windows)]
    {
        text.replace('/', "\\").to_lowercase()
    }
    #[cfg(not(windows))]
    {
        text
    }
}

fn insert_generated_record(store: &Arc<Mutex<TaskStore>>, output: &Path) -> Result<i64, String> {
    let filename = output
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "output.mp4".into());
    let save_path = output
        .parent()
        .map(|parent| parent.to_string_lossy().into_owned())
        .unwrap_or_else(|| ".".into());
    let size = output.metadata().map(|meta| meta.len()).unwrap_or(0);
    let path = output.to_string_lossy().into_owned();
    let store = store.safe_lock();
    store.insert_generated_task(
        &path,
        &filename,
        &save_path,
        size,
        Some("video/mp4"),
        "editor",
    )
}

fn build_output_path(input: &Path) -> Result<PathBuf, String> {
    let directory = input.parent().unwrap_or_else(|| Path::new("."));
    let stem = input
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_else(|| "output".into());

    let mut candidate = directory.join(format!("{stem} (剪辑).mp4"));
    let mut index = 1;
    while candidate.exists() {
        candidate = directory.join(format!("{stem} (剪辑 {index}).mp4"));
        index += 1;
    }
    Ok(candidate)
}

fn build_args(
    clips: &[EditClip],
    infos: &[SourceInfo],
    target: &SourceInfo,
    has_audio: bool,
    output: &Path,
) -> Vec<String> {
    let mut args: Vec<String> = vec![
        "-y".into(),
        "-hide_banner".into(),
        "-stats_period".into(),
        "0.5".into(),
    ];

    for clip in clips {
        let duration = (clip.end - clip.start).max(0.01);
        args.extend([
            "-ss".into(),
            format!("{:.3}", clip.start.max(0.0)),
            "-t".into(),
            format!("{duration:.3}"),
            "-i".into(),
            clip.source.clone(),
        ]);
    }

    let width = (target.width.max(2)) & !1;
    let height = (target.height.max(2)) & !1;
    let fps = format_fps(target.fps);
    let mut filters = Vec::new();

    for (index, info) in infos.iter().enumerate() {
        filters.push(format!(
            "[{index}:v]scale={width}:{height}:force_original_aspect_ratio=decrease,pad={width}:{height}:(ow-iw)/2:(oh-ih)/2,setsar=1,fps={fps},format=yuv420p,setpts=PTS-STARTPTS[v{index}]"
        ));
        if has_audio {
            if info.has_audio {
                filters.push(format!(
                    "[{index}:a]aresample=48000,aformat=sample_fmts=fltp:channel_layouts=stereo,asetpts=PTS-STARTPTS[a{index}]"
                ));
            } else {
                let duration = (clips[index].end - clips[index].start).max(0.01);
                filters.push(format!(
                    "anullsrc=channel_layout=stereo:sample_rate=48000,atrim=0:{duration:.3},asetpts=PTS-STARTPTS[a{index}]"
                ));
            }
        }
    }

    let concat_inputs: String = (0..clips.len())
        .map(|index| {
            if has_audio {
                format!("[v{index}][a{index}]")
            } else {
                format!("[v{index}]")
            }
        })
        .collect();
    let concat_outputs = if has_audio { "[outv][outa]" } else { "[outv]" };
    filters.push(format!(
        "{concat_inputs}concat=n={}:v=1:a={}{concat_outputs}",
        clips.len(),
        if has_audio { 1 } else { 0 }
    ));

    args.push("-filter_complex".into());
    args.push(filters.join(";"));
    args.push("-map".into());
    args.push("[outv]".into());
    if has_audio {
        args.push("-map".into());
        args.push("[outa]".into());
        args.extend(["-c:a".into(), "aac".into(), "-b:a".into(), "192k".into()]);
    } else {
        args.push("-an".into());
    }
    args.extend([
        "-c:v".into(),
        "libx264".into(),
        "-preset".into(),
        "veryfast".into(),
        "-crf".into(),
        "23".into(),
        "-movflags".into(),
        "+faststart".into(),
        output.to_string_lossy().into_owned(),
    ]);

    args
}

async fn probe_source(ffprobe_bin: &str, path: &Path) -> Result<SourceInfo, String> {
    let mut command = Command::new(ffprobe_bin);
    command.args([
        "-v",
        "error",
        "-show_streams",
        "-show_format",
        "-of",
        "json",
        &path.to_string_lossy(),
    ]);
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(target_os = "windows")]
    command.creation_flags(0x08000000);

    let output = command
        .output()
        .await
        .map_err(|error| format!("运行 ffprobe 失败: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "读取视频信息失败: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }

    let value: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("解析视频信息失败: {error}"))?;
    let streams = value
        .get("streams")
        .and_then(serde_json::Value::as_array)
        .cloned()
        .unwrap_or_default();
    let video = streams
        .iter()
        .find(|stream| stream.get("codec_type").and_then(|value| value.as_str()) == Some("video"));
    let has_audio = streams
        .iter()
        .any(|stream| stream.get("codec_type").and_then(|value| value.as_str()) == Some("audio"));
    let width = video
        .and_then(|stream| stream.get("width"))
        .and_then(|value| value.as_u64())
        .unwrap_or(0);
    let height = video
        .and_then(|stream| stream.get("height"))
        .and_then(|value| value.as_u64())
        .unwrap_or(0);
    let fps = video
        .and_then(|stream| stream.get("avg_frame_rate"))
        .and_then(|value| value.as_str())
        .map(parse_fraction)
        .filter(|value| *value > 0.0)
        .unwrap_or(30.0);

    if width == 0 || height == 0 {
        return Err(format!("无法读取视频尺寸：{}", path.to_string_lossy()));
    }

    Ok(SourceInfo {
        width,
        height,
        fps,
        has_audio,
    })
}

fn parse_fraction(value: &str) -> f64 {
    if let Some((numerator, denominator)) = value.split_once('/') {
        let numerator = numerator.parse::<f64>().unwrap_or(0.0);
        let denominator = denominator.parse::<f64>().unwrap_or(0.0);
        if denominator == 0.0 {
            return 0.0;
        }
        return numerator / denominator;
    }
    value.parse::<f64>().unwrap_or(0.0)
}

fn format_fps(fps: f64) -> String {
    let value = format!("{fps:.6}");
    value
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::{build_output_path, format_fps, parse_fraction, paths_equal, resolve_output_path};
    use std::path::Path;

    #[test]
    fn parses_frame_rate_fraction() {
        assert!((parse_fraction("30000/1001") - 29.970).abs() < 0.001);
        assert_eq!(parse_fraction("25/1"), 25.0);
        assert_eq!(parse_fraction("0/0"), 0.0);
    }

    #[test]
    fn formats_fps_without_trailing_zeroes() {
        assert_eq!(format_fps(30.0), "30");
        assert_eq!(format_fps(29.97), "29.97");
    }

    #[test]
    fn output_path_keeps_the_source_stem() {
        let path = build_output_path(Path::new("C:/tmp/koru-editor-output-test.mp4"))
            .expect("build output");
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        assert!(name.contains("剪辑"));
    }

    #[test]
    fn custom_output_path_forces_mp4_extension() {
        let directory = std::env::temp_dir();
        let output = directory.join("custom-name");
        let path = resolve_output_path(Some(&output.to_string_lossy()), Path::new("src.mp4"))
            .expect("resolve output");
        assert_eq!(path.extension().and_then(|ext| ext.to_str()), Some("mp4"));
    }

    #[test]
    fn empty_output_path_falls_back_to_generated_name() {
        let path =
            resolve_output_path(Some("   "), Path::new("C:/tmp/src.mp4")).expect("resolve output");
        assert_eq!(
            path,
            build_output_path(Path::new("C:/tmp/src.mp4")).unwrap()
        );
    }

    #[test]
    fn detects_identical_paths() {
        assert!(paths_equal(
            Path::new("C:/tmp/koru-same.mp4"),
            Path::new("C:/tmp/koru-same.mp4")
        ));
        assert!(!paths_equal(
            Path::new("C:/tmp/a.mp4"),
            Path::new("C:/tmp/b.mp4")
        ));
    }
}

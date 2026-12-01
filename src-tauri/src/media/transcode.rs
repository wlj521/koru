//! 右键菜单里的「转换为 MP4 / 提取音频(MP3)」功能。
//!
//! 输入是一条已完成的下载记录对应的本地文件，输出写到源文件同目录，
//! 并作为一条新的「已完成」下载记录插入 tasks 表。进度/结果通过事件回传前端弹窗，
//! 不做单独持久化。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tauri::Emitter;
use tokio::io::AsyncReadExt;
use tokio::process::Command;

use crate::media::ffmpeg::ffprobe_path_from;
use crate::task::store::NewTask;
use crate::utils::mutex::SafeLock;
use crate::utils::path::task_file_path;
use crate::AppState;

/// 进行中转码任务的取消标志表：job_id -> cancel flag
pub(crate) type MediaJobs = Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>;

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
}

/// 对某条下载记录执行格式转换或音频提取。立即返回，进度与结果通过
/// `media-tool-progress` / `media-tool-done` 事件回传。
#[tauri::command]
pub(crate) async fn run_task_transcode(
    task_id: i64,
    mode: String,
    job_id: String,
    state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    if mode != "convert" && mode != "extract_audio" {
        return Err(format!("unknown transcode mode: {mode}"));
    }

    let task = state
        .store
        .safe_lock()
        .get_task(task_id)?
        .ok_or_else(|| format!("task {task_id} not found"))?;
    let input = task_file_path(&task);

    let ffmpeg_bin = state.ffmpeg.binary().to_string();
    let store = state.store.clone();
    let jobs = state.media_jobs.clone();

    let cancel = Arc::new(AtomicBool::new(false));
    jobs.safe_lock().insert(job_id.clone(), Arc::clone(&cancel));

    // 转码产物同样要进 /serve 白名单，否则「提取音频 / 转换为 MP4」出来的记录
    // 在本次运行里一播放就是 403：任务状态是已完成、文件也在，但白名单里没有它。
    // （重启后启动流程会按 task_file_path 重建白名单，所以症状看起来像"重启就好了"。）
    let serve_state = state.inner().clone();

    tauri::async_runtime::spawn(async move {
        let result = transcode_job(
            &ffmpeg_bin,
            &input,
            &mode,
            &job_id,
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
            },
            Ok(output) => {
                let record = insert_completed_record(&store, &output);
                match record {
                    Ok(id) => {
                        serve_state.allow_servable(&output);
                        let _ = app.emit("tasks-changed", ());
                        DonePayload {
                            job_id: job_id.clone(),
                            ok: true,
                            cancelled: false,
                            error: None,
                            task_id: Some(id),
                        }
                    }
                    Err(e) => DonePayload {
                        job_id: job_id.clone(),
                        ok: false,
                        cancelled: false,
                        error: Some(e),
                        task_id: None,
                    },
                }
            }
            Err(e) => DonePayload {
                job_id: job_id.clone(),
                ok: false,
                cancelled: false,
                error: Some(e),
                task_id: None,
            },
        };

        let _ = app.emit("media-tool-done", payload);
    });

    Ok(())
}

/// 取消一个进行中的转码任务。
#[tauri::command]
pub(crate) async fn cancel_task_transcode(
    job_id: String,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    if let Some(flag) = state.media_jobs.safe_lock().get(&job_id) {
        flag.store(true, Ordering::SeqCst);
    }
    Ok(())
}

/// 执行实际的 ffmpeg 转码，返回输出文件路径。
async fn transcode_job(
    ffmpeg_bin: &str,
    input: &Path,
    mode: &str,
    job_id: &str,
    cancel: Arc<AtomicBool>,
    app: &tauri::AppHandle,
) -> Result<PathBuf, String> {
    if !input.exists() {
        return Err(format!("文件不存在：{}", input.to_string_lossy()));
    }

    let (duration, has_audio) = probe(ffmpeg_bin, input).await;
    if mode == "extract_audio" && !has_audio {
        return Err("输入文件没有音频流，无法提取音频".into());
    }

    let output = build_output_path(input, mode)?;
    let args = build_args(input, &output, mode);

    let job_id = job_id.to_string();
    let app_cb = app.clone();
    let ff = run_ffmpeg(
        ffmpeg_bin,
        &args,
        duration,
        Arc::clone(&cancel),
        move |progress| {
            let _ = app_cb.emit(
                "media-tool-progress",
                ProgressPayload {
                    job_id: job_id.clone(),
                    progress,
                },
            );
        },
    )
    .await;

    // 取消或失败都可能留下半成品文件，清理掉。
    if cancel.load(Ordering::SeqCst) {
        let _ = std::fs::remove_file(&output);
        return Ok(output); // 外层按 cancelled 处理，不会使用该路径
    }
    if let Err(e) = ff {
        let _ = std::fs::remove_file(&output);
        return Err(e);
    }

    Ok(output)
}

/// 把转码产物作为一条「已完成」下载记录写入 tasks 表。
fn insert_completed_record(
    store: &Arc<Mutex<crate::task::store::TaskStore>>,
    output: &Path,
) -> Result<i64, String> {
    let filename = output
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "output".into());
    let save_path = output
        .parent()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| ".".into());
    let size = output.metadata().map(|m| m.len()).unwrap_or(0);
    let ext = output
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let mime = match ext.as_str() {
        "mp4" => "video/mp4",
        "mp3" => "audio/mpeg",
        _ => "application/octet-stream",
    };
    let url = output.to_string_lossy().into_owned();

    let new = NewTask {
        url: &url,
        filename: &filename,
        save_path: &save_path,
        total_size: size,
        segments: 1,
        mime_type: Some(mime),
        platform: Some("generic"),
        audio_url: None,
        referer: None,
        request_headers: None,
        audio_request_headers: None,
        format_selector: None,
        subtitle_urls: None,
        subtitle_langs: None,
    };

    let id = {
        let store = store.safe_lock();
        let id = store.insert_task(&new)?;
        // 转码产物是合成任务，没有真正的下载阶段；但 mark_completed 现在带
        // `AND status='downloading'` 的 CAS，先显式进入 downloading 才能收尾。
        store.mark_downloading(id)?;
        store.mark_completed(id, size)?;
        id
    };
    Ok(id)
}

/// 输出到源文件同目录，重名则追加 ` (n)`。
fn build_output_path(input: &Path, mode: &str) -> Result<PathBuf, String> {
    let dir = input.parent().unwrap_or_else(|| Path::new("."));
    let stem = input
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "output".into());
    let ext = if mode == "extract_audio" {
        "mp3"
    } else {
        "mp4"
    };

    let mut candidate = dir.join(format!("{stem}.{ext}"));
    let mut n = 1;
    while candidate.exists() {
        candidate = dir.join(format!("{stem} ({n}).{ext}"));
        n += 1;
    }
    Ok(candidate)
}

fn build_args(input: &Path, output: &Path, mode: &str) -> Vec<String> {
    let mut args: Vec<String> = vec![
        "-y".into(),
        "-hide_banner".into(),
        "-stats_period".into(),
        "0.5".into(),
        "-i".into(),
        input.to_string_lossy().into_owned(),
    ];

    if mode == "extract_audio" {
        args.extend([
            "-vn".into(),
            "-map".into(),
            "0:a:0?".into(),
            "-c:a".into(),
            "libmp3lame".into(),
            "-b:a".into(),
            "192k".into(),
        ]);
    } else {
        // convert → mp4，容器转换，直接流拷贝
        args.extend(["-map".into(), "0".into(), "-c".into(), "copy".into()]);
    }

    args.push(output.to_string_lossy().into_owned());
    args
}

fn new_command(bin: &str) -> Command {
    #[cfg(target_os = "windows")]
    let mut cmd = Command::new(bin);
    #[cfg(not(target_os = "windows"))]
    let cmd = Command::new(bin);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    cmd
}

/// 用 ffprobe 取时长并判断是否含音轨。任一失败都退化为 (None, true)，
/// 让后续 ffmpeg 自行报错。
async fn probe(ffmpeg_bin: &str, input: &Path) -> (Option<f64>, bool) {
    let ffprobe_bin = ffprobe_path_from(ffmpeg_bin);
    let mut cmd = Command::new(&ffprobe_bin);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(0x08000000);
    let output = cmd
        .args([
            "-v",
            "quiet",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
            &input.to_string_lossy(),
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .await;

    let Ok(output) = output else {
        return (None, true);
    };
    let Ok(parsed) = serde_json::from_slice::<serde_json::Value>(&output.stdout) else {
        return (None, true);
    };

    let duration = parsed["format"]["duration"]
        .as_str()
        .and_then(|s| s.parse::<f64>().ok());
    let has_audio = parsed["streams"]
        .as_array()
        .map(|streams| {
            streams
                .iter()
                .any(|s| s["codec_type"].as_str() == Some("audio"))
        })
        .unwrap_or(true);

    (duration, has_audio)
}

/// 运行 ffmpeg 并从 stderr 解析进度；支持取消（杀进程）。
pub(crate) async fn run_ffmpeg<F>(
    bin: &str,
    args: &[String],
    total_duration: Option<f64>,
    cancel: Arc<AtomicBool>,
    on_progress: F,
) -> Result<(), String>
where
    F: Fn(f64),
{
    let mut child = new_command(bin)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("ffmpeg exec: {e}"))?;

    let mut stderr = child.stderr.take().ok_or("failed to capture stderr")?;
    let mut known_duration = total_duration;
    let mut stderr_lines: Vec<String> = Vec::new();
    const MAX_STDERR_LINES: usize = 5;

    let mut buf = Vec::with_capacity(4096);
    let mut tmp = [0u8; 4096];
    loop {
        // 取消检查与 stderr 读取放在同一个 select 里：
        // 之前的写法是另起一个永不退出的轮询任务，进程正常结束后它还在每 500ms
        // 空转，而且只能按 pid 杀（pid 被复用时可能误伤别的进程）。
        // 这里直接用子进程句柄 kill，任务随循环结束一起收敛。
        let cancel_check = tokio::time::sleep(std::time::Duration::from_millis(200));
        let n = tokio::select! {
            biased;
            _ = cancel_check => {
                if cancel.load(Ordering::SeqCst) {
                    let _ = child.start_kill();
                    let _ = child.wait().await;
                    return Ok(());
                }
                continue;
            }
            result = stderr.read(&mut tmp) => match result {
                Ok(0) => break,
                Ok(n) => n,
                Err(_) => break,
            },
        };
        buf.extend_from_slice(&tmp[..n]);

        while let Some(pos) = buf.iter().position(|&b| b == b'\r' || b == b'\n') {
            let line_bytes: Vec<u8> = buf.drain(..=pos).collect();
            let line: String = line_bytes
                .iter()
                .filter(|&&b| b >= 0x20 || b == b'\t')
                .map(|&b| b as char)
                .collect();
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }

            if !trimmed.contains("time=") {
                if stderr_lines.len() >= MAX_STDERR_LINES {
                    stderr_lines.remove(0);
                }
                stderr_lines.push(trimmed.to_string());
            }

            if known_duration.is_none() {
                if let Some(dur) = parse_duration_line(trimmed) {
                    known_duration = Some(dur);
                }
            }

            if let Some(time_pos) = trimmed.find("time=") {
                let time_part = &trimmed[time_pos + 5..];
                let time_str = time_part.split_whitespace().next().unwrap_or("");
                if let Some(current) = parse_ffmpeg_time(time_str) {
                    if let Some(total) = known_duration {
                        if total > 0.0 {
                            on_progress((current / total * 100.0).min(99.0));
                        }
                    }
                }
            }
        }

        if buf.len() > 65536 {
            buf.clear();
        }
    }

    let status = child
        .wait()
        .await
        .map_err(|e| format!("ffmpeg wait: {e}"))?;

    // 取消导致的失败不当作错误上抛（外层按 cancelled 处理）。
    if cancel.load(Ordering::SeqCst) {
        return Ok(());
    }

    if !status.success() {
        let detail = if stderr_lines.is_empty() {
            String::new()
        } else {
            format!("\n{}", stderr_lines.join("\n"))
        };
        return Err(format!(
            "ffmpeg failed (exit {:?}){}",
            status.code(),
            detail
        ));
    }
    Ok(())
}

fn parse_ffmpeg_time(time: &str) -> Option<f64> {
    let parts: Vec<&str> = time.split(':').collect();
    if parts.len() == 3 {
        let h: f64 = parts[0].parse().ok()?;
        let m: f64 = parts[1].parse().ok()?;
        let s: f64 = parts[2].parse().ok()?;
        Some(h * 3600.0 + m * 60.0 + s)
    } else {
        None
    }
}

/// 从 ffmpeg stderr 头部的 "Duration: HH:MM:SS.ss" 解析总时长。
fn parse_duration_line(line: &str) -> Option<f64> {
    let pos = line.find("Duration:")?;
    let rest = &line[pos + 9..];
    let time_str = rest.split_whitespace().next()?.trim_end_matches(',');
    parse_ffmpeg_time(time_str)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;
    use std::sync::Arc;

    fn ffmpeg_bin() -> Option<String> {
        // 用仓库里捆绑的 ffmpeg，没有就跳过（CI 上未必存在）
        let candidate = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("ffmpeg")
            .join("ffmpeg.exe");
        candidate
            .is_file()
            .then(|| candidate.to_string_lossy().into_owned())
    }

    /// 取消必须真的杀掉 ffmpeg 并让函数返回，而不是留下一个还在跑的子进程。
    #[tokio::test]
    async fn cancel_kills_the_ffmpeg_child() {
        let Some(bin) = ffmpeg_bin() else { return };

        let dir = std::env::temp_dir().join(format!("koru-tc-{}", uuid::Uuid::new_v4()));
        tokio::fs::create_dir_all(&dir).await.unwrap();
        let output = dir.join("out.mp3");

        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_for_task = Arc::clone(&cancel);
        let bin_for_task = bin.clone();
        let output_for_task = output.clone();

        let handle = tokio::spawn(async move {
            // `-re` 让 ffmpeg 按真实速率读输入：60 秒音频必然要跑满 60 秒，
            // 这样"提前返回"才是有意义的证据（不加 -re 时编码几百毫秒就完了，
            // 无论取不取消都会立刻返回，测不出问题）。
            let args: Vec<String> = [
                "-hide_banner",
                "-re",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:duration=60",
                "-c:a",
                "libmp3lame",
                "-q:a",
                "2",
                output_for_task.to_str().unwrap(),
            ]
            .iter()
            .map(|s| s.to_string())
            .collect();
            run_ffmpeg(&bin_for_task, &args, None, cancel_for_task, |_| {}).await
        });

        // 给它一点时间真正启动 ffmpeg
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
        let started = std::time::Instant::now();
        cancel.store(true, Ordering::SeqCst);

        // 不取消的话这里要等满 60 秒，所以 8 秒超时足以区分两种情况
        let result = tokio::time::timeout(std::time::Duration::from_secs(8), handle)
            .await
            .expect("取消后应在 8 秒内返回——超时说明 ffmpeg 没被杀掉，跑满了 60 秒")
            .expect("任务不应 panic");
        assert!(result.is_ok(), "取消属于正常终止，不应报错");

        let elapsed = started.elapsed();
        assert!(
            elapsed < std::time::Duration::from_secs(3),
            "取消应在数秒内终止 ffmpeg，实际耗时 {elapsed:?}——说明进程跑完了才返回"
        );

        let _ = tokio::fs::remove_dir_all(&dir).await;
    }
}

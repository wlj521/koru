use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::Command;
#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use crate::download::engine::resolve_output_file_size;
use crate::download::types::*;
use crate::task::store::TaskRow;
use crate::utils::mutex::SafeLock;
use crate::utils::proxy::configured_proxy_url;
use crate::AppState;

/// 判断任务是否为 m3u8/HLS 流。
/// 优先查 URL 后缀，其次查之前 HEAD 请求记录的 Content-Type。
pub(crate) fn is_hls_task(task: &TaskRow) -> bool {
    let url = task.url.to_ascii_lowercase();
    if url.contains(".m3u8") || url.contains("/m3u8/") {
        return true;
    }
    task.mime_type
        .as_deref()
        .is_some_and(|m| m.to_ascii_lowercase().contains("mpegurl"))
}

/// 查找 yt-dlp 可执行文件位置
fn find_yt_dlp_binary() -> Option<String> {
    let mut candidates = vec![
        PathBuf::from("yt-dlp"),
        PathBuf::from("yt-dlp.exe"),
        PathBuf::from("yt-dlp/yt-dlp.exe"),
        PathBuf::from("../yt-dlp/yt-dlp.exe"),
        PathBuf::from("ffmpeg/yt-dlp.exe"),
        PathBuf::from("../ffmpeg/yt-dlp.exe"),
        PathBuf::from("_up_/ffmpeg/yt-dlp.exe"),
    ];

    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        let local_app_data = PathBuf::from(local_app_data);
        let vt = local_app_data.join("Koru");
        candidates.push(vt.join("yt-dlp.exe"));
        candidates.push(vt.join("ffmpeg").join("yt-dlp.exe"));
        candidates.push(vt.join("_up_").join("ffmpeg").join("yt-dlp.exe"));
        candidates.push(
            local_app_data
                .join("Microsoft")
                .join("WinGet")
                .join("Links")
                .join("yt-dlp.exe"),
        );
    }

    if let Ok(current_exe) = std::env::current_exe() {
        for ancestor in current_exe.ancestors().take(8) {
            candidates.push(ancestor.join("yt-dlp.exe"));
            candidates.push(ancestor.join("ffmpeg").join("yt-dlp.exe"));
            candidates.push(ancestor.join("_up_").join("ffmpeg").join("yt-dlp.exe"));
        }
    }

    candidates
        .into_iter()
        .find(|name| yt_dlp_binary_is_usable(name))
        .map(|path| path.to_string_lossy().to_string())
}

fn yt_dlp_binary_is_usable(path: &Path) -> bool {
    let mut cmd = Command::new(path);
    cmd.arg("--version");
    #[cfg(target_os = "windows")]
    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    cmd.output()
        .is_ok_and(|output| output.status.success())
}

/// 按 `\r` 或 `\n` 分割的行读取器（yt-dlp 进度用 `\r` 覆写同一行）
struct CarriageReturnReader<R> {
    inner: BufReader<R>,
    buf: Vec<u8>,
}

impl<R: Read> CarriageReturnReader<R> {
    fn new(reader: R) -> Self {
        Self {
            inner: BufReader::new(reader),
            buf: Vec::with_capacity(4096),
        }
    }

    fn read_line_crlf(&mut self) -> std::io::Result<usize> {
        self.buf.clear();
        let mut byte = [0u8; 1];
        loop {
            match self.inner.read(&mut byte) {
                Ok(0) => {
                    if self.buf.is_empty() {
                        return Ok(0);
                    }
                    return Ok(self.buf.len());
                }
                Ok(_) => {
                    if byte[0] == b'\r' || byte[0] == b'\n' {
                        return Ok(self.buf.len());
                    }
                    self.buf.push(byte[0]);
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            }
        }
    }
}

/// 解析 yt-dlp 大小字符串（如 `300.00MiB`, `1.5GiB`）为字节数
fn parse_yt_dlp_size(s: &str) -> Option<u64> {
    let s = s.trim();
    let (num_str, unit) = if let Some(pos) = s.find(|c: char| c.is_alphabetic()) {
        (&s[..pos], &s[pos..])
    } else {
        (s, "")
    };
    let num: f64 = num_str.parse().ok()?;
    let multiplier = match unit {
        "B" => 1.0,
        "KiB" | "KB" => 1024.0,
        "MiB" | "MB" => 1024.0 * 1024.0,
        "GiB" | "GB" => 1024.0 * 1024.0 * 1024.0,
        "TiB" | "TB" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
        _ => 1.0,
    };
    Some((num * multiplier) as u64)
}

pub(crate) async fn download_hls_with_ytdlp(
    state: &AppState,
    task: &TaskRow,
    destination: &Path,
    cancel: Arc<AtomicBool>,
) -> Result<DownloadResult, String> {
    let yt_dlp = find_yt_dlp_binary().ok_or_else(|| {
        "yt-dlp not found; install yt-dlp or put yt-dlp.exe next to the app".to_string()
    })?;

    if let Some(parent) = destination.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("create download directory: {e}"))?;
    }
    if tokio::fs::metadata(destination).await.is_ok() {
        tokio::fs::remove_file(destination)
            .await
            .map_err(|e| format!("replace existing output: {e}"))?;
    }

    let mut cmd = Command::new(&yt_dlp);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    cmd.env("PYTHONUNBUFFERED", "1");

    cmd.arg("--no-playlist")
        .arg("--no-warnings")
        .arg("--newline")
        .arg("--concurrent-fragments")
        .arg("12")
        .arg("--retries")
        .arg("10")
        .arg("--fragment-retries")
        .arg("10")
        .arg("--ffmpeg-location")
        .arg(state.ffmpeg.binary())
        .arg("--merge-output-format")
        .arg("mp4")
        .arg("-o")
        .arg(destination)
        .arg(&task.url);

    if let Some(proxy) = configured_proxy_url() {
        cmd.arg("--proxy").arg(proxy);
    }
    if let Some(referer) = task.referer.as_deref().filter(|v| !v.trim().is_empty()) {
        cmd.arg("--referer").arg(referer);
    }

    let mut child = cmd
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("start yt-dlp: {e}"))?;

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    let task_id = task.id;
    let state_clone = state.clone();

    // stderr 线程：只做日志输出
    let stderr_thread = stderr.map(|stderr| {
        std::thread::spawn(move || {
            let reader = BufReader::new(stderr);
            for line in reader.lines() {
                match line {
                    Ok(line) => {
                        eprintln!("{}", line);
                    }
                    Err(_) => break,
                }
            }
        })
    });

    // stdout 线程：解析进度
    let progress_thread = stdout.map(|stdout| {
        std::thread::spawn(move || {
            let mut reader = CarriageReturnReader::new(stdout);
            let mut total_bytes: u64 = 0;
            let mut downloaded_bytes: u64 = 0;
            let mut last_update = std::time::Instant::now();

            loop {
                match reader.read_line_crlf() {
                    Ok(0) => break,
                    Err(_) => break,
                    Ok(_) => {
                        let line = String::from_utf8_lossy(&reader.buf);
                        let trimmed = line.trim();

                        // [download]  45.3% of ~300.00MiB at 5.00MiB/s ETA 01:00
                        if trimmed.starts_with("[download]")
                            && trimmed.contains('%')
                            && trimmed.contains(" of ")
                        {
                            let after_prefix = &trimmed["[download]".len()..];
                            let pct_part = after_prefix.trim_start();
                            let pct_str = match pct_part.split('%').next() {
                                Some(s) => s.trim(),
                                None => continue,
                            };
                            let percent: f64 = match pct_str.parse() {
                                Ok(p) => p,
                                Err(_) => continue,
                            };

                            let after_pct = match pct_part.find('%') {
                                Some(pos) => &pct_part[pos + 1..],
                                None => continue,
                            };
                            let size_start = match after_pct.find(" of ") {
                                Some(pos) => pos + " of ".len(),
                                None => continue,
                            };
                            let size_str = after_pct[size_start..]
                                .split_whitespace()
                                .next()
                                .unwrap_or("")
                                .trim_start_matches('~');
                            if let Some(total) = parse_yt_dlp_size(size_str) {
                                total_bytes = total;
                                downloaded_bytes = (percent / 100.0 * total as f64) as u64;
                            }

                            if last_update.elapsed() >= Duration::from_millis(350) {
                                let _ = state_clone
                                    .store
                                    .safe_lock()
                                    .update_progress(task_id, downloaded_bytes);
                                if total_bytes > 0 {
                                    let _ = state_clone
                                        .store
                                        .safe_lock()
                                        .update_total_size(task_id, total_bytes);
                                }
                                state_clone.task_progress.safe_lock().insert(
                                    task_id,
                                    DownloadProgress {
                                        total_bytes,
                                        downloaded_bytes,
                                        percent,
                                        phase: "downloading".to_string(),
                                        message: format!("{:.1}%", percent),
                                        ..Default::default()
                                    },
                                );
                                last_update = std::time::Instant::now();
                            }
                        }

                        // [Merger] / [ffmpeg] — 合并阶段
                        if trimmed.starts_with("[Merger]") || trimmed.starts_with("[ffmpeg]") {
                            state_clone.task_progress.safe_lock().insert(
                                task_id,
                                DownloadProgress {
                                    total_bytes,
                                    downloaded_bytes,
                                    percent: 100.0,
                                    phase: "merging".to_string(),
                                    message: "正在合并...".to_string(),
                                    ..Default::default()
                                },
                            );
                        }
                    }
                }
            }
        })
    });

    // 主循环：轮询子进程状态 + 检测取消
    loop {
        if cancel.load(Ordering::SeqCst) {
            let _ = child.kill();
            return Ok(DownloadResult::Paused);
        }
        match child
            .try_wait()
            .map_err(|e| format!("wait yt-dlp: {e}"))?
        {
            Some(status) => {
                if let Some(handle) = progress_thread {
                    let _ = handle.join();
                }
                if !status.success() {
                    // 收集 stderr 日志
                    let err_msg = stderr_thread
                        .map(|h| h.join().ok())
                        .flatten()
                        .map(|_| String::new())
                        .unwrap_or_default();
                    return Err(format!(
                        "yt-dlp failed with exit code {:?}: {}",
                        status.code(),
                        if err_msg.is_empty() {
                            "unknown error"
                        } else {
                            &err_msg
                        }
                    ));
                }
                break;
            }
            None => {
                tokio::time::sleep(Duration::from_millis(250)).await;
            }
        }
    }

    if let Some(handle) = stderr_thread {
        let _ = handle.join();
    }

    let (final_size, _actual_path) = resolve_output_file_size(destination)
        .await
        .map_err(|e| format!("read yt-dlp output file: {e}"))?;

    state
        .store
        .safe_lock()
        .update_progress(task.id, final_size)?;

    Ok(DownloadResult::Completed(final_size))
}

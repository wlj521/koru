use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Read};
#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::utils::mutex::SafeLock;

use crate::download::engine::resolve_output_file_size;
use crate::download::types::*;
use crate::task::store::TaskRow;
use crate::utils::path::platform_binary_name;
use crate::utils::proxy::usable_proxy_url;
use crate::utils::url::is_youtube_page_url;
use crate::AppState;

/// yt-dlp 进度解析结果
enum YtDlpProgressLine {
    /// `[download] Destination: <file>` — 开始下载某个轨道
    Destination(String),
    /// `[download] 12.3% of ~300.00MiB at 5.00MiB/s` — 某个轨道的进度
    DownloadProgress { total: u64, downloaded: u64 },
    /// `[Merger] Merging formats ...` — 开始合并
    Merging,
    /// `[ExtractAudio]` 或其他后处理步骤
    PostProcessing,
}

/// 解析 yt-dlp stderr 输出行
fn parse_yt_dlp_line(line: &str) -> Option<YtDlpProgressLine> {
    let line = line.trim();

    // [Merger] Merging formats into "output.mp4"
    if line.starts_with("[Merger]") || line.starts_with("[ffmpeg]") {
        return Some(YtDlpProgressLine::Merging);
    }

    // [ExtractAudio] Destination: file.mp3 或其他后处理
    if line.starts_with("[ExtractAudio]") || line.starts_with("[MoveFiles]") {
        return Some(YtDlpProgressLine::PostProcessing);
    }

    // [download] Destination: video.f137.mp4
    if let Some(rest) = line
        .strip_prefix("[download]")
        .and_then(|s| s.strip_prefix(" Destination:"))
    {
        return Some(YtDlpProgressLine::Destination(rest.trim().to_string()));
    }

    // [download]  12.3% of ~300.00MiB at 5.00MiB/s ETA 01:00
    if line.starts_with("[download]") && line.contains('%') && line.contains(" of ") {
        let after_prefix = &line["[download]".len()..];
        let pct_part = after_prefix.trim_start();
        let pct_str = pct_part.split('%').next()?.trim();
        let percent: f64 = pct_str.parse().ok()?;

        let after_pct = &pct_part[pct_part.find('%')? + 1..];
        let size_start = after_pct.find(" of ")? + " of ".len();
        let size_str = after_pct[size_start..]
            .split_whitespace()
            .next()?
            .trim_start_matches('~');
        let total = parse_yt_dlp_size(size_str)?;
        let downloaded = (percent / 100.0 * total as f64) as u64;

        return Some(YtDlpProgressLine::DownloadProgress { total, downloaded });
    }

    None
}

/// 按 `\r` 或 `\n` 分割的行读取器（yt-dlp 进度用 `\r` 覆写同一行）
struct CarriageReturnReader<R> {
    inner: BufReader<R>,
    buf: Vec<u8>,
}

impl<R: std::io::Read> CarriageReturnReader<R> {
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

/// 解析 yt-dlp 大小字符串（如 `300.00MiB`, `1.5GiB`, `50.00KiB`）为字节数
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

fn youtube_page_url_for_task(task: &TaskRow) -> Option<String> {
    [
        task.url.as_str(),
        task.referer.as_deref().unwrap_or_default(),
    ]
    .into_iter()
    .find(|value| is_youtube_page_url(value))
    .map(str::to_string)
}

fn find_yt_dlp_binary() -> Option<String> {
    // 探测要逐个候选跑 --version（PyInstaller 包启动就要几百 ms），原先每个任务
    // 都重跑一遍。只缓存"找到了"的结果：装完 yt-dlp 后无需重启也能被探测到。
    static CACHE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    if let Some(cached) = CACHE.get() {
        return Some(cached.clone());
    }
    let found = probe_yt_dlp_binary()?;
    let _ = CACHE.set(found.clone());
    Some(found)
}

fn probe_yt_dlp_binary() -> Option<String> {
    let tool_name = platform_binary_name("yt-dlp");
    let mut candidates = vec![
        PathBuf::from("yt-dlp"),
        PathBuf::from("yt-dlp.exe"),
        PathBuf::from("yt-dlp_macos"),
        PathBuf::from("yt-dlp_linux"),
        PathBuf::from("yt-dlp_linux_aarch64"),
        PathBuf::from(&tool_name),
        PathBuf::from("ffmpeg").join(&tool_name),
        PathBuf::from("resources").join("ffmpeg").join(&tool_name),
        PathBuf::from("yt-dlp/yt-dlp.exe"),
        PathBuf::from("../yt-dlp/yt-dlp.exe"),
        PathBuf::from("ffmpeg/yt-dlp.exe"),
        PathBuf::from("../ffmpeg/yt-dlp.exe"),
        PathBuf::from("_up_/ffmpeg/yt-dlp.exe"),
    ];

    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        let local_app_data = PathBuf::from(local_app_data);
        let vt = local_app_data.join("Koru");
        candidates.push(vt.join(&tool_name));
        candidates.push(vt.join("ffmpeg").join(&tool_name));
        candidates.push(vt.join("_up_").join("ffmpeg").join(&tool_name));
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
            candidates.push(ancestor.join(&tool_name));
            candidates.push(ancestor.join("ffmpeg").join(&tool_name));
            candidates.push(ancestor.join("resources").join("ffmpeg").join(&tool_name));
            candidates.push(ancestor.join("yt-dlp.exe"));
            candidates.push(ancestor.join("ffmpeg").join("yt-dlp.exe"));
            candidates.push(ancestor.join("_up_").join("ffmpeg").join("yt-dlp.exe"));

            #[cfg(target_os = "macos")]
            {
                candidates.push(ancestor.join("Resources").join(&tool_name));
                candidates.push(ancestor.join("Resources").join("ffmpeg").join(&tool_name));
            }

            #[cfg(all(unix, not(target_os = "macos")))]
            {
                candidates.push(
                    ancestor
                        .join("lib")
                        .join("Koru")
                        .join("ffmpeg")
                        .join(&tool_name),
                );
                candidates.push(
                    ancestor
                        .join("lib")
                        .join("koru")
                        .join("ffmpeg")
                        .join(&tool_name),
                );
            }
        }
    }

    if let Ok(home) = std::env::var("HOME") {
        let base = PathBuf::from(home);
        candidates.push(base.join(".local").join("bin").join(&tool_name));
        candidates.push(base.join("bin").join(&tool_name));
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
    cmd.output().is_ok_and(|output| output.status.success())
}

fn append_yt_dlp_std_headers_std(command: &mut std::process::Command, headers: Option<&str>) {
    let Some(headers) =
        headers.and_then(|value| serde_json::from_str::<HashMap<String, String>>(value).ok())
    else {
        return;
    };

    for (name, value) in headers {
        let lower = name.to_ascii_lowercase();
        if !matches!(
            lower.as_str(),
            "accept-language"
                | "cookie"
                | "user-agent"
                | "x-goog-visitor-id"
                | "x-youtube-client-name"
                | "x-youtube-client-version"
        ) {
            continue;
        }
        let value = value.replace(['\r', '\n'], " ").trim().to_string();
        if value.is_empty() {
            continue;
        }
        command.arg("--add-header").arg(format!("{lower}: {value}"));
    }
}

/// 代理在就用，代理配了但连不上(或压根没配)时显式传空串强制直连——
/// yt-dlp 自己会读残留的 HTTP(S)_PROXY，不覆盖掉它只会 connection refused。
fn append_proxy_arg(command: &mut std::process::Command) {
    command
        .arg("--proxy")
        .arg(usable_proxy_url().unwrap_or_default());
}

pub(crate) async fn download_youtube_with_yt_dlp(
    state: &AppState,
    task: &TaskRow,
    destination: &Path,
    cancel: Arc<AtomicBool>,
) -> Result<DownloadResult, String> {
    let page_url = youtube_page_url_for_task(task).ok_or_else(|| {
        "YouTube page URL is missing; refresh the video page and start the download again"
            .to_string()
    })?;
    let yt_dlp = find_yt_dlp_binary().ok_or_else(|| {
        format!(
            "yt-dlp not found; install yt-dlp or put {} next to the app",
            platform_binary_name("yt-dlp")
        )
    })?;

    if let Some(parent) = destination.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("create download directory: {e}"))?;
    }
    // yt-dlp 自己不会预先检查磁盘；已知大小（扩展带来的 contentLength）时先挡一道。
    if task.total_size > 0 {
        crate::utils::path::ensure_free_space(destination, task.total_size)?;
    }
    if tokio::fs::metadata(destination).await.is_ok() {
        tokio::fs::remove_file(destination)
            .await
            .map_err(|e| format!("replace existing output: {e}"))?;
    }

    // 从 destination 扩展名判断模式：.mp3 => 纯音频提取(音频选项)，否则视频。
    let output_ext = destination
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("mp4")
        .to_ascii_lowercase();
    let audio_only = output_ext == "mp3";

    let format_selector = if audio_only {
        "ba/b"
    } else {
        task.format_selector
            .as_deref()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or("bv*+ba/b")
    };

    // 使用 std::process::Command（确保 creation_flags 生效）
    let mut cmd = std::process::Command::new(&yt_dlp);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
                                    // 禁用 Python 缓冲，让 stderr 进度行实时输出
    cmd.env("PYTHONUNBUFFERED", "1");
    cmd.arg("--no-playlist")
        .arg("--no-warnings")
        .arg("--newline")
        .arg("--concurrent-fragments")
        .arg("8")
        .arg("--retries")
        .arg("10")
        .arg("--fragment-retries")
        .arg("10")
        .arg("--ffmpeg-location")
        .arg(state.ffmpeg.binary())
        .arg("-f")
        .arg(format_selector);
    if audio_only {
        // 音频选项：下载 bestaudio 并转码为 mp3(-x)。不能用 --merge-output-format
        // mp3——yt-dlp 只支持 avi/flv/mkv/mov/mp4/webm，传 mp3 会在参数解析阶段报错退出。
        cmd.arg("-x")
            .arg("--audio-format")
            .arg("mp3")
            .arg("--audio-quality")
            .arg("2");
    } else {
        // 从 destination 扩展名确定合并容器，确保与 filename 一致
        cmd.arg("--merge-output-format").arg(&output_ext);
    }
    cmd.arg("-o")
        .arg(destination)
        // 让 yt-dlp 在下载完成后打印最终落盘路径(扩展名可能被 yt-dlp 改变,如 .mp4 → .mkv),
        // 用以精确定位输出文件,替代不可靠的目录扫描启发式。
        // --print 会隐含 --quiet(压制进度行),必须紧跟 --no-quiet 恢复进度输出。
        .arg("--print")
        .arg("after_move:%(filepath)s")
        .arg("--no-quiet")
        .arg(&page_url);
    append_proxy_arg(&mut cmd);
    if let Some(referer) = task
        .referer
        .as_deref()
        .filter(|value| !value.trim().is_empty())
    {
        cmd.arg("--referer").arg(referer);
    }
    append_yt_dlp_std_headers_std(&mut cmd, task.request_headers.as_deref());

    // 仅当用户明确选择了字幕语言时才启用字幕下载
    let subtitle_langs_selected = task
        .subtitle_langs
        .as_ref()
        .is_some_and(|s| serde_json::from_str::<Vec<String>>(s).is_ok_and(|v| !v.is_empty()));
    if subtitle_langs_selected {
        cmd.arg("--write-subs")
            .arg("--write-auto-subs")
            .arg("--sub-format")
            .arg("srt/best")
            .arg("--convert-subs")
            .arg("srt");
        if let Some(langs_json) = &task.subtitle_langs {
            if let Ok(langs) = serde_json::from_str::<Vec<String>>(langs_json) {
                if !langs.is_empty() {
                    cmd.arg("--sub-langs").arg(langs.join(","));
                }
            }
        }
    }

    let mut child = cmd
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("start yt-dlp: {e}"))?;

    // 读取 yt-dlp stderr 实时解析进度（区分视频/音频/合并阶段）
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let stderr_thread = stderr.map(|stderr| {
        std::thread::spawn(move || {
            let reader = BufReader::new(stderr);
            for line in reader.lines() {
                match line {
                    Ok(line) => {
                        log::debug!("{line}");
                    }
                    Err(err) => {
                        log::warn!("stderr read error: {err}");
                        break;
                    }
                }
            }
        })
    });
    let task_id_for_thread = task.id;
    let state_for_thread = state.clone();
    let stderr_log = Arc::new(Mutex::new(String::new()));
    let stderr_log_clone = stderr_log.clone();
    // 捕获 yt-dlp --print after_move 输出的最终文件路径(精确,优先于启发式查找)
    let final_output: Arc<Mutex<Option<PathBuf>>> = Arc::new(Mutex::new(None));
    let final_output_clone = final_output.clone();
    let mut stdout_thread = stdout.map(|stdout| {
        std::thread::spawn(move || {
            let mut reader = CarriageReturnReader::new(stdout);
            // 0 = 尚未确定, 1 = 第一轨道, 2 = 第二轨道
            let mut track_index: u8 = 0;
            let mut is_audio_only = false;
            let mut video_total: u64 = 0;
            let mut video_downloaded: u64 = 0;
            let mut audio_total: u64 = 0;
            let mut audio_downloaded: u64 = 0;
            // --newline + --concurrent-fragments 下进度行可达每秒几十条，
            // 每行写两次 SQLite（还要抢全局 DB 锁）纯属写放大；500ms 合并一次。
            let mut last_db_write = std::time::Instant::now();

            loop {
                match reader.read_line_crlf() {
                    Ok(0) => break,
                    Err(_) => break,
                    Ok(_) => {
                        let line = String::from_utf8_lossy(&reader.buf).to_string();
                        let trimmed = line.trim();
                        // 捕获 yt-dlp --print after_move 的最终文件路径:
                        // 该行是纯路径(yt-dlp 所有进度行都以 '[' 开头),且看起来像绝对路径
                        if !trimmed.starts_with('[')
                            && !trimmed.is_empty()
                            && (trimmed.starts_with('\\')
                                || trimmed.starts_with('/')
                                || trimmed.len() > 1 && trimmed.as_bytes()[1] == b':')
                        {
                            let candidate = PathBuf::from(trimmed);
                            if candidate.is_file() {
                                *final_output_clone.safe_lock() = Some(candidate);
                            }
                        }
                        if trimmed.contains("ERROR") || trimmed.contains("error") {
                            stderr_log_clone.safe_lock().push_str(&line);
                            stderr_log_clone.safe_lock().push('\n');
                        }

                        match parse_yt_dlp_line(&line) {
                            Some(YtDlpProgressLine::Destination(filename)) => {
                                if track_index < 2 {
                                    track_index += 1;
                                }
                                // 检测纯音频下载：第一个文件是音频格式且只有一个轨道
                                if track_index == 1 {
                                    let lower = filename.to_lowercase();
                                    if lower.ends_with(".m4a")
                                        || lower.ends_with(".opus")
                                        || lower.ends_with(".mp3")
                                        || lower.ends_with(".wav")
                                        || lower.ends_with(".flac")
                                        || lower.ends_with(".aac")
                                        || lower.ends_with(".ogg")
                                    {
                                        is_audio_only = true;
                                    }
                                }
                            }
                            Some(YtDlpProgressLine::DownloadProgress {
                                total, downloaded, ..
                            }) => {
                                // --concurrent-fragments 8 导致多线程进度行交错，
                                // 晚到的行可能携带更小的百分比，所以只允许递增
                                if is_audio_only {
                                    // 纯音频：数据存入 audio 字段
                                    if audio_total == 0 {
                                        audio_total = total;
                                    }
                                    audio_downloaded = audio_downloaded.max(downloaded);
                                } else if track_index == 1 {
                                    if video_total == 0 {
                                        video_total = total;
                                    }
                                    video_downloaded = video_downloaded.max(downloaded);
                                } else if track_index >= 2 {
                                    if audio_total == 0 {
                                        audio_total = total;
                                    }
                                    audio_downloaded = audio_downloaded.max(downloaded);
                                }
                                // 更新 SQLite（总进度 = 视频 + 音频已下载）；按 500ms 节流，
                                // 内存里的 task_progress 仍然每行更新，进度窗不受影响。
                                let downloaded_all = video_downloaded + audio_downloaded;
                                let total_all = video_total + audio_total;
                                let now = std::time::Instant::now();
                                if now.duration_since(last_db_write)
                                    >= std::time::Duration::from_millis(500)
                                {
                                    last_db_write = now;
                                    let _ = state_for_thread
                                        .store
                                        .safe_lock()
                                        .update_progress(task_id_for_thread, downloaded_all);
                                    // 同步更新 SQLite total_size，防止音频完成后进度回退
                                    if total_all > 0 {
                                        let _ = state_for_thread
                                            .store
                                            .safe_lock()
                                            .update_total_size(task_id_for_thread, total_all);
                                    }
                                }
                                state_for_thread.publish_task_progress(
                                    task_id_for_thread,
                                    DownloadProgress {
                                        total_bytes: total_all,
                                        downloaded_bytes: downloaded_all,
                                        speed: String::new(),
                                        eta: String::new(),
                                        percent: if total_all > 0 {
                                            (downloaded_all as f64 / total_all as f64 * 100.0)
                                                .round()
                                        } else {
                                            0.0
                                        },
                                        phase: "downloading".to_string(),
                                        message: if audio_total > 0 && video_total > 0 {
                                            format!(
                                                "视频 {:.0}% · 音频 {:.0}%",
                                                video_downloaded as f64 / video_total as f64
                                                    * 100.0,
                                                audio_downloaded as f64 / audio_total as f64
                                                    * 100.0,
                                            )
                                        } else if audio_total > 0 {
                                            format!(
                                                "音频 {:.0}%",
                                                audio_downloaded as f64 / audio_total as f64
                                                    * 100.0
                                            )
                                        } else if video_total > 0 {
                                            format!(
                                                "视频 {:.0}%",
                                                video_downloaded as f64 / video_total as f64
                                                    * 100.0
                                            )
                                        } else {
                                            String::new()
                                        },
                                        video_total,
                                        video_downloaded,
                                        audio_total,
                                        audio_downloaded,
                                        merge_phase: "waiting".to_string(),
                                        total_segments: 0,
                                        completed_segments: 0,
                                        total_duration: 0.0,
                                        finished_duration: 0.0,
                                    },
                                );
                            }
                            Some(YtDlpProgressLine::Merging) => {
                                state_for_thread.publish_task_progress(
                                    task_id_for_thread,
                                    DownloadProgress {
                                        total_bytes: video_total + audio_total,
                                        downloaded_bytes: video_total + audio_total,
                                        speed: String::new(),
                                        eta: String::new(),
                                        percent: 100.0,
                                        phase: "merging".to_string(),
                                        message: "正在合并音视频...".to_string(),
                                        video_total,
                                        video_downloaded,
                                        audio_total,
                                        audio_downloaded,
                                        merge_phase: "merging".to_string(),
                                        total_segments: 0,
                                        completed_segments: 0,
                                        total_duration: 0.0,
                                        finished_duration: 0.0,
                                    },
                                );
                            }
                            Some(YtDlpProgressLine::PostProcessing) => {
                                state_for_thread.publish_task_progress(
                                    task_id_for_thread,
                                    DownloadProgress {
                                        total_bytes: video_total + audio_total,
                                        downloaded_bytes: video_total + audio_total,
                                        speed: String::new(),
                                        eta: String::new(),
                                        percent: 100.0,
                                        phase: "merging".to_string(),
                                        message: "正在处理音频...".to_string(),
                                        video_total,
                                        video_downloaded,
                                        audio_total,
                                        audio_downloaded,
                                        merge_phase: "processing".to_string(),
                                        total_segments: 0,
                                        completed_segments: 0,
                                        total_duration: 0.0,
                                        finished_duration: 0.0,
                                    },
                                );
                            }
                            None => {}
                        }
                    }
                }
            }
        })
    });

    loop {
        if cancel.load(Ordering::SeqCst) {
            let _ = child.kill();
            // kill 之后必须 wait：否则子进程句柄不回收（Windows 上是僵尸句柄），
            // 而且 stdout/stderr 读取线程可能还挂在管道上。
            let _ = child.wait();
            if let Some(handle) = stdout_thread.take() {
                let _ = handle.join();
            }
            if let Some(handle) = stderr_thread {
                let _ = handle.join();
            }
            return Ok(DownloadResult::Paused);
        }
        match child.try_wait().map_err(|e| format!("wait yt-dlp: {e}"))? {
            Some(status) => {
                if let Some(handle) = stdout_thread.take() {
                    let _ = handle.join();
                }
                if !status.success() {
                    let err_msg = stderr_log.safe_lock().trim().to_string();
                    return Err(format!(
                        "yt-dlp failed with exit code {:?}: {}",
                        status.code(),
                        if err_msg.is_empty() {
                            "unknown error".to_string()
                        } else {
                            err_msg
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

    if let Some(handle) = stdout_thread {
        let _ = handle.join();
    }

    if let Some(handle) = stderr_thread {
        let _ = handle.join();
    }

    // 优先用 yt-dlp 自己报告的最终路径(--print after_move),精确且不会误判目录里的无关文件;
    // 拿不到时再退回按同 stem 文件查找的 fallback。
    // 注意:guard 必须在 .await 前 drop(tauri::async_runtime::spawn 要求 future 是 Send)。
    let reported_path = final_output.safe_lock().take();
    let (final_size, actual_path) = match reported_path {
        Some(reported) => {
            let meta = tokio::fs::metadata(&reported)
                .await
                .map_err(|e| format!("read yt-dlp reported output {}: {e}", reported.display()))?;
            let actual = if reported != destination {
                Some(reported)
            } else {
                None
            };
            (meta.len(), actual)
        }
        None => resolve_output_file_size(destination)
            .await
            .map_err(|e| format!("read yt-dlp output file: {e}"))?,
    };
    // 如果 yt-dlp 改变了文件扩展名（如 .mp4 → .mkv），更新数据库中的 filename
    if let Some(ref actual) = actual_path {
        if let Some(actual_name) = actual.file_name().and_then(|n| n.to_str()) {
            let _ = state
                .store
                .safe_lock()
                .update_filename(task.id, actual_name);
        }
    }
    state
        .store
        .safe_lock()
        .update_progress(task.id, final_size)?;

    Ok(DownloadResult::Completed(final_size))
}

/// 通用 DASH 回退：ffmpeg 解析失败时交给 yt-dlp 再试一次。
pub(crate) async fn download_dash_with_yt_dlp(
    state: &AppState,
    task: &TaskRow,
    destination: &Path,
    cancel: Arc<AtomicBool>,
) -> Result<DownloadResult, String> {
    let yt_dlp = find_yt_dlp_binary().ok_or_else(|| {
        format!(
            "yt-dlp not found; install yt-dlp or put {} next to the app",
            platform_binary_name("yt-dlp")
        )
    })?;

    if let Some(parent) = destination.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("create download directory: {e}"))?;
    }
    if task.total_size > 0 {
        crate::utils::path::ensure_free_space(destination, task.total_size)?;
    }
    if tokio::fs::metadata(destination).await.is_ok() {
        tokio::fs::remove_file(destination)
            .await
            .map_err(|e| format!("replace existing output: {e}"))?;
    }

    let destination_ext = destination
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("mp4");
    let merge_format = if matches!(
        destination_ext.to_ascii_lowercase().as_str(),
        "mp4" | "mkv" | "webm"
    ) {
        destination_ext
    } else {
        "mp4"
    };
    let format_selector = task
        .format_selector
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or("bv*+ba/b");

    let mut cmd = std::process::Command::new(&yt_dlp);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(0x08000000);
    cmd.env("PYTHONUNBUFFERED", "1");
    cmd.arg("--no-playlist")
        .arg("--no-warnings")
        .arg("--newline")
        .arg("--concurrent-fragments")
        .arg("8")
        .arg("--retries")
        .arg("10")
        .arg("--fragment-retries")
        .arg("10")
        .arg("--ffmpeg-location")
        .arg(state.ffmpeg.binary())
        .arg("-f")
        .arg(format_selector)
        .arg("--merge-output-format")
        .arg(merge_format)
        .arg("-o")
        .arg(destination)
        .arg("--print")
        .arg("after_move:%(filepath)s")
        .arg("--no-quiet")
        .arg(&task.url);
    append_proxy_arg(&mut cmd);
    if let Some(referer) = task
        .referer
        .as_deref()
        .filter(|value| !value.trim().is_empty())
    {
        cmd.arg("--referer").arg(referer);
    }
    append_yt_dlp_std_headers_std(&mut cmd, task.request_headers.as_deref());

    let mut child = cmd
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("start yt-dlp: {e}"))?;

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let stderr_tail: Arc<Mutex<String>> = Arc::new(Mutex::new(String::new()));
    let stderr_tail_clone = stderr_tail.clone();
    let stderr_thread = stderr.map(|stderr| {
        std::thread::spawn(move || {
            let reader = BufReader::new(stderr);
            let mut lines = VecDeque::new();
            for line in reader.lines().map_while(Result::ok) {
                log::debug!("[dash-ytdlp] {line}");
                if !line.trim().is_empty() {
                    lines.push_back(line);
                    if lines.len() > 8 {
                        lines.pop_front();
                    }
                }
            }
            *stderr_tail_clone.safe_lock() = lines.into_iter().collect::<Vec<_>>().join(" | ");
        })
    });

    let task_id = task.id;
    let state_for_thread = state.clone();
    let final_output: Arc<Mutex<Option<PathBuf>>> = Arc::new(Mutex::new(None));
    let final_output_clone = final_output.clone();
    let stdout_thread = stdout.map(|stdout| {
        std::thread::spawn(move || {
            let mut reader = CarriageReturnReader::new(stdout);
            loop {
                match reader.read_line_crlf() {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        let trimmed = String::from_utf8_lossy(&reader.buf).trim().to_string();
                        if !trimmed.starts_with('[')
                            && !trimmed.is_empty()
                            && (trimmed.starts_with('\\')
                                || trimmed.starts_with('/')
                                || trimmed.len() > 1 && trimmed.as_bytes()[1] == b':')
                        {
                            let candidate = PathBuf::from(&trimmed);
                            if candidate.is_file() {
                                *final_output_clone.safe_lock() = Some(candidate);
                            }
                        }
                        if let Some(YtDlpProgressLine::DownloadProgress {
                            total, downloaded, ..
                        }) = parse_yt_dlp_line(&trimmed)
                        {
                            let _ = state_for_thread
                                .store
                                .safe_lock()
                                .update_progress(task_id, downloaded);
                            if total > 0 {
                                let _ = state_for_thread
                                    .store
                                    .safe_lock()
                                    .update_total_size(task_id, total);
                            }
                            state_for_thread.publish_task_progress(
                                task_id,
                                DownloadProgress {
                                    total_bytes: total,
                                    downloaded_bytes: downloaded,
                                    percent: if total > 0 {
                                        (downloaded as f64 / total as f64 * 100.0).round()
                                    } else {
                                        0.0
                                    },
                                    phase: "downloading".to_string(),
                                    message: "正在下载 DASH...".to_string(),
                                    ..Default::default()
                                },
                            );
                        }
                    }
                }
            }
        })
    });

    loop {
        if cancel.load(Ordering::SeqCst) {
            let _ = child.kill();
            let _ = child.wait();
            if let Some(handle) = stdout_thread {
                let _ = handle.join();
            }
            if let Some(handle) = stderr_thread {
                let _ = handle.join();
            }
            return Ok(DownloadResult::Paused);
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                if let Some(handle) = stdout_thread {
                    let _ = handle.join();
                }
                if let Some(handle) = stderr_thread {
                    let _ = handle.join();
                }
                if !status.success() {
                    let detail = stderr_tail.safe_lock().trim().to_string();
                    let detail = if detail.is_empty() {
                        "无 stderr 输出".to_string()
                    } else {
                        detail
                    };
                    let hint = crate::download::error_hints::manifest_error_hint(&detail);
                    return Err(match hint {
                        Some(hint) => format!(
                            "yt-dlp DASH 下载失败：{hint}（exit {:?}）\n{detail}",
                            status.code()
                        ),
                        None => {
                            format!("yt-dlp DASH 下载失败 (exit {:?}): {detail}", status.code())
                        }
                    });
                }
                break;
            }
            Ok(None) => tokio::time::sleep(Duration::from_millis(200)).await,
            Err(e) => return Err(format!("wait for yt-dlp: {e}")),
        }
    }

    let reported_path = final_output.safe_lock().take();
    let (final_size, actual_path) = match reported_path {
        Some(reported) => {
            let meta = tokio::fs::metadata(&reported)
                .await
                .map_err(|e| format!("read yt-dlp reported output {}: {e}", reported.display()))?;
            let actual = if reported != destination {
                Some(reported)
            } else {
                None
            };
            (meta.len(), actual)
        }
        None => resolve_output_file_size(destination)
            .await
            .map_err(|e| format!("read yt-dlp output file: {e}"))?,
    };
    if let Some(ref actual) = actual_path {
        if let Some(actual_name) = actual.file_name().and_then(|n| n.to_str()) {
            let _ = state
                .store
                .safe_lock()
                .update_filename(task.id, actual_name);
        }
    }
    state
        .store
        .safe_lock()
        .update_progress(task.id, final_size)?;
    Ok(DownloadResult::Completed(final_size))
}

/// TikTok 下载：TikTok CDN URL 需要 ttwid 等 cookie，直接 HTTP 下载会 403，
/// 交给 yt-dlp 处理（它会自动获取 cookie 和刷新 URL）。
pub(crate) async fn download_tiktok_with_yt_dlp(
    state: &AppState,
    task: &TaskRow,
    destination: &Path,
    cancel: Arc<AtomicBool>,
) -> Result<DownloadResult, String> {
    let page_url = task
        .referer
        .as_deref()
        .filter(|v| v.contains("tiktok.com"))
        .map(str::to_string)
        .or_else(|| {
            if task.url.contains("tiktok.com") {
                Some(task.url.clone())
            } else {
                None
            }
        })
        .ok_or_else(|| {
            "TikTok page URL is missing; refresh the video page and start the download again"
                .to_string()
        })?;
    let yt_dlp = find_yt_dlp_binary().ok_or_else(|| {
        format!(
            "yt-dlp not found; install yt-dlp or put {} next to the app",
            platform_binary_name("yt-dlp")
        )
    })?;

    if let Some(parent) = destination.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("create download directory: {e}"))?;
    }
    // yt-dlp 自己不会预先检查磁盘；已知大小（扩展带来的 contentLength）时先挡一道。
    if task.total_size > 0 {
        crate::utils::path::ensure_free_space(destination, task.total_size)?;
    }
    if tokio::fs::metadata(destination).await.is_ok() {
        tokio::fs::remove_file(destination)
            .await
            .map_err(|e| format!("replace existing output: {e}"))?;
    }

    let merge_format = destination
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("mp4");

    let mut cmd = std::process::Command::new(&yt_dlp);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(0x08000000);
    cmd.env("PYTHONUNBUFFERED", "1");
    cmd.arg("--no-playlist")
        .arg("--no-warnings")
        .arg("--newline")
        .arg("--retries")
        .arg("10")
        .arg("--ffmpeg-location")
        .arg(state.ffmpeg.binary())
        .arg("-f")
        .arg("bv*+ba/b")
        .arg("--merge-output-format")
        .arg(merge_format)
        .arg("-o")
        .arg(destination)
        .arg("--print")
        .arg("after_move:%(filepath)s")
        .arg("--no-quiet")
        .arg(&page_url);
    append_proxy_arg(&mut cmd);

    let mut child = cmd
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("start yt-dlp: {e}"))?;

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    // stderr: 只打印日志
    let _stderr_thread = stderr.map(|stderr| {
        std::thread::spawn(move || {
            let reader = BufReader::new(stderr);
            for line in reader.lines().map_while(Result::ok) {
                log::debug!("[generic-ytdlp] {line}");
            }
        })
    });

    // stdout: 解析进度和最终文件路径
    let task_id = task.id;
    let state_clone = state.clone();
    let final_output: Arc<Mutex<Option<PathBuf>>> = Arc::new(Mutex::new(None));
    let final_output_clone = final_output.clone();
    let _stdout_thread = stdout.map(|stdout| {
        std::thread::spawn(move || {
            let mut reader = CarriageReturnReader::new(stdout);
            loop {
                match reader.read_line_crlf() {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        let trimmed = String::from_utf8_lossy(&reader.buf).trim().to_string();
                        // 捕获最终文件路径
                        if !trimmed.starts_with('[')
                            && !trimmed.is_empty()
                            && (trimmed.starts_with('\\')
                                || trimmed.starts_with('/')
                                || trimmed.len() > 1 && trimmed.as_bytes()[1] == b':')
                        {
                            let candidate = PathBuf::from(&trimmed);
                            if candidate.is_file() {
                                *final_output_clone.safe_lock() = Some(candidate);
                            }
                        }
                        // 解析下载进度
                        if let Some(YtDlpProgressLine::DownloadProgress { downloaded, .. }) =
                            parse_yt_dlp_line(&trimmed)
                        {
                            let _ = state_clone
                                .store
                                .safe_lock()
                                .update_progress(task_id, downloaded);
                        }
                    }
                }
            }
        })
    });

    // 等待进程完成（可取消）
    let exit_code = loop {
        if cancel.load(Ordering::SeqCst) {
            let _ = child.kill();
            // 与 YouTube 路径保持一致：kill 后回收子进程句柄，再返回 Paused。
            let _ = child.wait();
            // Pause/cancel is not a failure — mirror the YouTube path so the task
            // is marked Paused rather than Failed by spawn_download's error branch.
            return Ok(DownloadResult::Paused);
        }
        match child.try_wait() {
            Ok(Some(status)) => break status.code(),
            Ok(None) => {
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            }
            Err(e) => return Err(format!("wait for yt-dlp: {e}")),
        }
    };

    if exit_code != Some(0) {
        return Err(format!("yt-dlp exited with code {:?}", exit_code));
    }

    let actual_path = {
        let locked = final_output.safe_lock();
        locked.clone()
    };
    let final_size = if let Some(ref path) = actual_path {
        tokio::fs::metadata(path)
            .await
            .map(|m| m.len())
            .unwrap_or(0)
    } else {
        tokio::fs::metadata(destination)
            .await
            .map(|m| m.len())
            .unwrap_or(0)
    };
    if let Some(ref actual) = actual_path {
        if let Some(actual_name) = actual.file_name().and_then(|n| n.to_str()) {
            let _ = state
                .store
                .safe_lock()
                .update_filename(task.id, actual_name);
        }
    }
    state
        .store
        .safe_lock()
        .update_progress(task.id, final_size)?;

    Ok(DownloadResult::Completed(final_size))
}

pub(crate) async fn list_youtube_subtitles(
    page_url: &str,
    request_headers: Option<&str>,
) -> Result<Vec<crate::download::types::SubtitleTrack>, String> {
    // 这是一次联网的 yt-dlp 调用（代理下常见 3-15 秒），不能跑在 tokio worker 上，
    // 否则同一 runtime 上的分片下载与进度上报都会被卡住。
    let page_url = page_url.to_string();
    let request_headers = request_headers.map(str::to_string);
    tokio::task::spawn_blocking(move || run_yt_dlp_list_subs(&page_url, request_headers.as_deref()))
        .await
        .map_err(|e| format!("yt-dlp list-subs join: {e}"))?
}

fn run_yt_dlp_list_subs(
    page_url: &str,
    request_headers: Option<&str>,
) -> Result<Vec<crate::download::types::SubtitleTrack>, String> {
    use crate::download::types::SubtitleTrack;

    let yt_dlp = find_yt_dlp_binary().ok_or_else(|| "yt-dlp not found".to_string())?;

    let mut cmd = Command::new(&yt_dlp);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(0x08000000);
    cmd.arg("--list-subs")
        .arg("--skip-download")
        .arg("--no-warnings")
        .arg(page_url);

    append_yt_dlp_std_headers_std(&mut cmd, request_headers);
    append_proxy_arg(&mut cmd);

    let output = cmd
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .output()
        .map_err(|e| format!("yt-dlp list-subs exec: {e}"))?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let text = if stdout.is_empty() { &stderr } else { &stdout };

    let mut tracks = Vec::new();
    let mut in_table = false;

    for line in text.lines() {
        let trimmed = line.trim();

        if trimmed.contains("Available subtitles") || trimmed.contains("Available automatic") {
            in_table = true;
            continue;
        }

        if !in_table || trimmed.is_empty() {
            continue;
        }

        if trimmed.starts_with("Language") && trimmed.contains("formats") {
            continue;
        }

        if trimmed.starts_with('-') && trimmed.chars().all(|c| c == '-' || c == ' ') {
            continue;
        }

        let parts: Vec<&str> = trimmed.splitn(2, |c: char| c.is_whitespace()).collect();
        if parts.len() >= 2 {
            let lang = parts[0].trim().to_string();
            if !lang.is_empty() && lang != "Language" {
                let label = parts[1].trim().to_string();
                tracks.push(SubtitleTrack {
                    lang: lang.clone(),
                    label,
                    url: String::new(),
                    format: "vtt".to_string(),
                });
            }
        }
    }

    Ok(tracks)
}

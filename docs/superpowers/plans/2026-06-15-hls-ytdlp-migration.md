# HLS (m3u8) 迁移至 yt-dlp 实现计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 将 m3u8 下载从自研引擎（`hls.rs`）迁移至 yt-dlp，新增 `hls_ytdlp.rs`，不动 `ytdlp.rs`

**Architecture:** 新增 `download/hls_ytdlp.rs`，包含 `is_hls_task()` 检测 + `download_hls_with_ytdlp()` 调 yt-dlp 子进程下载。`engine.rs` 路由改为指向新文件。`hls.rs` 保留不动。

**Tech Stack:** Rust, yt-dlp (已捆绑), ffmpeg (已捆绑)

---

### 涉及文件

| 文件 | 操作 |
|------|------|
| `src-tauri/src/download/hls_ytdlp.rs` | 新建（~160 行） |
| `src-tauri/src/download/mod.rs` | 修改：+ `pub mod hls_ytdlp;` |
| `src-tauri/src/download/engine.rs` | 修改：路由指向 `hls_ytdlp` |

### 文件职责

| 文件 | 职责 |
|------|------|
| `hls_ytdlp.rs` | m3u8 检测 + yt-dlp 子进程管理 + 进度解析 + 暂停/取消 |
| `mod.rs` | 模块注册 |
| `engine.rs` | 任务路由分发 |

---

### Task 1: 新增 `mod.rs` 模块声明 + `hls_ytdlp.rs` 骨架 + `is_hls_task`

**Files:**
- Modify: `src-tauri/src/download/mod.rs`
- Create: `src-tauri/src/download/hls_ytdlp.rs`

- [ ] **Step 1: 在 `mod.rs` 中注册新模块**

路径：`src-tauri/src/download/mod.rs:5`

```rust
// 在 pub mod ytdlp; 后插入
pub mod hls_ytdlp;
```

- [ ] **Step 2: 创建 `hls_ytdlp.rs`，写入 import + `is_hls_task`**

路径：`src-tauri/src/download/hls_ytdlp.rs`

```rust
use std::path::Path;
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
```

- [ ] **Step 3: 验证编译通过**

Run from root:
```powershell
cd src-tauri; cargo check
```

Expected: 编译成功，`is_hls_task` 已定义但未使用（会被警告，不阻碍）

---

### Task 2: 实现 `download_hls_with_ytdlp` 主函数

**Files:**
- Modify: `src-tauri/src/download/hls_ytdlp.rs`

- [ ] **Step 1: 在 `hls_ytdlp.rs` 中添加 `find_yt_dlp_binary` 和进度解析辅助**

在 `is_hls_task` 函数后插入：

```rust
/// 查找 yt-dlp 可执行文件位置
fn find_yt_dlp_binary() -> Option<String> {
    let mut candidates = vec![
        PathBuf::from("yt-dlp.exe"),
        PathBuf::from("ffmpeg/yt-dlp.exe"),
        PathBuf::from("../ffmpeg/yt-dlp.exe"),
    ];
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        let koru = PathBuf::from(local_app_data).join("Koru");
        candidates.push(koru.join("yt-dlp.exe"));
        candidates.push(koru.join("ffmpeg").join("yt-dlp.exe"));
        candidates.push(koru.join("_up_").join("ffmpeg").join("yt-dlp.exe"));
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
        .find(|p| {
            Command::new(p)
                .arg("--version")
                .output()
                .is_ok_and(|o| o.status.success())
        })
        .map(|p| p.to_string_lossy().to_string())
}

/// 解析 yt-dlp 大小字符串（如 `300.00MiB`, `1.5GiB`）为字节数
fn parse_yt_dlp_size(s: &str) -> Option<u64> {
    let s = s.trim();
    let (num_str, unit) = if let Some(pos) = s.find(char::is_alphabetic) {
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

/// 按 `\r` 或 `\n` 分割的行读取器（yt-dlp 用 `\r` 覆写同一进度行）
struct CarriageReturnReader<R> {
    inner: std::io::BufReader<R>,
    buf: Vec<u8>,
}

impl<R: std::io::Read> CarriageReturnReader<R> {
    fn new(reader: R) -> Self {
        Self {
            inner: std::io::BufReader::new(reader),
            buf: Vec::with_capacity(4096),
        }
    }
    fn read_line_crlf(&mut self) -> std::io::Result<usize> {
        self.buf.clear();
        let mut byte = [0u8; 1];
        loop {
            match self.inner.read(&mut byte) {
                Ok(0) => return if self.buf.is_empty() { Ok(0) } else { Ok(self.buf.len()) },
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
```

需要额外 import，修改文件头部：

```rust
use std::path::PathBuf;
use std::io::Read;
```

文件头部 import 修改为：

```rust
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
```

- [ ] **Step 2: 实现 `download_hls_with_ytdlp` 函数**

在辅助函数后插入：

```rust
pub(crate) async fn download_hls_with_ytdlp(
    state: &AppState,
    task: &TaskRow,
    destination: &Path,
    cancel: Arc<AtomicBool>,
) -> Result<DownloadResult, String> {
    let yt_dlp = find_yt_dlp_binary()
        .ok_or_else(|| "yt-dlp not found; install yt-dlp or put yt-dlp.exe next to the app".to_string())?;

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
    cmd.creation_flags(0x08000000);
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
    let state_for_stderr = state.clone();

    let stderr_log = Arc::new(std::sync::Mutex::new(String::new()));
    let stderr_log_clone = stderr_log.clone();

    let stderr_thread = stderr.map(|stderr| {
        std::thread::spawn(move || {
            let reader = std::io::BufReader::new(stderr);
            for line in reader.lines() {
                match line {
                    Ok(line) => {
                        let lower = line.to_lowercase();
                        if lower.contains("error") {
                            stderr_log_clone.lock().unwrap().push_str(&line);
                            stderr_log_clone.lock().unwrap().push('\n');
                        }
                        eprintln!("{}", line);
                    }
                    Err(_) => break,
                }
            }
        })
    });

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
                        if trimmed.starts_with("[download]") && trimmed.contains('%') && trimmed.contains(" of ") {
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
                                let _ = state_clone.store.safe_lock()
                                    .update_progress(task_id, downloaded_bytes);
                                if total_bytes > 0 {
                                    let _ = state_clone.store.safe_lock()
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

    loop {
        if cancel.load(Ordering::SeqCst) {
            let _ = child.kill();
            return Ok(DownloadResult::Paused);
        }
        match child.try_wait().map_err(|e| format!("wait yt-dlp: {e}"))? {
            Some(status) => {
                if let Some(handle) = progress_thread {
                    let _ = handle.join();
                }
                if !status.success() {
                    let err_msg = stderr_log.lock().unwrap().trim().to_string();
                    return Err(format!(
                        "yt-dlp failed with exit code {:?}: {}",
                        status.code(),
                        if err_msg.is_empty() { "unknown error".to_string() } else { err_msg }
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

    state.store.safe_lock().update_progress(task.id, final_size)?;

    Ok(DownloadResult::Completed(final_size))
}
```

- [ ] **Step 3: 验证编译通过**

Run:
```powershell
cd src-tauri; cargo check
```

Expected: 编译成功

---

### Task 3: 修改 `engine.rs` 路由

**Files:**
- Modify: `src-tauri/src/download/engine.rs`

- [ ] **Step 1: 将 HLS 路由从 `hls` 改为 `hls_ytdlp`**

在 `engine.rs` 中找到第 82-84 行：

```rust
    } else if crate::download::hls::is_hls_task(&task) {
        // m3u8 / HLS：交给 ffmpeg 拉分片并合并成 mp4（支持 master playlist 与 AES-128）
        crate::download::hls::download_hls_with_ffmpeg(&state, &task, &destination, cancel).await?
```

替换为：

```rust
    } else if crate::download::hls_ytdlp::is_hls_task(&task) {
        crate::download::hls_ytdlp::download_hls_with_ytdlp(&state, &task, &destination, cancel).await?
```

保存文件。

- [ ] **Step 2: 验证编译通过**

Run:
```powershell
cd src-tauri; cargo check
```

Expected: 编译成功，无警告

---

### Task 4: 验证整体功能

- [ ] **Step 1: 检查无 dead_code 警告**

运行 `cargo check` 时留意：
- `hls.rs` 中 `is_hls_task` 不再被引用 → 可能出现 `dead_code` 警告
- 如果出现，确认不影响编译即可（`hls.rs` 顶部已有 `#![allow(dead_code)]`）

- [ ] **Step 2: 确认 hls.rs 不受影响**

检查 `hls.rs` 是否有 `pub` 函数仅被 `engine.rs` 使用：
- `download_hls_with_ffmpeg` → 仅被 `engine.rs` 引用，迁移后不再被调用 → 出现 dead_code 警告
- 由于 `hls.rs` 顶部已有 `#![allow(dead_code)]`，不会报错

Run:
```powershell
cd src-tauri; cargo check 2>&1 | Select-String -Pattern "warning"
```

Expected: 无新 warning

---

### 自检清单

- [ ] **Spec 覆盖**：每项 spec 要求都有对应 task
  - 新增 `hls_ytdlp.rs` → Task 1+2 ✓
  - `is_hls_task` 检测逻辑 → Task 1 ✓
  - `download_hls_with_ytdlp` 调 yt-dlp → Task 2 ✓
  - 进度报告 → Task 2 ✓
  - 暂停/取消 → Task 2 ✓
  - 路由改为 `hls_ytdlp` → Task 3 ✓
  - `mod.rs` 注册 → Task 1 ✓
  - `hls.rs` 不动 → 已确认 ✓
  - `ytdlp.rs` 不动 → 已确认 ✓
- [ ] **无占位符**：所有代码完整，无 TODO/TBD ✓
- [ ] **类型一致**：`is_hls_task` 签名与 `hls.rs` 一致，`download_hls_with_ytdlp` 签名与 `download_hls_with_ffmpeg` 一致 ✓

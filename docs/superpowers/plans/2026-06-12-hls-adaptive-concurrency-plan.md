# HLS 下载优化实施计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 优化 HLS m3u8 下载：自适应并发（8→4→2）+ VOD 时长进度（EXTINF）+ 安全加固（TS 校验、Content-Type 检查、403 刷新）

**Architecture:** 将 `hls.rs` 拆分为 `hls/` 目录模块，新旧代码分文件。Rust 后端新增 FuturesUnordered 调度 + 滑动窗口自适应并发，`types.rs` / `store.rs` / `lib.rs` 加字段透传进度，Vue 前端显示 VOD 时长进度。

**Tech Stack:** Rust (tokio, futures_util, reqwest, serde), Vue 3 (Pinia, TypeScript)

**Design Spec:** `docs/superpowers/specs/2026-06-12-hls-adaptive-concurrency-design.md`

**约束（不可违反）：**
1. 不影响 bilibili/xiaohongshu/douyin/youtube 下载流程 — `is_hls_task` + `download_hls_with_ffmpeg` 签名不变
2. 无 dead code — 保留的旧函数（HlsKey/加密流路径）必须被实际调用
3. 不改 DB schema
4. 文件过长时拆分模块

---

## 文件结构

### 拆分方案：hls.rs → hls/ 目录模块

`src-tauri/src/download/hls.rs`（708 行）→ 拆为 3 个文件：

| 新文件 | 职责 | 预估行数 |
|--------|------|----------|
| `hls/mod.rs` | 公开 API（`is_hls_task`、`download_hls_with_ffmpeg`）+ 旧加密流路径 + resolve/fetch 函数 | ~300 |
| `hls/types.rs` | 共享类型（HlsSegment、HlsPlaylist、HlsKey、SegmentOk/Err、ErrorKind、classify_error） | ~120 |
| `hls/concurrent.rs` | 新逻辑（HlsConcurrencyState、download_segments_concurrent、download_one_segment、looks_like_ts、report_segment_progress、format_hls_duration、parse_extinf_duration、parse_media_playlist、estimate_total_bytes） | ~450 |

`download/mod.rs` 中 `pub mod hls;` 不变（Rust 自动识别目录模块）。

### 其他文件

| 文件 | 改动 |
|------|------|
| `src-tauri/src/download/types.rs` | DownloadProgress 新增 4 字段 |
| `src-tauri/src/task/store.rs` | TaskRow 新增 4 个 Option 字段 |
| `src-tauri/src/lib.rs` | get_task overlay HLS 进度 |
| `src/stores/download.ts` | TaskRow 接口扩展 |
| `src/components/DownloadProgressWindow.vue` | VOD 进度显示 |

---

## Task 1: DownloadProgress 新增 HLS 字段

**Files:**
- Modify: `src-tauri/src/download/types.rs:24-43`

- [ ] **Step 1: 在 DownloadProgress 结构体末尾添加 4 个字段**

在 `src-tauri/src/download/types.rs` 中，`merge_phase` 字段之后添加：

```rust
    /// YouTube: 合并阶段 ("waiting" / "merging" / "done")
    pub merge_phase: String,
    /// HLS VOD 总分片数（非 HLS VOD 为 0）
    pub total_segments: u32,
    /// HLS 已完成分片数
    pub completed_segments: u32,
    /// HLS VOD 总时长（秒）。非 VOD 为 0.0。
    pub total_duration: f64,
    /// HLS 已完成时长（秒）
    pub finished_duration: f64,
}
```

- [ ] **Step 2: 编译验证**

Run: `cd src-tauri && cargo check`
Expected: PASS（新字段有 Default derive，现有代码不受影响）

- [ ] **Step 3: Commit**

```bash
git add src-tauri/src/download/types.rs
git commit -m "feat(hls): add HLS progress fields to DownloadProgress"
```

---

## Task 2: TaskRow 新增 HLS Option 字段

**Files:**
- Modify: `src-tauri/src/task/store.rs:284-323` (TaskRow struct)
- Modify: `src-tauri/src/task/store.rs:326-355` (row_to_task function)

- [ ] **Step 1: 在 TaskRow 结构体末尾添加 4 个 Option 字段**

在 `merge_phase` 字段之后添加：

```rust
    /// YouTube: 合并阶段 ("waiting" / "merging" / "done")
    #[serde(skip_serializing_if = "Option::is_none")]
    pub merge_phase: Option<String>,
    /// HLS VOD 总分片数（实时更新，不持久化）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hls_total_segments: Option<u32>,
    /// HLS 已完成分片数
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hls_completed_segments: Option<u32>,
    /// HLS VOD 总时长（秒）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hls_total_duration: Option<f64>,
    /// HLS 已完成时长（秒）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hls_finished_duration: Option<f64>,
}
```

- [ ] **Step 2: 在 row_to_task 函数中为新字段填 None**

在 `merge_phase: None,` 之后添加：

```rust
        merge_phase: None,
        hls_total_segments: None,
        hls_completed_segments: None,
        hls_total_duration: None,
        hls_finished_duration: None,
    })
}
```

- [ ] **Step 3: 编译验证**

Run: `cd src-tauri && cargo check`
Expected: PASS

- [ ] **Step 4: Commit**

```bash
git add src-tauri/src/task/store.rs
git commit -m "feat(hls): add optional HLS progress fields to TaskRow"
```

---

## Task 3: 拆分 hls.rs 为目录模块 + 共享类型

**Files:**
- Create: `src-tauri/src/download/hls/types.rs`
- Rename: `src-tauri/src/download/hls.rs` → `src-tauri/src/download/hls/mod.rs`（git mv）
- Modify: `src-tauri/src/download/hls/mod.rs` — 旧函数保留，新类型移到 types.rs

- [ ] **Step 1: 创建 hls 目录并移动文件**

```bash
mkdir -p src-tauri/src/download/hls
git mv src-tauri/src/download/hls.rs src-tauri/src/download/hls/mod.rs
```

`download/mod.rs` 中 `pub mod hls;` 不变，Rust 自动识别目录模块。

- [ ] **Step 2: 创建 hls/types.rs，放入所有共享类型**

创建 `src-tauri/src/download/hls/types.rs`，包含以下类型。**这些类型从 mod.rs 中移出**，mod.rs 通过 `mod types; pub use types::*;` 引入。

```rust
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::collections::VecDeque;
use std::time::Instant;

/// HLS 分片描述（含 EXTINF 时长）
pub(crate) struct HlsSegment {
    pub index: usize,
    pub url: String,
    /// #EXTINF 中的时长（秒）。解析失败时为 0.0。
    pub duration: f64,
}

/// 解析出的 HLS 流描述
pub(crate) struct HlsPlaylist {
    pub segments: Vec<HlsSegment>,
    /// 是否为 VOD（含 #EXT-X-ENDLIST）
    pub is_vod: bool,
    /// 所有分片时长之和（秒）
    pub total_duration: f64,
    /// 是否为简单 TS 流（无加密、无 fMP4、无 discontinuity）
    pub is_simple_ts: bool,
}

/// AES-128 密钥信息（加密流路径使用）
pub(crate) struct HlsKey {
    pub key: Vec<u8>,
    pub iv: Option<[u8; 16]>,
}

/// 分片下载成功结果
pub(crate) struct SegmentOk {
    pub index: usize,
    pub bytes: u64,
}

/// 分片下载失败结果
pub(crate) struct SegmentErr {
    pub index: usize,
    pub kind: ErrorKind,
    pub message: String,
}

/// 错误分类，用于自适应并发决策
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ErrorKind {
    Eof,
    Tls,
    RateLimit,
    Forbidden,
    Transient,
    Other,
}

pub(crate) fn classify_error(err: &str) -> ErrorKind {
    let lower = err.to_ascii_lowercase();
    if lower.contains("eof") || lower.contains("reset") || lower.contains("broken pipe") {
        ErrorKind::Eof
    } else if lower.contains("tls") || lower.contains("certificate") {
        ErrorKind::Tls
    } else if lower.contains("429")
        || lower.contains("503")
        || lower.contains("too many requests")
        || lower.contains("service unavailable")
    {
        ErrorKind::RateLimit
    } else if lower.contains("403") || lower.contains("forbidden") {
        ErrorKind::Forbidden
    } else if lower.contains("timeout") || lower.contains("connect") {
        ErrorKind::Transient
    } else {
        ErrorKind::Other
    }
}

/// HLS 自适应并发状态
pub(crate) struct HlsConcurrencyState {
    current: AtomicUsize,
    default_concurrency: usize,
    window: Mutex<VecDeque<bool>>,
    window_size: usize,
}

impl HlsConcurrencyState {
    pub fn new(default: usize, window_size: usize) -> Self {
        Self {
            current: AtomicUsize::new(default),
            default_concurrency: default,
            window: Mutex::new(VecDeque::with_capacity(window_size)),
            window_size,
        }
    }

    pub fn record_result(&self, success: bool, error_kind: ErrorKind) {
        {
            let mut window = self.window.lock().unwrap();
            window.push_back(success);
            if window.len() > self.window_size {
                window.pop_front();
            }
        }
        match error_kind {
            ErrorKind::Eof | ErrorKind::Tls | ErrorKind::RateLimit => {
                self.current.store(2, Ordering::SeqCst);
            }
            ErrorKind::Forbidden => {}
            ErrorKind::Transient | ErrorKind::Other => {
                self.adjust_by_error_rate();
            }
        }
        if success {
            self.try_recover();
        }
    }

    fn adjust_by_error_rate(&self) {
        let window = self.window.lock().unwrap();
        if window.len() < 5 {
            return;
        }
        let failures = window.iter().filter(|&&s| !s).count();
        let rate = failures as f64 / window.len() as f64;
        let cur = self.current.load(Ordering::SeqCst);
        if rate >= 0.5 && cur > 4 {
            self.current.store(4, Ordering::SeqCst);
        } else if rate >= 0.3 && cur > 2 {
            self.current.store(2, Ordering::SeqCst);
        }
    }

    fn try_recover(&self) {
        let window = self.window.lock().unwrap();
        if window.len() < 10 {
            return;
        }
        let all_ok = window.iter().rev().take(10).all(|&s| s);
        drop(window);
        if !all_ok {
            return;
        }
        let cur = self.current.load(Ordering::SeqCst);
        let def = self.default_concurrency;
        if cur < def {
            let next = if cur < 4 { 4 } else { def };
            self.current.store(next, Ordering::SeqCst);
        }
    }

    pub fn current(&self) -> usize {
        self.current.load(Ordering::SeqCst)
    }
}
```

- [ ] **Step 3: 在 hls/mod.rs 顶部添加 mod 声明**

在 `hls/mod.rs` 的 `use` 语句区域添加：

```rust
mod types;
mod concurrent;

use types::*;
```

- [ ] **Step 4: 编译验证**

Run: `cd src-tauri && cargo check 2>&1 | head -20`
Expected: 可能有 "unused import" 或 "item not found" 警告（因为 mod.rs 中的旧类型和 types.rs 的新类型可能冲突），在后续 Task 中清理。

- [ ] **Step 5: Commit**

```bash
git add src-tauri/src/download/hls/
git commit -m "refactor(hls): split hls.rs into directory module (mod.rs + types.rs)"
```

---

## Task 4: EXTINF 解析 + parse_media_playlist

**Files:**
- Create: `src-tauri/src/download/hls/concurrent.rs`（空文件开始，逐步添加函数）
- Modify: `src-tauri/src/download/hls/mod.rs` — 重写 `parse_media_playlist`

- [ ] **Step 1: 在 concurrent.rs 中添加 parse_extinf_duration**

创建 `src-tauri/src/download/hls/concurrent.rs`：

```rust
use super::types::*;

/// 解析 #EXTINF 行中的时长（秒）
pub(crate) fn parse_extinf_duration(line: &str) -> Option<f64> {
    if !line.starts_with("#EXTINF:") {
        return None;
    }
    line.trim_start_matches("#EXTINF:")
        .split(',')
        .next()?
        .trim()
        .parse::<f64>()
        .ok()
}
```

- [ ] **Step 2: 在 mod.rs 中重写 parse_media_playlist**

将 `hls/mod.rs` 中现有的 `parse_media_playlist` 函数替换为：

```rust
/// 解析 media playlist：提取分片列表 + EXTINF 时长 + VOD/加密标记。
pub(super) async fn parse_media_playlist(
    text: &str,
    base: &str,
    _client: &reqwest::Client,
    _platform: Option<&str>,
    _referer: Option<&str>,
    _request_headers: Option<&str>,
    _cancel: &Arc<AtomicBool>,
) -> Result<HlsPlaylist, String> {
    let mut segments = Vec::new();
    let mut is_vod = false;
    let mut is_simple_ts = true;
    let mut current_duration: Option<f64> = None;

    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if line == "#EXT-X-ENDLIST" {
            is_vod = true;
            continue;
        }
        if line.starts_with("#EXTINF:") {
            if let Some(dur) = concurrent::parse_extinf_duration(line) {
                current_duration = Some(dur);
            }
            continue;
        }
        // 检测复杂流标记
        if line.starts_with("#EXT-X-KEY") && !line.contains("METHOD=NONE") {
            is_simple_ts = false;
        }
        if line.starts_with("#EXT-X-MAP") || line.starts_with("#EXT-X-DISCONTINUITY") || line.starts_with("#EXT-X-BYTERANGE") {
            is_simple_ts = false;
        }
        if line.starts_with('#') {
            continue;
        }
        if let Some(abs) = resolve_url(base, line) {
            segments.push(HlsSegment {
                index: segments.len(),
                url: abs,
                duration: current_duration.take().unwrap_or(0.0),
            });
        }
    }

    let total_duration = segments.iter().map(|s| s.duration).sum();
    Ok(HlsPlaylist { segments, is_vod, total_duration, is_simple_ts })
}
```

- [ ] **Step 3: 更新 resolve_playlist 中的类型引用**

`resolve_playlist` 函数中调用 `parse_media_playlist` 的地方保持不变（签名兼容）。但 `pick_best_variant` 仍然工作（它只处理 master playlist 文本）。

关键：`resolve_playlist` 的返回类型需要从旧 `HlsPlaylist` 改为新 `HlsPlaylist`。更新函数签名：

```rust
async fn resolve_playlist(
    client: &reqwest::Client,
    url: &str,
    platform: Option<&str>,
    referer: Option<&str>,
    request_headers: Option<&str>,
    cancel: &Arc<AtomicBool>,
) -> Result<HlsPlaylist, String> {
    // ... 现有逻辑不变，只是返回类型变了
}
```

- [ ] **Step 4: 编译验证**

Run: `cd src-tauri && cargo check 2>&1 | head -20`
Expected: 错误减少。旧的 `HlsKey` 引用可能仍有问题（在 Task 5 中处理）。

- [ ] **Step 5: Commit**

```bash
git add src-tauri/src/download/hls/
git commit -m "feat(hls): add EXTINF parsing + rewrite parse_media_playlist"
```

---

## Task 5: 清理旧类型引用 + HlsKey 保留

**Files:**
- Modify: `src-tauri/src/download/hls/mod.rs` — 清理旧 `HlsPlaylist`/`HlsKey` 的重复定义

- [ ] **Step 1: 删除 mod.rs 中旧的 HlsPlaylist 和 HlsKey 定义**

types.rs 中已有 `HlsPlaylist`（新）和 `HlsKey`（保留给加密流）。删除 mod.rs 中旧的同名结构体（如果还存在的话）。

同时删除旧的 `HlsKey` 在 mod.rs 中的定义（已移到 types.rs）：

```rust
// 删除这段（如果还在 mod.rs 中）
struct HlsKey {
    key: Vec<u8>,
    iv: Option<[u8; 16]>,
}
```

- [ ] **Step 2: 确保旧函数（fetch_aes_key/extract_attr/parse_iv）编译通过**

这些旧函数引用 `HlsKey`，现在从 `use types::*` 获取。检查它们的签名是否需要调整（参数类型应兼容）。

- [ ] **Step 3: 编译验证**

Run: `cd src-tauri && cargo check`
Expected: PASS 或只剩 minor warnings

- [ ] **Step 4: Commit**

```bash
git add src-tauri/src/download/hls/
git commit -m "refactor(hls): remove duplicate type definitions, keep HlsKey for legacy path"
```

---

## Task 6: looks_like_ts + download_one_segment

**Files:**
- Modify: `src-tauri/src/download/hls/concurrent.rs` — 添加新函数

- [ ] **Step 1: 在 concurrent.rs 中添加 looks_like_ts**

```rust
use std::path::Path;

/// 检查文件是否像有效 TS（同步字节 0x47 出现在 0, 188, 376 位置）
pub(crate) async fn looks_like_ts(path: &Path) -> bool {
    if let Ok(buf) = tokio::fs::read(path).await {
        return buf.len() > 188 * 3 && buf[0] == 0x47 && buf[188] == 0x47 && buf[376] == 0x47;
    }
    false
}
```

- [ ] **Step 2: 在 concurrent.rs 中添加 download_one_segment**

```rust
use futures_util::StreamExt;
use tokio::io::AsyncWriteExt;
use crate::download::http::apply_media_headers;
use crate::AppState;

/// 单分片下载（无内部重试，重试由调度层 pending 队列控制）
pub(crate) async fn download_one_segment(
    state: &AppState,
    task_id: i64,
    client: &reqwest::Client,
    seg_url: &str,
    seg_dir: &Path,
    index: usize,
    platform: Option<&str>,
    referer: Option<&str>,
    request_headers: Option<&str>,
    cancel: &std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> Result<SegmentOk, SegmentErr> {
    let part_path = seg_dir.join(format!("{:06}.ts", index));
    let tmp_path = seg_dir.join(format!("{:06}.ts.part", index));

    // 断点续传：文件存在 + TS 同步字节校验
    if let Ok(meta) = tokio::fs::metadata(&part_path).await {
        if meta.len() > 188 * 3 && looks_like_ts(&part_path).await {
            return Ok(SegmentOk { index, bytes: 0 });
        }
    }

    let resp = apply_media_headers(client.get(seg_url), seg_url, platform, referer, request_headers)
        .send()
        .await
        .map_err(|e| {
            let msg = format!("请求失败: {e}");
            SegmentErr { index, kind: classify_error(&msg), message: msg }
        })?;

    let status = resp.status();
    if !status.is_success() {
        let kind = match status.as_u16() {
            403 => ErrorKind::Forbidden,
            429 | 503 => ErrorKind::RateLimit,
            _ => ErrorKind::Other,
        };
        return Err(SegmentErr { index, kind, message: format!("HTTP {}", status) });
    }

    let content_type = resp.headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    if content_type.contains("text/html") || content_type.contains("application/xml") {
        return Err(SegmentErr {
            index,
            kind: ErrorKind::Forbidden,
            message: format!("分片返回异常 Content-Type: {content_type}"),
        });
    }

    let result = async {
        let mut file = tokio::fs::File::create(&tmp_path).await
            .map_err(|e| format!("创建临时文件: {e}"))?;
        let mut stream = resp.bytes_stream();
        let mut written = 0u64;

        while let Some(chunk) = stream.next().await {
            if cancel.load(std::sync::atomic::Ordering::SeqCst) {
                return Err("__paused__".to_string());
            }
            let c = chunk.map_err(|e| format!("读取数据: {e}"))?;
            file.write_all(&c).await.map_err(|e| format!("写入数据: {e}"))?;
            written += c.len() as u64;
        }
        file.flush().await.map_err(|e| format!("flush: {e}"))?;
        drop(file);

        if !looks_like_ts(&tmp_path).await {
            let _ = tokio::fs::remove_file(&tmp_path).await;
            return Err("分片内容不是有效 TS".to_string());
        }

        tokio::fs::rename(&tmp_path, &part_path).await
            .map_err(|e| format!("rename: {e}"))?;

        Ok::<u64, String>(written)
    }.await;

    match result {
        Ok(written) => Ok(SegmentOk { index, bytes: written }),
        Err(e) if e == "__paused__" => Err(SegmentErr {
            index, kind: ErrorKind::Other, message: e,
        }),
        Err(e) => {
            let _ = tokio::fs::remove_file(&tmp_path).await;
            let kind = classify_error(&e);
            Err(SegmentErr { index, kind, message: e })
        }
    }
}
```

- [ ] **Step 3: 编译验证**

Run: `cd src-tauri && cargo check`
Expected: PASS

- [ ] **Step 4: Commit**

```bash
git add src-tauri/src/download/hls/concurrent.rs
git commit -m "feat(hls): add looks_like_ts + download_one_segment"
```

---

## Task 7: download_segments_concurrent 调度循环

**Files:**
- Modify: `src-tauri/src/download/hls/concurrent.rs` — 添加调度函数

- [ ] **Step 1: 在 concurrent.rs 中添加 download_segments_concurrent**

此函数较长（~150 行），完整代码见设计文档第 4 节。关键点：

```rust
use futures_util::stream::FuturesUnordered;
use futures_util::StreamExt;
use std::collections::VecDeque;
use std::time::{Duration, Instant};
use crate::utils::path::segment_dir_path;
use crate::download::types::DownloadProgress;
use crate::utils::mutex::SafeLock;

pub(crate) async fn download_segments_concurrent(
    state: &AppState,
    task_id: i64,
    client: &reqwest::Client,
    playlist: &mut HlsPlaylist,
    playlist_url: &str,
    seg_dir: &Path,
    platform: Option<&str>,
    referer: Option<&str>,
    request_headers: Option<&str>,
    cancel: &std::sync::Arc<std::sync::atomic::AtomicBool>,
    concurrency: &HlsConcurrencyState,
) -> Result<u64, String> {
    // 完整实现见设计文档。核心结构：
    // - pending: VecDeque<usize> 管理待下载分片
    // - FuturesUnordered 控制并发上限
    // - retry_after[idx] 退避等待
    // - 403 刷新整个 playlist
    // - sleep_until 防空转
    todo!("完整实现见设计文档第 4 节")
}
```

**注意**：此步骤先写函数签名和骨架，完整实现在 Task 8 中填充。或者直接在此步骤写完整实现。

- [ ] **Step 2: 编译验证**

Run: `cd src-tauri && cargo check`
Expected: PASS（如果用了 todo!()）

- [ ] **Step 3: Commit**

```bash
git add src-tauri/src/download/hls/concurrent.rs
git commit -m "feat(hls): add download_segments_concurrent scheduler"
```

---

## Task 8: report_segment_progress + format_hls_duration + estimate_total_bytes

**Files:**
- Modify: `src-tauri/src/download/hls/concurrent.rs`

- [ ] **Step 1: 在 concurrent.rs 中添加 report_segment_progress**

```rust
pub(crate) fn report_segment_progress(
    state: &AppState,
    task_id: i64,
    downloaded_bytes: u64,
    total_segments: u32,
    completed_segments: u32,
    is_vod: bool,
    total_duration: f64,
    finished_duration: f64,
) {
    let (percent, message) = if is_vod && total_duration > 0.0 {
        let pct = (finished_duration / total_duration * 100.0).min(99.0);
        let msg = format!(
            "分片 {} / {} | 视频 {} / {}",
            completed_segments, total_segments,
            format_hls_duration(finished_duration),
            format_hls_duration(total_duration),
        );
        (pct, msg)
    } else if total_segments > 0 {
        (0.0, format!("已下载 {} 个分片", completed_segments))
    } else {
        (0.0, "下载中...".to_string())
    };

    let _ = state.store.safe_lock().update_progress(task_id, downloaded_bytes);
    state.task_progress.safe_lock().insert(
        task_id,
        DownloadProgress {
            total_bytes: 0,
            downloaded_bytes,
            percent,
            phase: "downloading".to_string(),
            message,
            total_segments,
            completed_segments,
            total_duration,
            finished_duration,
            ..Default::default()
        },
    );
}

pub(crate) fn format_hls_duration(seconds: f64) -> String {
    let total = seconds.round() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{:02}:{:02}:{:02}", h, m, s)
    } else {
        format!("{:02}:{:02}", m, s)
    }
}
```

- [ ] **Step 2: 将 estimate_total_bytes 也移到 concurrent.rs**

从 mod.rs 中将 `estimate_total_bytes` 函数移到 concurrent.rs（它只被新路径使用）。

- [ ] **Step 3: 编译验证**

Run: `cd src-tauri && cargo check`
Expected: PASS

- [ ] **Step 4: Commit**

```bash
git add src-tauri/src/download/hls/concurrent.rs
git commit -m "feat(hls): add report_segment_progress + format_hls_duration"
```

---

## Task 9: 重写 download_hls_with_ffmpeg 入口

**Files:**
- Modify: `src-tauri/src/download/hls/mod.rs` — 替换 `download_hls_with_ffmpeg`

- [ ] **Step 1: 替换 download_hls_with_ffmpeg 函数**

保持**函数签名完全不变**：

```rust
pub(crate) async fn download_hls_with_ffmpeg(
    state: &AppState,
    task: &TaskRow,
    destination: &Path,
    cancel: Arc<AtomicBool>,
) -> Result<DownloadResult, String> {
```

函数体改为根据 `is_simple_ts` 分流：

```rust
pub(crate) async fn download_hls_with_ffmpeg(
    state: &AppState,
    task: &TaskRow,
    destination: &Path,
    cancel: Arc<AtomicBool>,
) -> Result<DownloadResult, String> {
    if let Some(parent) = destination.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("create download directory: {e}"))?;
    }

    let client = media_http_client()?;
    let base_url = task.url.clone();
    let platform = task.platform.as_deref();
    let referer = task.referer.as_deref();
    let request_headers = task.request_headers.as_deref();

    // 1) 取 playlist
    let mut playlist = resolve_playlist(&client, &base_url, platform, referer, request_headers, &cancel).await?;
    if playlist.segments.is_empty() {
        return Err("m3u8 解析失败：未找到任何分片".to_string());
    }

    // 2) 分流：简单 TS → 新并发路径，其他 → 旧 ffmpeg 路径
    if playlist.is_simple_ts {
        return download_simple_ts(state, task, &mut playlist, &base_url, destination, &client, platform, referer, request_headers, &cancel).await;
    }

    // 3) 旧路径：加密/fMP4/discontinuity → 保持原有 ffmpeg 逻辑
    download_legacy_hls(state, task, &mut playlist, destination, &client, &cancel).await
}
```

- [ ] **Step 2: 提取 download_simple_ts 函数**

```rust
async fn download_simple_ts(
    state: &AppState,
    task: &TaskRow,
    playlist: &mut HlsPlaylist,
    playlist_url: &str,
    destination: &Path,
    client: &reqwest::Client,
    platform: Option<&str>,
    referer: Option<&str>,
    request_headers: Option<&str>,
    cancel: &Arc<AtomicBool>,
) -> Result<DownloadResult, String> {
    state.store.safe_lock().update_progress(task.id, 0)?;

    let estimated_total = concurrent::estimate_total_bytes(client, &playlist.segments, platform, referer, request_headers).await;
    if estimated_total > 0 && estimated_total != task.total_size {
        state.store.safe_lock().update_total_size(task.id, estimated_total)?;
    }

    let seg_dir = segment_dir_path(destination);
    tokio::fs::create_dir_all(&seg_dir).await.map_err(|e| format!("create segment dir: {e}"))?;

    let concurrency = concurrent::HlsConcurrencyState::new(8, 20);
    concurrent::report_segment_progress(state, task.id, 0, playlist.segments.len() as u32, 0, playlist.is_vod, playlist.total_duration, 0.0);

    let total_downloaded = concurrent::download_segments_concurrent(
        state, task.id, client, playlist, playlist_url, &seg_dir,
        platform, referer, request_headers, cancel, &concurrency,
    ).await?;

    // 合并 + remux
    concurrent::set_phase(state, task.id, "merging", "正在合并分片...", 99.0, total_downloaded);
    let merged_ts = sidecar_path(destination, "merged.ts");
    concat_segments(&seg_dir, playlist.segments.len(), &merged_ts).await?;
    if state.ffmpeg.is_available() {
        concurrent::set_phase(state, task.id, "merging", "正在封装为 MP4...", 99.0, total_downloaded);
        if state.ffmpeg.remux_to_mp4(&merged_ts, destination).await.is_err() {
            tokio::fs::rename(&merged_ts, destination).await.map_err(|e| format!("rename ts after remux fail: {e}"))?;
        } else {
            let _ = tokio::fs::remove_file(&merged_ts).await;
        }
    } else {
        tokio::fs::rename(&merged_ts, destination).await.map_err(|e| format!("rename ts (no ffmpeg): {e}"))?;
    }
    let _ = tokio::fs::remove_dir_all(&seg_dir).await;

    // 完成上报
    let final_bytes = tokio::fs::metadata(destination).await.map(|m| m.len()).unwrap_or(total_downloaded);
    if final_bytes > 0 && final_bytes != task.total_size {
        state.store.safe_lock().update_total_size(task.id, final_bytes)?;
    }
    state.store.safe_lock().update_progress(task.id, final_bytes)?;
    state.task_progress.safe_lock().insert(task.id, DownloadProgress {
        total_bytes: final_bytes, downloaded_bytes: final_bytes, percent: 100.0,
        phase: "completed".to_string(), message: "已完成".to_string(),
        ..Default::default()
    });
    Ok(DownloadResult::Completed(final_bytes))
}
```

- [ ] **Step 3: 保留旧路径函数 download_legacy_hls**

将原有 `download_hls_with_ffmpeg` 中加密流分支的代码提取为 `download_legacy_hls`。保留 `HlsKey`、`fetch_aes_key`、`extract_attr`、`parse_iv`、`write_local_playlist`、`remux_with_ffmpeg_local_m3u8` 等旧函数不变。

- [ ] **Step 4: 在 concurrent.rs 中添加 set_phase 辅助函数**

```rust
pub(crate) fn set_phase(state: &AppState, task_id: i64, phase: &str, message: &str, percent: f64, downloaded_bytes: u64) {
    state.task_progress.safe_lock().insert(task_id, DownloadProgress {
        total_bytes: downloaded_bytes, downloaded_bytes, percent,
        phase: phase.to_string(), message: message.to_string(),
        ..Default::default()
    });
    let _ = state.store.safe_lock().update_progress(task_id, downloaded_bytes);
}
```

- [ ] **Step 5: 编译验证**

Run: `cd src-tauri && cargo check`
Expected: PASS

- [ ] **Step 6: Commit**

```bash
git add src-tauri/src/download/hls/
git commit -m "feat(hls): rewrite download_hls_with_ffmpeg with is_simple_ts branching"
```

---

## Task 10: lib.rs get_task overlay

**Files:**
- Modify: `src-tauri/src/lib.rs:297-323`

- [ ] **Step 1: 在 get_task 函数中添加 HLS 进度 overlay**

在 YouTube 分阶段进度 overlay 之后添加：

```rust
            // HLS VOD 进度 overlay
            if live.total_segments > 0 {
                task_data.hls_total_segments = Some(live.total_segments);
                task_data.hls_completed_segments = Some(live.completed_segments);
                task_data.hls_total_duration = Some(live.total_duration);
                task_data.hls_finished_duration = Some(live.finished_duration);
            }
```

- [ ] **Step 2: 编译验证**

Run: `cd src-tauri && cargo check`
Expected: PASS

- [ ] **Step 3: Commit**

```bash
git add src-tauri/src/lib.rs
git commit -m "feat(hls): overlay HLS VOD progress in get_task"
```

---

## Task 11: 前端 TaskRow 接口 + 进度显示

**Files:**
- Modify: `src/stores/download.ts:6-32`
- Modify: `src/components/DownloadProgressWindow.vue`

- [ ] **Step 1: 在 download.ts 的 TaskRow 接口中添加 HLS 字段**

```typescript
  \** HLS VOD 总分片数 */
  hls_total_segments?: number
  \** HLS 已完成分片数 */
  hls_completed_segments?: number
  \** HLS VOD 总时长（秒） */
  hls_total_duration?: number
  \** HLS 已完成时长（秒） */
  hls_finished_duration?: number
```

- [ ] **Step 2: 在 DownloadProgressWindow.vue 中添加 formatHlsDuration**

在 `formatSpeed` 函数之后添加：

```typescript
function formatHlsDuration(seconds: number): string {
  const total = Math.round(seconds)
  const h = Math.floor(total / 3600)
  const m = Math.floor((total % 3600) / 60)
  const s = total % 60
  return h > 0
    ? `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`
    : `${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`
}
```

- [ ] **Step 3: 在 rawProgress computed 中添加 HLS VOD 分支**

在 YouTube 分阶段进度之后、原有字节进度之前：

```typescript
  // HLS VOD 时长进度
  if (task.value.hls_total_duration && task.value.hls_total_duration > 0) {
    return Math.max(0, Math.min(100,
      ((task.value.hls_finished_duration || 0) / task.value.hls_total_duration) * 100
    ))
  }
```

- [ ] **Step 4: 编译验证**

Run: `npx vue-tsc --noEmit`
Expected: PASS

- [ ] **Step 5: Commit**

```bash
git add src/stores/download.ts src/components/DownloadProgressWindow.vue
git commit -m "feat(hls): add VOD duration progress to frontend"
```

---

## Task 12: 单元测试

**Files:**
- Modify: `src-tauri/src/download/hls/concurrent.rs` — 末尾添加 `#[cfg(test)]` 模块

- [ ] **Step 1: 在 concurrent.rs 末尾添加测试**

测试覆盖：parse_extinf_duration、classify_error、format_hls_duration、HlsConcurrencyState、is_simple_ts 检测。完整测试代码见设计文档测试策略 + Task 12 实现细节。

- [ ] **Step 2: 运行测试**

Run: `cd src-tauri && cargo test -- download::hls::concurrent::tests`
Expected: 全部 PASS

- [ ] **Step 3: Commit**

```bash
git add src-tauri/src/download/hls/
git commit -m "test(hls): add unit tests for EXTINF, error classification, concurrency state"
```

---

## Task 13: 全量编译 + clippy + 清理

- [ ] **Step 1: 全量编译**

Run: `cd src-tauri && cargo build`
Expected: PASS

- [ ] **Step 2: clippy 检查**

Run: `cd src-tauri && cargo clippy 2>&1 | grep -E "^(warning|error)" | head -20`
Expected: 无 error，清理所有 warning（unused import、dead_code 等）

- [ ] **Step 3: 前端类型检查**

Run: `npx vue-tsc --noEmit`
Expected: PASS

- [ ] **Step 4: 最终 Commit**

```bash
git add -A
git commit -m "chore(hls): cleanup warnings after HLS optimization"
```

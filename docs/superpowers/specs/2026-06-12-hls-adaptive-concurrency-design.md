# HLS 下载优化：自适应并发 + VOD 时长进度

**日期**: 2026-06-12
**状态**: 设计中

## 背景

当前 HLS 下载器使用固定 12 并发，不区分网络状况。在 CDN 限流（429）、连接错误（EOF/TLS）等场景下，高并发会加剧问题。此外，VOD 类型 m3u8 的进度仍用字节估算，不够直观。

## 目标

1. **自适应并发**: 根据下载过程中的失败模式动态调整并发数
2. **VOD 时长进度**: 对 VOD 播放列表，基于 `#EXTINF` 时长计算进度，显示"视频 10:12 / 24:18"

## 修改文件

| 文件 | 改动 |
|------|------|
| `src-tauri/src/download/hls.rs` | 核心：HlsSegment、自适应并发、调度循环、VOD 进度 |
| `src-tauri/src/download/types.rs` | DownloadProgress 新增字段 |
| `src-tauri/src/lib.rs` | get_task overlay HLS 进度 |
| `src/stores/download.ts` | TaskRow 接口扩展 |
| `src/components/DownloadProgressWindow.vue` | VOD 进度显示 |

不改 DB schema，不改 `engine.rs`、`ffmpeg.rs`、`http.rs`、`store.rs`。

---

## 1. 分片结构体、返回类型与错误分类

**文件**: `src-tauri/src/download/hls.rs`（全部类型放在 hls.rs，不放 types.rs）

### 适用范围

Rust 自适应并发只处理**无加密的普通 TS HLS**。以下情况直接走现有 ffmpeg 路径，不改造：

- 有 `#EXT-X-KEY` 且 METHOD 不是 NONE（任意加密方式，AES-128/SAMPLE-AES/...）
- 有 `#EXT-X-MAP`（fMP4 分片）
- 有 `#EXT-X-DISCONTINUITY`（拼接流）
- 有 `#EXT-X-BYTERANGE`（字节范围请求）

```rust
struct HlsSegment {
    index: usize,
    url: String,
    /// #EXTINF 中的时长（秒）。解析失败时为 0.0。
    duration: f64,
}

struct HlsPlaylist {
    segments: Vec<HlsSegment>,
    /// 是否为 VOD（含 #EXT-X-ENDLIST）
    is_vod: bool,
    /// 所有分片时长之和（秒）
    total_duration: f64,
    /// 是否为简单 TS 流（无加密、无 fMP4、无 discontinuity）
    is_simple_ts: bool,
}

/// 分片下载成功结果
struct SegmentOk {
    index: usize,
    /// 本次写入的字节数（不含断点续传的已有部分）
    bytes: u64,
}

/// 分片下载失败结果
struct SegmentErr {
    index: usize,
    kind: ErrorKind,
    message: String,
}

/// 错误分类，用于自适应并发决策
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ErrorKind {
    Eof,        // EOF / reset / broken pipe（统一归入 Eof）
    Tls,        // TLS / certificate 错误
    RateLimit,  // 429 / 503
    Forbidden,  // 403
    Transient,  // 超时、连接拒绝
    Other,
}

fn classify_error(err: &str) -> ErrorKind {
    let lower = err.to_ascii_lowercase();
    if lower.contains("eof") || lower.contains("reset") || lower.contains("broken pipe") {
        ErrorKind::Eof
    } else if lower.contains("tls") || lower.contains("certificate") {
        ErrorKind::Tls
    } else if lower.contains("429") || lower.contains("503")
        || lower.contains("too many requests") || lower.contains("service unavailable") {
        ErrorKind::RateLimit
    } else if lower.contains("403") || lower.contains("forbidden") {
        ErrorKind::Forbidden
    } else if lower.contains("timeout") || lower.contains("connect") {
        ErrorKind::Transient
    } else {
        ErrorKind::Other
    }
}
```

---

## 2. #EXTINF 解析

**文件**: `src-tauri/src/download/hls.rs`

**入口判断**：在 `download_hls_with_ffmpeg` 中，解析完 playlist 后立即判断：

```rust
// 非简单 TS 流（加密/fMP4/discontinuity）→ 直接走现有 ffmpeg 路径
if !playlist.is_simple_ts {
    // 保留原有逻辑：生成本地 m3u8 → ffmpeg 解密+remux
    // 不进入 download_segments_concurrent
}
// 简单 TS 流 → 走新的自适应并发下载
```

```rust
fn parse_extinf_duration(line: &str) -> Option<f64> {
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

async fn parse_media_playlist(/* ... */) -> Result<HlsPlaylist, String> {
    let mut segments = Vec::new();
    let mut is_vod = false;
    let mut is_simple_ts = true;
    let mut current_duration: Option<f64> = None;

    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() { continue; }

        if line == "#EXT-X-ENDLIST" {
            is_vod = true;
            continue;
        }
        if line.starts_with("#EXTINF:") {
            if let Some(dur) = parse_extinf_duration(line) {
                current_duration = Some(dur);
            }
            continue;
        }
        // 检测复杂流标记 → 标记为非简单 TS
        if line.starts_with("#EXT-X-KEY") && !line.contains("METHOD=NONE") {
            is_simple_ts = false; // 任何加密方式（AES-128/SAMPLE-AES/...）都不走 Rust 下载
        }
        if line.starts_with("#EXT-X-MAP") {
            is_simple_ts = false;
        }
        if line.starts_with("#EXT-X-DISCONTINUITY") {
            is_simple_ts = false;
        }
        if line.starts_with("#EXT-X-BYTERANGE") {
            is_simple_ts = false;
        }
        if line.starts_with('#') { continue; }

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

---

## 3. 自适应并发状态

**文件**: `src-tauri/src/download/hls.rs`

```rust
use std::collections::VecDeque;
use std::sync::Mutex;

struct HlsConcurrencyState {
    current: AtomicUsize,
    default_concurrency: usize,
    /// 滑动窗口：最近 N 个分片结果（true = 成功，false = 失败）
    window: Mutex<VecDeque<bool>>,
    window_size: usize,
}

impl HlsConcurrencyState {
    fn new(default: usize, window_size: usize) -> Self {
        Self {
            current: AtomicUsize::new(default),
            default_concurrency: default,
            window: Mutex::new(VecDeque::with_capacity(window_size)),
            window_size,
        }
    }

    fn record_result(&self, success: bool, error_kind: ErrorKind) {
        {
            let mut window = self.window.lock().unwrap();
            window.push_back(success);
            if window.len() > self.window_size {
                window.pop_front();
            }
        }

        match error_kind {
            ErrorKind::Eof | ErrorKind::Tls => {
                self.current.store(2, Ordering::SeqCst);
            }
            ErrorKind::RateLimit => {
                self.current.store(2, Ordering::SeqCst);
            }
            ErrorKind::Forbidden => {} // 403 由调度层单独处理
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
        if window.len() < 5 { return; }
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
        if window.len() < 10 { return; }
        let all_ok = window.iter().rev().take(10).all(|&s| s);
        drop(window);
        if !all_ok { return; }

        let cur = self.current.load(Ordering::SeqCst);
        let def = self.default_concurrency;
        if cur < def {
            let next = if cur < 4 { 4 } else { def };
            self.current.store(next, Ordering::SeqCst);
        }
    }

    fn current(&self) -> usize {
        self.current.load(Ordering::SeqCst)
    }
}
```

---

## 4. 调度循环（核心）

**文件**: `src-tauri/src/download/hls.rs`

用 `pending: VecDeque` 管理待下载分片，失败分片重新入队。`FuturesUnordered` 控制并发上限。

```rust
use futures_util::stream::FuturesUnordered;
use futures_util::StreamExt;

async fn download_segments_concurrent(
    state: &AppState,
    task_id: i64,
    client: &reqwest::Client,
    playlist: &mut HlsPlaylist,
    playlist_url: &str,           // 原始 m3u8 URL，用于 403 刷新
    seg_dir: &Path,
    platform: Option<&str>,
    referer: Option<&str>,
    request_headers: Option<&str>,
    cancel: &Arc<AtomicBool>,
    concurrency: &HlsConcurrencyState,
) -> Result<u64, String> {
    let mut pending: VecDeque<usize> = (0..playlist.segments.len()).collect();
    let mut running: FuturesUnordered<_> = FuturesUnordered::new();
    let mut completed = vec![false; playlist.segments.len()];
    let mut retry_count = vec![0u8; playlist.segments.len()];
    let mut retry_after = vec![Instant::now(); playlist.segments.len()];

    let mut completed_segments = 0u32;
    let mut finished_duration = 0.0f64;
    let mut downloaded_bytes = 0u64;
    let mut last_report = Instant::now();
    let max_retries: u8 = 5;
    let mut refreshed_403 = false; // 403 刷新只允许 1 次

    loop {
        // 取消/暂停：直接退出，不空转
        if cancel.load(Ordering::SeqCst) {
            return Err("__paused__".to_string());
        }

        // 补发：直到并发数达到上限或没有待下载分片
        while running.len() < concurrency.current() && !pending.is_empty() {
            if cancel.load(Ordering::SeqCst) { break; }

            let idx = pending.pop_front().unwrap();

            // 退避等待：未到重试时间则放回队尾，跳出补发循环
            if Instant::now() < retry_after[idx] {
                pending.push_back(idx);
                break;
            }

            let seg = &playlist.segments[idx];

            // 断点续传：已下载的 .ts 文件存在 + TS 同步字节校验
            let part_path = seg_dir.join(format!("{:06}.ts", idx));
            if let Ok(meta) = tokio::fs::metadata(&part_path).await {
                if meta.len() > 188 * 3 && looks_like_ts(&part_path).await && !completed[idx] {
                    completed[idx] = true;
                    completed_segments += 1;
                    finished_duration += seg.duration;
                    downloaded_bytes += meta.len();
                    continue;
                }
            }

            let state = (*state).clone();
            let client = client.clone();
            let seg_url = seg.url.clone();
            let seg_dir = seg_dir.clone();
            let cancel = Arc::clone(&cancel);
            let platform = platform.map(str::to_string);
            let referer = referer.map(str::to_string);
            let request_headers = request_headers.map(str::to_string);

            running.push(tokio::spawn(async move {
                download_one_segment(
                    &state, task_id, &client, &seg_url, &seg_dir, idx,
                    platform.as_deref(), referer.as_deref(), request_headers.as_deref(),
                    &cancel,
                ).await
            }));
        }

        // 等待下一个完成的结果
        if let Some(result) = running.next().await {
            match result {
                Ok(Ok(seg_ok)) => {
                    let idx = seg_ok.index;
                    if !completed[idx] {
                        completed[idx] = true;
                        completed_segments += 1;
                        finished_duration += playlist.segments[idx].duration;
                        downloaded_bytes += seg_ok.bytes;
                    }
                    concurrency.record_result(true, ErrorKind::Other);
                }
                Ok(Err(seg_err)) => {
                    let idx = seg_err.index;
                    concurrency.record_result(false, seg_err.kind);

                    if cancel.load(Ordering::SeqCst) {
                        return Err("__paused__".to_string());
                    }

                    // 403：刷新整个 m3u8，更新所有未完成分片的 URL（只允许 1 次）
                    if seg_err.kind == ErrorKind::Forbidden && !refreshed_403 {
                        refreshed_403 = true;
                        if let Ok(new_playlist) = resolve_playlist(client, playlist_url, platform, referer, request_headers, cancel).await {
                            if new_playlist.segments.len() == playlist.segments.len() {
                                for i in 0..playlist.segments.len() {
                                    if !completed[i] {
                                        playlist.segments[i].url = new_playlist.segments[i].url.clone();
                                    }
                                }
                            }
                            // 分片数不一致：不更新，靠 retry_count 限制
                        }
                    }

                    // 退避等待：按错误类型设定延迟
                    let delay_secs = match seg_err.kind {
                        ErrorKind::RateLimit => 10,
                        ErrorKind::Eof | ErrorKind::Tls => 3,
                        ErrorKind::Forbidden => 2,
                        _ => 1,
                    };
                    retry_after[idx] = Instant::now() + Duration::from_secs(delay_secs);

                    // 重新入队（有重试上限）
                    if retry_count[idx] < max_retries {
                        retry_count[idx] += 1;
                        pending.push_back(idx);
                    } else {
                        return Err(format!("分片 {} 多次失败: {}", idx, seg_err.message));
                    }
                }
                Err(join_err) => {
                    return Err(format!("分片任务异常: {join_err}"));
                }
            }

            // 定期上报进度
            if last_report.elapsed() >= Duration::from_millis(350) {
                report_segment_progress(
                    state, task_id, downloaded_bytes,
                    playlist.segments.len() as u32, completed_segments,
                    playlist.is_vod, playlist.total_duration, finished_duration,
                );
                last_report = Instant::now();
            }
            continue;
        }

        // running 为空但 pending 不为空：可能全部在退避等待，sleep 到最早重试时间
        if running.is_empty() && !pending.is_empty() {
            let now = Instant::now();
            let next_retry = pending.iter()
                .map(|&idx| retry_after[idx])
                .min()
                .unwrap_or(now);
            if next_retry > now {
                tokio::time::sleep_until(next_retry.into()).await;
            }
            continue;
        }

        // running 为空且 pending 为空 → 全部完成
        if pending.is_empty() { break; }
    }

    // 最终上报
    report_segment_progress(
        state, task_id, downloaded_bytes,
        playlist.segments.len() as u32, completed_segments,
        playlist.is_vod, playlist.total_duration, finished_duration,
    );
    Ok(downloaded_bytes)
}
```

### 调度层关键保证

1. **失败分片重新入队**: `pending.push_back(idx)`，不会丢失分片
2. **退避等待**: `retry_after[idx]` 按错误类型延迟（429→10s, EOF/TLS→3s, 403→2s, 其他→1s），防止失败后立即重试撞 CDN
3. **重试上限**: `retry_count[idx] < 5`，超过则报错终止
4. **403 刷新在调度层**: 重新 `resolve_playlist` 获取新 URL，**批量更新所有未完成分片**（`?hash=xxx` 通常是整批过期）
5. **进度按 index 累加**: `finished_duration += playlist.segments[idx].duration`，不靠估算
6. **downloaded_bytes 只计成功字节**: `seg_ok.bytes` 是本次实际写入量

---

## 5. 单分片下载（无内部重试）

**文件**: `src-tauri/src/download/hls.rs`

移除内部重试循环，改为单次尝试。重试由调度层 `pending` 队列控制。

```rust
/// 检查文件是否像有效 TS（同步字节 0x47 出现在 0, 188, 376 位置）
async fn looks_like_ts(path: &Path) -> bool {
    if let Ok(buf) = tokio::fs::read(path).await {
        return buf.len() > 188 * 3
            && buf[0] == 0x47
            && buf[188] == 0x47
            && buf[376] == 0x47;
    }
    false
}

async fn download_one_segment(
    state: &AppState,
    task_id: i64,
    client: &reqwest::Client,
    seg_url: &str,
    seg_dir: &Path,
    index: usize,
    platform: Option<&str>,
    referer: Option<&str>,
    request_headers: Option<&str>,
    cancel: &Arc<AtomicBool>,
) -> Result<SegmentOk, SegmentErr> {
    let part_path = seg_dir.join(format!("{:06}.ts", index));
    let tmp_path = seg_dir.join(format!("{:06}.ts.part", index));

    // 断点续传：文件存在 + TS 同步字节校验（此函数只处理无加密普通 TS）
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

    // HTTP 状态码分类
    let status = resp.status();
    if !status.is_success() {
        let kind = match status.as_u16() {
            403 => ErrorKind::Forbidden,
            429 | 503 => ErrorKind::RateLimit,
            _ => ErrorKind::Other,
        };
        return Err(SegmentErr { index, kind, message: format!("HTTP {}", status) });
    }

    // Content-Type 校验：防盗链可能返回 200 + text/html
    let content_type = resp.headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase(); // 统一小写，避免 Text/HTML 等大小写变体漏过
    if content_type.contains("text/html") || content_type.contains("application/xml") {
        return Err(SegmentErr {
            index,
            kind: ErrorKind::Forbidden,
            message: format!("分片返回异常 Content-Type: {content_type}"),
        });
    }

    // 写入临时文件
    let result = async {
        let mut file = tokio::fs::File::create(&tmp_path).await
            .map_err(|e| format!("创建临时文件: {e}"))?;
        let mut stream = resp.bytes_stream();
        let mut written = 0u64;

        while let Some(chunk) = stream.next().await {
            if cancel.load(Ordering::SeqCst) {
                return Err("__paused__".to_string());
            }
            let c = chunk.map_err(|e| format!("读取数据: {e}"))?;
            file.write_all(&c).await.map_err(|e| format!("写入数据: {e}"))?;
            written += c.len() as u64;
        }
        file.flush().await.map_err(|e| format!("flush: {e}"))?;
        drop(file);

        // 下载后 TS 头校验（此函数只处理无加密普通 TS）
        if !looks_like_ts(&tmp_path).await {
            let _ = tokio::fs::remove_file(&tmp_path).await;
            return Err("分片内容不是有效 TS".to_string());
        }

        // 原子 rename
        tokio::fs::rename(&tmp_path, &part_path).await
            .map_err(|e| format!("rename: {e}"))?;

        Ok::<u64, String>(written)
    }.await;

    match result {
        Ok(written) => Ok(SegmentOk { index, bytes: written }),
        Err(e) if e == "__paused__" => Err(SegmentErr {
            index,
            kind: ErrorKind::Other,
            message: e,
        }),
        Err(e) => {
            // 所有失败路径都清理 .part 文件
            let _ = tokio::fs::remove_file(&tmp_path).await;
            let kind = classify_error(&e);
            Err(SegmentErr { index, kind, message: e })
        }
    }
}
```

**关键变更：**

| 原设计 | 新设计 |
|--------|--------|
| 内部重试 4 次 | 单次尝试，失败由调度层重入队 |
| `Result<(), String>` | `Result<SegmentOk, SegmentErr>`，含 index |
| 失败时 `.part` 残留 | 所有失败路径都删 `.part` |
| 实时 `aggregate.fetch_add` | 只在成功后返回 `bytes`，由调度层累加 |
| 用 `AtomicU64` 跨任务共享 | 不用原子计数，调度层本地累加 `downloaded_bytes` |
| `send()` 失败全部 `ErrorKind::Other` | 用 `classify_error` 分类（EOF/TLS 立即降并发） |
| 仅判断 `status.is_success()` | 额外检查 Content-Type 和 TS 同步字节 |
| 断点续传仅判断 `size > 0` | 增加 `looks_like_ts` 校验（0x47 at 0/188/376） |
| AES-128 加密流也走 Rust 下载 | 加密流（`#EXT-X-KEY`）直接走 ffmpeg，不进 Rust 并发下载 |

---

## 6. VOD 进度上报

**文件**: `src-tauri/src/download/hls.rs`

```rust
fn report_segment_progress(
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
        // VOD：用时长算进度
        let pct = (finished_duration / total_duration * 100.0).min(99.0);
        let msg = format!(
            "分片 {} / {} | 视频 {} / {}",
            completed_segments, total_segments,
            format_hls_duration(finished_duration),
            format_hls_duration(total_duration),
        );
        (pct, msg)
    } else if total_segments > 0 {
        // 直播或无时长：只显示已下载分片数
        let msg = format!("已下载 {} 个分片", completed_segments);
        (0.0, msg)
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

fn format_hls_duration(seconds: f64) -> String {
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

---

## 7. DownloadProgress 扩展

**文件**: `src-tauri/src/download/types.rs`

```rust
pub struct DownloadProgress {
    // ... 现有字段保持不变 ...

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

---

## 8. lib.rs get_task overlay

**文件**: `src-tauri/src/lib.rs`

```rust
async fn get_task(/* ... */) -> Result<Option<TaskRow>, String> {
    let mut task = state.store.safe_lock().get_task(task_id)?;
    if let Some(ref mut task_data) = task {
        let progress = state.task_progress.safe_lock();
        if let Some(live) = progress.get(&task_id) {
            // ... 现有 total_bytes / downloaded_bytes overlay ...

            // HLS VOD 进度 overlay
            if live.total_segments > 0 {
                task_data.hls_total_segments = Some(live.total_segments);
                task_data.hls_completed_segments = Some(live.completed_segments);
                task_data.hls_total_duration = Some(live.total_duration);
                task_data.hls_finished_duration = Some(live.finished_duration);
            }
        }
    }
    Ok(task)
}
```

**TaskRow 扩展**（不改 DB schema，仅加 Option 字段，默认 None）：

```rust
pub struct TaskRow {
    // ... 现有字段 ...
    pub hls_total_segments: Option<u32>,
    pub hls_completed_segments: Option<u32>,
    pub hls_total_duration: Option<f64>,
    pub hls_finished_duration: Option<f64>,
}
```

这些字段从 SQLite 反序列化时始终为 `None`，仅在 `get_task` 时从内存 `DownloadProgress` 覆盖。不需要 migration。

---

## 9. 前端改造

### TaskRow 接口

**文件**: `src/stores/download.ts`

```typescript
export interface TaskRow {
  // ... 现有字段 ...
  hls_total_segments?: number
  hls_completed_segments?: number
  hls_total_duration?: number   // 秒
  hls_finished_duration?: number // 秒
}
```

### 进度计算

**文件**: `src/components/DownloadProgressWindow.vue`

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

const rawProgress = computed(() => {
  if (!task.value) return 0
  if (statusKey.value === 'completed') return 100

  // YouTube 分阶段进度（保持不变）
  if (task.value.video_total || task.value.audio_total) { /* ... */ }

  // HLS VOD 时长进度（新增）
  if (task.value.hls_total_duration && task.value.hls_total_duration > 0) {
    return Math.max(0, Math.min(100,
      ((task.value.hls_finished_duration || 0) / task.value.hls_total_duration) * 100
    ))
  }

  // 原有字节进度
  if (task.value.total_size <= 0) return 0
  return Math.max(0, Math.min(100, (task.value.downloaded_size / task.value.total_size) * 100))
})
```

### 显示效果

**VOD（`#EXT-X-ENDLIST`）：**

```
下载中 42%
分片 83 / 196
视频 10:12 / 24:18
已下载 352 MB | 速度 8.5 MB/s
```

**直播（无 `#EXT-X-ENDLIST`）：**

```
已下载 83 个分片
已下载 352 MB | 速度 8.5 MB/s
```

**非 HLS：**

```
正在接收数据 42%
已下载 352 MB / 840 MB | 速度 8.5 MB/s
```

---

## 不修改的部分

- `engine.rs`: HLS 路由不变
- `ffmpeg.rs`: remux 逻辑不变
- `http.rs`: header 处理不变
- `store.rs`: 无 schema migration，无 INSERT/UPDATE 变更
- DB: 无新列

## 测试策略

1. **Rust 单元测试**：
   - `parse_extinf_duration`: 各种 `#EXTINF` 格式解析
   - `HlsConcurrencyState::record_result`: 滑动窗口降级/恢复逻辑
   - `classify_error`: EOF/TLS/429/503/403/超时分类
   - `format_hls_duration`: 时长格式化
   - `looks_like_ts`: 有效 TS / 空文件 / HTML 内容 / 不完整文件
   - `is_simple_ts` 检测：含 `#EXT-X-KEY`/`#EXT-X-MAP`/`#EXT-X-DISCONTINUITY` 时返回 false

2. **手动测试**：
   - 下载 VOD m3u8，确认前端显示"分片 X / Y"和"视频 MM:SS / MM:SS"
   - 下载直播 m3u8，确认只显示"已下载 N 个分片"
   - 模拟网络限速/断网，观察并发数从 8 降到 4 再到 2
   - 网络恢复后观察并发数逐步回升
   - 403 场景：确认重新拉 m3u8 刷新 URL，URL 未变时停止重试
   - 中途取消，确认无 `.part` 残留文件
   - 防盗链场景：服务器返回 200 + text/html，确认被拦截不进入合并

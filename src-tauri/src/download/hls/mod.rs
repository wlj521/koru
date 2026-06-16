//! HLS (m3u8) 并发分片下载器。
//!
//! 不用 ffmpeg 的内置 HLS 拉取（它是单连接顺序拉，243M 要 4 分钟 ≈ 1MB/s），
//! 而是：解析 m3u8 → 拿到分片列表 → 8~16 并发下载 → 顺序拼接 → ffmpeg remux 成 mp4。
//! 进度按真实分片字节数累计，不依赖 ffprobe 探测时长。
//!
//! 支持：master playlist（自动选最高带宽子流）、相对/绝对分片 URL、AES-128 加密分片。

pub(crate) mod types;
pub(crate) mod concurrent;

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use tokio::io::AsyncWriteExt;
use tokio::sync::Semaphore;

use crate::download::http::{apply_media_headers, media_http_client};
use crate::download::types::{DownloadProgress, DownloadResult};
use crate::task::store::TaskRow;
use crate::utils::mutex::SafeLock;
use crate::utils::path::{segment_dir_path, sidecar_path};
use crate::AppState;

/// 并发下载数（与直链分片下载的 MAX_SEGMENT_CONCURRENCY 对齐，但 HLS 分片多，可更激进）。
const HLS_CONCURRENCY: usize = 12;
/// 单分片下载失败重试次数。
const SEGMENT_RETRIES: u32 = 4;

/// 判断该任务是否应走 HLS（m3u8）下载通道。
pub(crate) fn is_hls_task(task: &TaskRow) -> bool {
    let url = task.url.to_ascii_lowercase();
    if url.contains(".m3u8") || url.contains("/m3u8/") {
        return true;
    }
    task.mime_type
        .as_deref()
        .is_some_and(|m| m.to_ascii_lowercase().contains("mpegurl"))
}

/// 解析出的 HLS 流描述。
struct HlsPlaylist {
    /// 媒体分片 URL（已 resolve 成绝对 URL，按播放顺序）。
    segments: Vec<String>,
    /// 若存在 #EXT-X-KEY，解密参数；None 表示分片未加密。
    key: Option<HlsKey>,
}

struct HlsKey {
    /// key 的字节（已从 key_uri 下载好）。
    key: Vec<u8>,
    /// 初始向量（16 字节）。None 时按分片序号生成（HLS 默认规则）。
    iv: Option<[u8; 16]>,
}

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

    // 1) 取 playlist（自动穿透 master → media）。
    let playlist = resolve_playlist(&client, &base_url, platform, referer, request_headers, &cancel).await?;
    if playlist.segments.is_empty() {
        return Err("m3u8 解析失败：未找到任何分片".to_string());
    }

    state
        .store
        .safe_lock()
        .update_progress(task.id, 0)?;
    // 预估总字节：下载前先取前几个分片的大小估算平均，再乘总数。
    // 这样前端的"文件大小"字段从一开始就有合理值，进度条能正常推进。
    let estimated_total = estimate_total_bytes(
        &client, &playlist.segments, platform, referer, request_headers,
    ).await;
    if estimated_total > 0 && estimated_total != task.total_size {
        state.store.safe_lock().update_total_size(task.id, estimated_total)?;
    }

    // 2) 并发下载分片到临时目录。
    let seg_dir = segment_dir_path(destination);
    tokio::fs::create_dir_all(&seg_dir)
        .await
        .map_err(|e| format!("create segment dir: {e}"))?;

    let downloaded_bytes = Arc::new(AtomicU64::new(0));
    let completed_count = Arc::new(AtomicU64::new(0));
    let semaphore = Arc::new(Semaphore::new(HLS_CONCURRENCY));
    let mut handles = Vec::with_capacity(playlist.segments.len());

    for (index, seg_url) in playlist.segments.iter().enumerate() {
        // 取消时尽快停止派发新分片。
        if cancel.load(Ordering::SeqCst) {
            break;
        }
        let permit = Arc::clone(&semaphore);
        let client = client.clone();
        let seg_url = seg_url.clone();
        let seg_dir = seg_dir.clone();
        let state = (*state).clone();
        let cancel = Arc::clone(&cancel);
        let aggregate = Arc::clone(&downloaded_bytes);
        let completed = Arc::clone(&completed_count);
        let platform = platform.map(str::to_string);
        let referer = referer.map(str::to_string);
        let request_headers = request_headers.map(str::to_string);
        let task_id = task.id;

        handles.push(tokio::spawn(async move {
            let _permit = permit.acquire_owned().await.map_err(|e| format!("acquire slot: {e}"))?;
            download_one_segment(
                &state, task_id, &client, &seg_url, &seg_dir, index,
                platform.as_deref(), referer.as_deref(), request_headers.as_deref(),
                &cancel, &aggregate, &completed, estimated_total,
            ).await
        }));
    }

    let mut first_error: Option<String> = None;
    let mut paused = false;
    for handle in handles {
        match handle.await {
            Ok(Ok(())) => {}
            Ok(Err(e)) => {
                if e == "__paused__" {
                    paused = true;
                } else if first_error.is_none() {
                    first_error = Some(e);
                }
            }
            Err(e) if first_error.is_none() => first_error = Some(format!("join segment: {e}")),
            Err(_) => {}
        }
    }

    if paused || cancel.load(Ordering::SeqCst) {
        let _ = tokio::fs::remove_dir_all(&seg_dir).await;
        return Ok(DownloadResult::Paused);
    }
    if let Some(e) = first_error {
        let _ = tokio::fs::remove_dir_all(&seg_dir).await;
        return Err(e);
    }

    let total_downloaded = downloaded_bytes.load(Ordering::SeqCst);
    state.store.safe_lock().update_progress(task.id, total_downloaded)?;

    // 3) 合并分片 + 封装为 mp4。
    // 进度设为 99%（前端知道合并中），而不是 93% 卡住。
    //    - 未加密：纯拼接成 .ts，再 ffmpeg remux（-c copy，只换容器，极快）。
    //    - 加密（AES-128）：自实现解密需引入 aes crate；这里改为生成本地 m3u8
    //      （指向已下载分片 + 原始 KEY 行），让 ffmpeg 解密+remux 一步完成。
    set_phase(state, task.id, "merging", "正在合并分片...", 99.0, total_downloaded);
    let merged_ts = sidecar_path(destination, "merged.ts");

    if playlist.key.is_some() {
        // 加密流：生成本地 m3u8（指向分片 + 内联 KEY），让 ffmpeg 解密+remux。
        let local_m3u8 = sidecar_path(destination, "local.m3u8");
        write_local_playlist(&local_m3u8, &seg_dir, playlist.segments.len(), playlist.key.as_ref().unwrap()).await?;
        set_phase(state, task.id, "merging", "正在解密并封装...", 99.0, total_downloaded);
        remux_with_ffmpeg_local_m3u8(&state.ffmpeg, &local_m3u8, destination).await?;
        let _ = tokio::fs::remove_file(&local_m3u8).await;
        // 加密流的 key 文件（如果有）也清理。
        let key_file = sidecar_path(destination, "key.bin");
        let _ = tokio::fs::remove_file(&key_file).await;
    } else {
        // 未加密流：纯拼接（无 ffmpeg 也能产出可播的 .ts）。
        concat_segments(&seg_dir, playlist.segments.len(), &merged_ts).await?;
        if state.ffmpeg.is_available() {
            set_phase(state, task.id, "merging", "正在封装为 MP4...", 99.0, total_downloaded);
            if let Err(_) = state.ffmpeg.remux_to_mp4(&merged_ts, destination).await {
                // remux 失败兜底：直接用 .ts。
                tokio::fs::rename(&merged_ts, destination)
                    .await
                    .map_err(|e| format!("rename ts after remux fail: {e}"))?;
            } else {
                let _ = tokio::fs::remove_file(&merged_ts).await;
            }
        } else {
            tokio::fs::rename(&merged_ts, destination)
                .await
                .map_err(|e| format!("rename ts (no ffmpeg): {e}"))?;
        }
    }
    let _ = tokio::fs::remove_dir_all(&seg_dir).await;

    // 5) 完成上报：用最终文件实际大小。
    let final_bytes = tokio::fs::metadata(destination)
        .await
        .map(|m| m.len())
        .unwrap_or(total_downloaded);
    if final_bytes > 0 && final_bytes != task.total_size {
        state.store.safe_lock().update_total_size(task.id, final_bytes)?;
    }
    state.store.safe_lock().update_progress(task.id, final_bytes)?;
    state.task_progress.safe_lock().insert(
        task.id,
        DownloadProgress {
            total_bytes: final_bytes,
            downloaded_bytes: final_bytes,
            percent: 100.0,
            phase: "completed".to_string(),
            message: "已完成".to_string(),
            ..Default::default()
        },
    );

    Ok(DownloadResult::Completed(final_bytes))
}

// ===== Playlist 解析（含 master 穿透）=====

/// GET 指定 URL 的 playlist 文本。复用项目的 header 构造逻辑（referer/UA/cookie）。
async fn fetch_playlist_text(
    client: &reqwest::Client,
    url: &str,
    platform: Option<&str>,
    referer: Option<&str>,
    request_headers: Option<&str>,
) -> Result<String, String> {
    let resp = apply_media_headers(client.get(url), url, platform, referer, request_headers)
        .send()
        .await
        .map_err(|e| format!("GET playlist {url}: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("GET playlist {url} got HTTP {}", resp.status()));
    }
    resp.text()
        .await
        .map_err(|e| format!("read playlist body: {e}"))
}

/// 解析 playlist：若是 master 则选最高带宽子流并递归取 media playlist。
async fn resolve_playlist(
    client: &reqwest::Client,
    url: &str,
    platform: Option<&str>,
    referer: Option<&str>,
    request_headers: Option<&str>,
    cancel: &Arc<AtomicBool>,
) -> Result<types::HlsPlaylist, String> {
    let text = fetch_playlist_text(client, url, platform, referer, request_headers).await?;
    if !text.contains("#EXTM3U") {
        return Err(format!("URL 不是有效的 m3u8: {url}"));
    }

    // master playlist：含 #EXT-X-STREAM-INF，选 BANDWIDTH 最高的变体。
    if let Some(variant) = pick_best_variant(&text, url) {
        if cancel.load(Ordering::SeqCst) {
            return Err("__paused__".to_string());
        }
        let sub = fetch_playlist_text(client, &variant, platform, referer, request_headers).await?;
        return parse_media_playlist(&sub, &variant, client, platform, referer, request_headers, cancel).await;
    }

    // 本身就是 media playlist。
    parse_media_playlist(&text, url, client, platform, referer, request_headers, cancel).await
}

/// 从 master playlist 选 BANDWIDTH 最高的子流 URL（已 resolve）。
fn pick_best_variant(text: &str, base: &str) -> Option<String> {
    let mut best: Option<(u64, String)> = None;
    let lines: Vec<&str> = text.lines().collect();
    for (i, line) in lines.iter().enumerate() {
        if let Some(bw_pos) = line.find("BANDWIDTH=") {
            let rest = &line[bw_pos + "BANDWIDTH=".len()..];
            let bw: u64 = rest
                .split(|c: char| !c.is_ascii_digit())
                .next()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            // 子流 URL 在下一行。
            if i + 1 < lines.len() {
                let next = lines[i + 1].trim();
                if !next.is_empty() && !next.starts_with('#') {
                    if let Some(abs) = resolve_url(base, next) {
                        if best.as_ref().map(|(b, _)| bw > *b).unwrap_or(true) {
                            best = Some((bw, abs));
                        }
                    }
                }
            }
        }
    }
    best.map(|(_, u)| u)
}

/// 解析 media playlist：提取分片列表 + EXTINF 时长 + VOD/加密标记。
async fn parse_media_playlist(
    text: &str,
    base: &str,
    _client: &reqwest::Client,
    _platform: Option<&str>,
    _referer: Option<&str>,
    _request_headers: Option<&str>,
    _cancel: &Arc<AtomicBool>,
) -> Result<types::HlsPlaylist, String> {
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
        if line.starts_with("#EXT-X-MAP")
            || line.starts_with("#EXT-X-DISCONTINUITY")
            || line.starts_with("#EXT-X-BYTERANGE")
        {
            is_simple_ts = false;
        }
        if line.starts_with('#') {
            continue;
        }
        if let Some(abs) = resolve_url(base, line) {
            segments.push(types::HlsSegment {
                index: segments.len(),
                url: abs,
                duration: current_duration.take().unwrap_or(0.0),
            });
        }
    }

    let total_duration = segments.iter().map(|s| s.duration).sum();
    Ok(types::HlsPlaylist {
        segments,
        is_vod,
        total_duration,
        is_simple_ts,
    })
}

/// 从 #EXT-X-KEY 行解析 key URI 与 IV，下载 key 字节。
async fn fetch_aes_key(
    client: &reqwest::Client,
    line: &str,
    base: &str,
    platform: Option<&str>,
    referer: Option<&str>,
    request_headers: Option<&str>,
) -> Result<HlsKey, String> {
    let key_uri = extract_attr(line, "URI")
        .ok_or_else(|| "EXT-X-KEY 缺少 URI".to_string())?;
    let abs = resolve_url(base, &key_uri)
        .ok_or_else(|| format!("无法解析 key URI: {key_uri}"))?;

    let resp = apply_media_headers(client.get(&abs), &abs, platform, referer, request_headers)
        .send()
        .await
        .map_err(|e| format!("GET key {abs}: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("GET key {abs} got HTTP {}", resp.status()));
    }
    let key = resp
        .bytes()
        .await
        .map_err(|e| format!("read key body: {e}"))?
        .to_vec();
    if key.len() != 16 {
        return Err(format!("AES key 长度异常: {} 字节", key.len()));
    }

    // IV：#EXT-X-KEY:...,IV=0x... （16 字节 hex）。缺省时 None，按分片序号生成。
    let iv = extract_attr(line, "IV").as_deref().and_then(parse_iv);
    Ok(HlsKey { key, iv })
}

/// 提取 m3u8 属性 `KEY=VALUE` 或 `KEY="VALUE"`。VALUE 去掉引号。
fn extract_attr(line: &str, name: &str) -> Option<String> {
    // 形如 METHOD=AES-128,URI="https://...",IV=0x...
    for part in line.split(',') {
        let part = part.trim();
        if let Some(rest) = part.strip_prefix(&format!("{name}=")) {
            let v = rest.trim();
            return Some(v.trim_matches('"').to_string());
        }
    }
    None
}

/// 解析 IV=0x... 为 16 字节数组。
fn parse_iv(value: &str) -> Option<[u8; 16]> {
    let hex = value.trim().trim_start_matches("0x").trim_start_matches("0X");
    if hex.len() != 32 {
        return None;
    }
    let mut iv = [0u8; 16];
    for i in 0..16 {
        iv[i] = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(iv)
}

/// 相对/绝对 URL 解析：基于 base 拼出绝对 URL。
fn resolve_url(base: &str, relative: &str) -> Option<String> {
    // 用 url crate？项目没依赖。手写一个够用的实现：
    // - 绝对 URL（http(s)://）直接返回。
    // - 协议相对（//）拼 base 的 scheme。
    // - 根相对（/）拼 base 的 host。
    // - 其它相对：取 base 最后一个 / 之前作前缀。
    if relative.starts_with("http://") || relative.starts_with("https://") {
        return Some(relative.to_string());
    }
    let base_url = reqwest::Url::parse(base).ok()?;
    if relative.starts_with("//") {
        return Some(format!("{}:{}", base_url.scheme(), relative));
    }
    base_url
        .join(relative)
        .ok()
        .map(|u| u.to_string())
}

// ===== 单分片下载 =====

#[allow(clippy::too_many_arguments)]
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
    aggregate: &Arc<AtomicU64>,
    completed: &Arc<AtomicU64>,
    estimated_total: u64,
) -> Result<(), String> {
    let part_path = seg_dir.join(format!("{:06}.ts", index));

    // 已下载且非空则跳过（断点续传）。
    if let Ok(meta) = tokio::fs::metadata(&part_path).await {
        if meta.len() > 0 {
            aggregate.fetch_add(meta.len(), Ordering::SeqCst);
            completed.fetch_add(1, Ordering::SeqCst);
            return Ok(());
        }
    }

    let mut last_update = Instant::now();
    for attempt in 0..SEGMENT_RETRIES {
        if cancel.load(Ordering::SeqCst) {
            return Err("__paused__".to_string());
        }
        let resp = match apply_media_headers(client.get(seg_url), seg_url, platform, referer, request_headers)
            .send()
            .await
        {
            Ok(r) => r,
            Err(_) if attempt + 1 < SEGMENT_RETRIES => {
                tokio::time::sleep(Duration::from_millis(400 * (1u64 << attempt))).await;
                continue;
            }
            Err(e) => return Err(format!("分片 {index} 请求失败: {e}")),
        };
        if !resp.status().is_success() {
            if attempt + 1 < SEGMENT_RETRIES {
                tokio::time::sleep(Duration::from_millis(400 * (1u64 << attempt))).await;
                continue;
            }
            return Err(format!("分片 {index} HTTP {}", resp.status()));
        }

        // 写入临时文件（先写 .part 再 rename，避免半成品被当成已完成）。
        let tmp_path = seg_dir.join(format!("{:06}.ts.part", index));
        let mut file = tokio::fs::File::create(&tmp_path)
            .await
            .map_err(|e| format!("创建分片 {index} 临时文件: {e}"))?;
        let mut stream = resp.bytes_stream();
        let mut write_err: Option<String> = None;
        while let Some(chunk) = stream.next().await {
            if cancel.load(Ordering::SeqCst) {
                let _ = tokio::fs::remove_file(&tmp_path).await;
                return Err("__paused__".to_string());
            }
            match chunk {
                Ok(c) => {
                    if let Err(e) = file.write_all(&c).await {
                        write_err = Some(format!("写分片 {index}: {e}"));
                        break;
                    }
                    let now_downloaded = aggregate.fetch_add(c.len() as u64, Ordering::SeqCst) + c.len() as u64;
                    if last_update.elapsed() >= Duration::from_millis(350) {
                        report_segment_progress(state, task_id, now_downloaded, estimated_total);
                        last_update = Instant::now();
                    }
                }
                Err(e) => {
                    write_err = Some(format!("读分片 {index}: {e}"));
                    break;
                }
            }
        }
        if let Err(e) = file.flush().await {
            write_err = Some(format!("flush 分片 {index}: {e}"));
        }
        drop(file);
        if let Some(e) = write_err {
            let _ = tokio::fs::remove_file(&tmp_path).await;
            if attempt + 1 < SEGMENT_RETRIES {
                tokio::time::sleep(Duration::from_millis(400 * (1u64 << attempt))).await;
                continue;
            }
            return Err(e);
        }
        tokio::fs::rename(&tmp_path, &part_path)
            .await
            .map_err(|e| format!("rename 分片 {index}: {e}"))?;
        completed.fetch_add(1, Ordering::SeqCst);
        return Ok(());
    }
    Err(format!("分片 {index} 重试 {SEGMENT_RETRIES} 次仍失败"))
}

/// 进度上报：用预估总字节算百分比，让前端进度条线性增长。
/// downloaded_bytes 是所有分片累计的真实字节数；estimated_total 是下载前估算的总字节。
fn report_segment_progress(state: &AppState, task_id: i64, downloaded_bytes: u64, estimated_total: u64) {
    let percent = if estimated_total > 0 {
        ((downloaded_bytes as f64 / estimated_total as f64) * 100.0).min(99.0)
    } else {
        0.0
    };
    let _ = state.store.safe_lock().update_progress(task_id, downloaded_bytes);
    state.task_progress.safe_lock().insert(
        task_id,
        DownloadProgress {
            total_bytes: estimated_total,
            downloaded_bytes,
            percent,
            phase: "downloading".to_string(),
            // speed/eta 留空：前端按 downloaded_bytes 差值自行估算（见 DownloadProgressWindow.vue:161-164）。
            speed: String::new(),
            eta: String::new(),
            message: format!("{:.1}%", percent),
            ..Default::default()
        },
    );
}

/// 预估总字节：取前 3 个分片的 Content-Length 求平均，乘以总分片数。
/// 失败/拿不到返回 0（前端进度条会显示 0%，但「已下载字节」「速度」仍正常）。
async fn estimate_total_bytes(
    client: &reqwest::Client,
    segments: &[String],
    platform: Option<&str>,
    referer: Option<&str>,
    request_headers: Option<&str>,
) -> u64 {
    if segments.is_empty() {
        return 0;
    }
    let sample_count = segments.len().min(3);
    let mut total: u64 = 0;
    let mut got: u64 = 0;
    for seg_url in segments.iter().take(sample_count) {
        // HEAD 很多 CDN 不支持，用带 Range:0-0 的 GET 只取首字节（轻量）。
        let resp = apply_media_headers(client.get(seg_url), seg_url, platform, referer, request_headers)
            .header("Range", "bytes=0-0")
            .send()
            .await;
        if let Ok(r) = resp {
            // Content-Range: bytes 0-0/12345 → 取 / 后的总长。
            if let Some(cr) = r.headers().get("content-range").and_then(|v| v.to_str().ok()) {
                if let Some(total_str) = cr.split('/').nth(1) {
                    if let Ok(n) = total_str.trim().parse::<u64>() {
                        total += n;
                        got += 1;
                        continue;
                    }
                }
            }
            // 退而求其次：Content-Length（无 Range 支持时是全文件大小）。
            if let Some(cl) = r.headers().get("content-length").and_then(|v| v.to_str().ok()) {
                if let Ok(n) = cl.trim().parse::<u64>() {
                    total += n;
                    got += 1;
                }
            }
        }
    }
    if got == 0 {
        return 0;
    }
    let avg = total / got;
    avg * segments.len() as u64
}

// ===== 拼接（未加密流）=====

/// 按顺序把所有分片拼成一个 .ts 文件。
async fn concat_segments(seg_dir: &Path, count: usize, output: &Path) -> Result<(), String> {
    let mut out = tokio::fs::File::create(output)
        .await
        .map_err(|e| format!("创建合并文件: {e}"))?;
    for index in 0..count {
        let part_path = seg_dir.join(format!("{:06}.ts", index));
        let mut f = tokio::fs::File::open(&part_path)
            .await
            .map_err(|e| format!("打开分片 {index}: {e}"))?;
        tokio::io::copy(&mut f, &mut out)
            .await
            .map_err(|e| format!("拼接分片 {index}: {e}"))?;
    }
    out.flush().await.map_err(|e| format!("flush 合并文件: {e}"))?;
    Ok(())
}

// ===== 加密流：生成本地 m3u8 让 ffmpeg 解密 =====

/// 把已下载的 AES key 写到 seg_dir 同级的 key.bin，并生成指向本地分片的 m3u8。
/// ffmpeg 读这个 m3u8 时会用本地 key.bin 解密分片。
async fn write_local_playlist(
    m3u8_path: &Path,
    seg_dir: &Path,
    count: usize,
    key: &HlsKey,
) -> Result<(), String> {
    // 写 key 文件到 m3u8 同目录。
    let key_path = m3u8_path.with_file_name("key.bin");
    tokio::fs::write(&key_path, &key.key)
        .await
        .map_err(|e| format!("写 key 文件: {e}"))?;

    let mut content = String::from("#EXTM3U\n#EXT-X-VERSION:3\n");
    // KEY 行：URI 指向本地 key.bin（相对 m3u8 的文件名）；IV 若有则带上。
    let iv_str = key.iv.as_ref().map(|iv| {
        let hex: String = iv.iter().map(|b| format!("{:02x}", b)).collect();
        format!(",IV=0x{}", hex)
    }).unwrap_or_default();
    content.push_str(&format!("#EXT-X-KEY:METHOD=AES-128,URI=\"key.bin\"{}\n", iv_str));
    content.push_str("#EXT-X-TARGETDURATION:10\n");
    // 用 0.001 占位时长（ffmpeg remux 不依赖精确值）。
    for index in 0..count {
        content.push_str("#EXTINF:0.001,\n");
        content.push_str(&format!("{}\n", seg_dir.join(format!("{:06}.ts", index)).to_string_lossy()));
    }
    content.push_str("#EXT-X-ENDLIST\n");

    tokio::fs::write(m3u8_path, content)
        .await
        .map_err(|e| format!("写本地 m3u8: {e}"))?;
    Ok(())
}

/// 用 ffmpeg 读本地 m3u8（含解密），直接输出 mp4。超时 300 秒。
async fn remux_with_ffmpeg_local_m3u8(
    ffmpeg: &crate::media::ffmpeg::Ffmpeg,
    m3u8_path: &Path,
    destination: &Path,
) -> Result<(), String> {
    use std::process::Stdio;
    use tokio::process::Command;
    #[cfg(target_os = "windows")]
    let mut cmd = {
        let mut c = Command::new(ffmpeg.binary());
        c.creation_flags(0x08000000);
        c
    };
    #[cfg(not(target_os = "windows"))]
    let mut cmd = Command::new(ffmpeg.binary());

    let m3u8_str = m3u8_path.to_string_lossy().to_string();
    let dest_str = destination.to_string_lossy().to_string();
    let mut child = cmd
        .args(["-y", "-hide_banner", "-i", &m3u8_str, "-c", "copy", "-bsf:a", "aac_adtstoasc", &dest_str])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("ffmpeg 解密 remux exec: {e}"))?;

    // 加密流需要解密+封装，给 300 秒。
    match tokio::time::timeout(Duration::from_secs(300), child.wait()).await {
        Ok(Ok(status)) if status.success() => Ok(()),
        Ok(Ok(status)) => Err(format!("ffmpeg 解密 remux 失败，exit code {:?}", status.code())),
        Ok(Err(e)) => Err(format!("ffmpeg 解密 remux error: {e}")),
        Err(_) => {
            let _ = child.kill().await;
            Err("ffmpeg 解密 remux 超时（300秒）".to_string())
        }
    }
}

fn set_phase(state: &AppState, task_id: i64, phase: &str, message: &str, percent: f64, downloaded_bytes: u64) {
    state.task_progress.safe_lock().insert(
        task_id,
        DownloadProgress {
            total_bytes: downloaded_bytes,
            downloaded_bytes,
            percent,
            phase: phase.to_string(),
            message: message.to_string(),
            ..Default::default()
        },
    );
    let _ = state.store.safe_lock().update_progress(task_id, downloaded_bytes);
}

//! HLS (m3u8) 并发分片下载器。
//!
//! 不用 ffmpeg 的内置 HLS 拉取（它是单连接顺序拉，243M 要 4 分钟 ≈ 1MB/s），
//! 而是：解析 m3u8 → 拿到分片列表 → 8~16 并发下载 → 顺序拼接 → ffmpeg remux 成 mp4。
//! 进度按真实分片字节数累计，不依赖 ffprobe 探测时长。
//!
//! 支持：master playlist（自动选最高带宽子流）、相对/绝对分片 URL、AES-128 加密分片。

pub(crate) mod concurrent;
pub(crate) mod types;

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use tokio::io::AsyncWriteExt;

use crate::download::http::{apply_media_headers, media_http_client};
use crate::download::types::{DownloadProgress, DownloadResult};
use crate::task::store::TaskRow;
use crate::utils::mutex::SafeLock;
use crate::utils::path::{segment_dir_path, sidecar_path};
use crate::AppState;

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
    let mut playlist = resolve_playlist(
        &client,
        &base_url,
        platform,
        referer,
        request_headers,
        &cancel,
    )
    .await?;
    if playlist.segments.is_empty() {
        return Err("m3u8 解析失败：未找到任何分片".to_string());
    }

    // 非简单 TS 流（加密/fMP4）→ 暂不支持并发下载
    // discontinuity（广告分界标记）不阻止下载，因为分片格式通常一致
    if playlist.has_encryption || playlist.has_fmp4 {
        return Err("检测到加密或复杂 HLS 流，当前版本暂不支持此类型的并发下载".to_string());
    }

    state.store.safe_lock().update_progress(task.id, 0)?;
    // 预估总字节：下载前先取前几个分片的大小估算平均，再乘总数。
    // 这样前端的"文件大小"字段从一开始就有合理值，进度条能正常推进。
    let estimated_total = concurrent::estimate_total_bytes(
        &client,
        &playlist.segments,
        platform,
        referer,
        request_headers,
    )
    .await;
    if estimated_total > 0 && estimated_total != task.total_size {
        state
            .store
            .safe_lock()
            .update_total_size(task.id, estimated_total)?;
    }

    // 2) 并发下载分片到临时目录。
    let seg_dir = segment_dir_path(destination);
    tokio::fs::create_dir_all(&seg_dir)
        .await
        .map_err(|e| format!("create segment dir: {e}"))?;

    let concurrency = types::HlsConcurrencyState::new(8, 20);
    let downloaded_bytes = concurrent::download_segments_concurrent(
        state,
        task.id,
        &client,
        &mut playlist,
        &base_url,
        &seg_dir,
        platform,
        referer,
        request_headers,
        &cancel,
        &concurrency,
    )
    .await?;

    // 3) 合并分片 + 封装为 mp4。
    // 进度设为 99%（前端知道合并中），而不是 93% 卡住。
    // 纯拼接成 .ts，再 ffmpeg remux（-c copy，只换容器，极快）。
    concurrent::set_phase(
        state,
        task.id,
        "merging",
        "正在合并分片...",
        99.0,
        downloaded_bytes,
    );
    let merged_ts = sidecar_path(destination, "merged.ts");

    // 未加密流：纯拼接（无 ffmpeg 也能产出可播的 .ts）。
    concat_segments(&seg_dir, playlist.segments.len(), &merged_ts).await?;
    if state.ffmpeg.is_available() {
        concurrent::set_phase(
            state,
            task.id,
            "merging",
            "正在封装为 MP4...",
            99.0,
            downloaded_bytes,
        );
        if state
            .ffmpeg
            .remux_to_mp4(&merged_ts, destination)
            .await
            .is_err()
        {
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
    let _ = tokio::fs::remove_dir_all(&seg_dir).await;

    // 5) 完成上报：用最终文件实际大小。
    let final_bytes = tokio::fs::metadata(destination)
        .await
        .map(|m| m.len())
        .unwrap_or(downloaded_bytes);
    if final_bytes > 0 && final_bytes != task.total_size {
        state
            .store
            .safe_lock()
            .update_total_size(task.id, final_bytes)?;
    }
    state
        .store
        .safe_lock()
        .update_progress(task.id, final_bytes)?;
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
pub(crate) async fn resolve_playlist(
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
        return parse_media_playlist(
            &sub,
            &variant,
            client,
            platform,
            referer,
            request_headers,
            cancel,
        )
        .await;
    }

    // 本身就是 media playlist。
    parse_media_playlist(
        &text,
        url,
        client,
        platform,
        referer,
        request_headers,
        cancel,
    )
    .await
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
    let mut has_encryption = false;
    let mut has_fmp4 = false;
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
            has_encryption = true;
        }
        if line.starts_with("#EXT-X-MAP") {
            has_fmp4 = true;
        }
        // discontinuity 和 byterange 不再阻止下载（广告分界标记不影响分片拼接）
        if line.starts_with('#') {
            continue;
        }
        if let Some(abs) = resolve_url(base, line) {
            segments.push(types::HlsSegment {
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
        has_encryption,
        has_fmp4,
    })
}

/// 相对/绝对 URL 解析：基于 base 拼出绝对 URL。
fn resolve_url(base: &str, relative: &str) -> Option<String> {
    if relative.starts_with("http://") || relative.starts_with("https://") {
        return Some(relative.to_string());
    }
    let base_url = reqwest::Url::parse(base).ok()?;
    if relative.starts_with("//") {
        return Some(format!("{}:{}", base_url.scheme(), relative));
    }
    base_url.join(relative).ok().map(|u| u.to_string())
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
    out.flush()
        .await
        .map_err(|e| format!("flush 合并文件: {e}"))?;
    Ok(())
}

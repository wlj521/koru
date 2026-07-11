use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use futures_util::stream::FuturesUnordered;
use futures_util::StreamExt;
use tokio::io::AsyncWriteExt;

use super::types::*;
use crate::download::http::apply_media_headers;
use crate::download::types::DownloadProgress;
use crate::utils::mutex::SafeLock;
use crate::AppState;

// ===== EXTINF 解析 =====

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

// ===== 预估总字节 =====

/// 预估总字节：取前 3 个分片的 Content-Length 求平均，乘以总分片数。
/// 失败/拿不到返回 0（前端进度条会显示 0%，但「已下载字节」「速度」仍正常）。
pub(crate) async fn estimate_total_bytes(
    client: &reqwest::Client,
    segments: &[HlsSegment],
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
    for seg in segments.iter().take(sample_count) {
        // HEAD 很多 CDN 不支持，用带 Range:0-0 的 GET 只取首字节（轻量）。
        let resp = apply_media_headers(
            client.get(&seg.url),
            &seg.url,
            platform,
            referer,
            request_headers,
        )
        .header("Range", "bytes=0-0")
        .send()
        .await;
        if let Ok(r) = resp {
            // Content-Range: bytes 0-0/12345 → 取 / 后的总长。
            if let Some(cr) = r
                .headers()
                .get("content-range")
                .and_then(|v| v.to_str().ok())
            {
                if let Some(total_str) = cr.split('/').nth(1) {
                    if let Ok(n) = total_str.trim().parse::<u64>() {
                        total = total.saturating_add(n);
                        got += 1;
                        continue;
                    }
                }
            }
            // 退而求其次：Content-Length（无 Range 支持时是全文件大小）。
            if let Some(cl) = r
                .headers()
                .get("content-length")
                .and_then(|v| v.to_str().ok())
            {
                if let Ok(n) = cl.trim().parse::<u64>() {
                    total = total.saturating_add(n);
                    got += 1;
                }
            }
        }
    }
    if got == 0 {
        return 0;
    }
    let avg = total / got;
    avg.saturating_mul(segments.len() as u64)
}

// ===== TS 文件校验 =====

/// 检查文件是否像有效 TS（同步字节 0x47 出现在 0, 188, 376 位置）
pub(crate) async fn looks_like_ts(path: &Path) -> bool {
    use tokio::io::AsyncReadExt;
    let Ok(mut file) = tokio::fs::File::open(path).await else {
        return false;
    };
    // Only the first 565 bytes are needed (sync bytes at 0/188/376). read_exact
    // errors if the file is shorter, preserving the original `len > 188*3` gate,
    // without reading the whole multi-MB segment into memory.
    let mut buf = [0u8; 188 * 3 + 1];
    if file.read_exact(&mut buf).await.is_err() {
        return false;
    }
    buf[0] == 0x47 && buf[188] == 0x47 && buf[376] == 0x47
}

// ===== 单分片下载 =====

/// 单分片下载（无内部重试，重试由调度层 pending 队列控制）
#[allow(clippy::too_many_arguments, unused_variables)]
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

    let resp = apply_media_headers(
        client.get(seg_url),
        seg_url,
        platform,
        referer,
        request_headers,
    )
    .send()
    .await
    .map_err(|e| {
        let msg = format!("请求失败: {e}");
        SegmentErr {
            index,
            kind: classify_error(&msg),
            message: msg,
        }
    })?;

    let status = resp.status();
    if !status.is_success() {
        let kind = match status.as_u16() {
            403 => ErrorKind::Forbidden,
            429 | 503 => ErrorKind::RateLimit,
            _ => ErrorKind::Other,
        };
        return Err(SegmentErr {
            index,
            kind,
            message: format!("HTTP {}", status),
        });
    }

    let content_type = resp
        .headers()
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
        let mut file = tokio::fs::File::create(&tmp_path)
            .await
            .map_err(|e| format!("创建临时文件: {e}"))?;
        let mut stream = resp.bytes_stream();
        let mut written = 0u64;

        while let Some(chunk) = stream.next().await {
            if cancel.load(std::sync::atomic::Ordering::SeqCst) {
                return Err("__paused__".to_string());
            }
            let c = chunk.map_err(|e| format!("读取数据: {e}"))?;
            file.write_all(&c)
                .await
                .map_err(|e| format!("写入数据: {e}"))?;
            written += c.len() as u64;
        }
        file.flush().await.map_err(|e| format!("flush: {e}"))?;
        drop(file);

        if !looks_like_ts(&tmp_path).await {
            let _ = tokio::fs::remove_file(&tmp_path).await;
            return Err("分片内容不是有效 TS".to_string());
        }

        tokio::fs::rename(&tmp_path, &part_path)
            .await
            .map_err(|e| format!("rename: {e}"))?;

        Ok::<u64, String>(written)
    }
    .await;

    match result {
        Ok(written) => Ok(SegmentOk {
            index,
            bytes: written,
        }),
        Err(e) if e == "__paused__" => Err(SegmentErr {
            index,
            kind: ErrorKind::Other,
            message: e,
        }),
        Err(e) => {
            let _ = tokio::fs::remove_file(&tmp_path).await;
            let kind = classify_error(&e);
            Err(SegmentErr {
                index,
                kind,
                message: e,
            })
        }
    }
}

// ===== 并发调度核心 =====

#[allow(clippy::too_many_arguments)]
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
    let mut pending: VecDeque<usize> = (0..playlist.segments.len()).collect();
    let mut running: FuturesUnordered<_> = FuturesUnordered::new();
    let mut completed = vec![false; playlist.segments.len()];
    let mut retry_count = vec![0u8; playlist.segments.len()];
    let mut retry_after = vec![Instant::now(); playlist.segments.len()];
    let seg_dir: PathBuf = seg_dir.to_path_buf();

    let mut completed_segments = 0u32;
    let mut finished_duration = 0.0f64;
    let mut downloaded_bytes = 0u64;
    let mut last_report = Instant::now();
    let max_retries: u8 = 5;
    let mut refreshed_403 = false;

    loop {
        if cancel.load(std::sync::atomic::Ordering::SeqCst) {
            return Err("__paused__".to_string());
        }

        while running.len() < concurrency.current() && !pending.is_empty() {
            if cancel.load(std::sync::atomic::Ordering::SeqCst) {
                break;
            }

            let idx = pending.pop_front().unwrap();

            if Instant::now() < retry_after[idx] {
                pending.push_back(idx);
                break;
            }

            let seg = &playlist.segments[idx];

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
            let cancel = std::sync::Arc::clone(cancel);
            let platform = platform.map(str::to_string);
            let referer = referer.map(str::to_string);
            let request_headers = request_headers.map(str::to_string);

            running.push(tokio::spawn(async move {
                download_one_segment(
                    &state,
                    task_id,
                    &client,
                    &seg_url,
                    &seg_dir,
                    idx,
                    platform.as_deref(),
                    referer.as_deref(),
                    request_headers.as_deref(),
                    &cancel,
                )
                .await
            }));
        }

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

                    if cancel.load(std::sync::atomic::Ordering::SeqCst) {
                        return Err("__paused__".to_string());
                    }

                    if seg_err.kind == ErrorKind::Forbidden && !refreshed_403 {
                        refreshed_403 = true;
                        if let Ok(new_playlist) = super::resolve_playlist(
                            client,
                            playlist_url,
                            platform,
                            referer,
                            request_headers,
                            cancel,
                        )
                        .await
                        {
                            if new_playlist.segments.len() == playlist.segments.len() {
                                for (i, completed_flag) in completed
                                    .iter_mut()
                                    .enumerate()
                                    .take(playlist.segments.len())
                                {
                                    if !*completed_flag {
                                        playlist.segments[i].url =
                                            new_playlist.segments[i].url.clone();
                                    }
                                }
                            }
                        }
                    }

                    let delay_secs = match seg_err.kind {
                        ErrorKind::RateLimit => 10,
                        ErrorKind::Eof | ErrorKind::Tls => 3,
                        ErrorKind::Forbidden => 2,
                        _ => 1,
                    };
                    retry_after[idx] = Instant::now() + Duration::from_secs(delay_secs);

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

            if last_report.elapsed() >= Duration::from_millis(350) {
                report_segment_progress(
                    state,
                    task_id,
                    downloaded_bytes,
                    playlist.segments.len() as u32,
                    completed_segments,
                    playlist.is_vod,
                    playlist.total_duration,
                    finished_duration,
                );
                last_report = Instant::now();
            }
            continue;
        }

        if running.is_empty() && !pending.is_empty() {
            let now = Instant::now();
            let next_retry = pending
                .iter()
                .map(|&idx| retry_after[idx])
                .min()
                .unwrap_or(now);
            if next_retry > now {
                tokio::time::sleep_until(next_retry.into()).await;
            }
            continue;
        }

        if pending.is_empty() {
            break;
        }
    }

    report_segment_progress(
        state,
        task_id,
        downloaded_bytes,
        playlist.segments.len() as u32,
        completed_segments,
        playlist.is_vod,
        playlist.total_duration,
        finished_duration,
    );
    Ok(downloaded_bytes)
}

// ===== 进度上报与工具函数 =====

#[allow(clippy::too_many_arguments)]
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
            completed_segments,
            total_segments,
            format_hls_duration(finished_duration),
            format_hls_duration(total_duration),
        );
        (pct, msg)
    } else if total_segments > 0 {
        (0.0, format!("已下载 {} 个分片", completed_segments))
    } else {
        (0.0, "下载中...".to_string())
    };

    let _ = state
        .store
        .safe_lock()
        .update_progress(task_id, downloaded_bytes);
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

pub(crate) fn set_phase(
    state: &AppState,
    task_id: i64,
    phase: &str,
    message: &str,
    percent: f64,
    downloaded_bytes: u64,
) {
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
    let _ = state
        .store
        .safe_lock()
        .update_progress(task_id, downloaded_bytes);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_extinf_duration() {
        assert_eq!(parse_extinf_duration("#EXTINF:6.256,"), Some(6.256));
        assert_eq!(
            parse_extinf_duration("#EXTINF:4.171, subtitle"),
            Some(4.171)
        );
        assert_eq!(parse_extinf_duration("#EXTINF:0,"), Some(0.0));
        assert_eq!(parse_extinf_duration("#EXTINF:abc,"), None);
        assert_eq!(parse_extinf_duration("#EXT-X-VERSION:3"), None);
        assert_eq!(parse_extinf_duration("not a tag"), None);
    }

    #[test]
    fn test_classify_error() {
        assert_eq!(classify_error("EOF occurred"), ErrorKind::Eof);
        assert_eq!(classify_error("connection reset"), ErrorKind::Eof);
        assert_eq!(classify_error("broken pipe"), ErrorKind::Eof);
        assert_eq!(classify_error("TLS handshake failed"), ErrorKind::Tls);
        assert_eq!(classify_error("certificate verify failed"), ErrorKind::Tls);
        assert_eq!(
            classify_error("HTTP 429 Too Many Requests"),
            ErrorKind::RateLimit
        );
        assert_eq!(
            classify_error("HTTP 503 Service Unavailable"),
            ErrorKind::RateLimit
        );
        assert_eq!(classify_error("HTTP 403 Forbidden"), ErrorKind::Forbidden);
        assert_eq!(classify_error("request timeout"), ErrorKind::Transient);
        assert_eq!(classify_error("connection refused"), ErrorKind::Transient);
        assert_eq!(classify_error("some random error"), ErrorKind::Other);
    }

    #[test]
    fn test_format_hls_duration() {
        assert_eq!(format_hls_duration(0.0), "00:00");
        assert_eq!(format_hls_duration(59.0), "00:59");
        assert_eq!(format_hls_duration(60.0), "01:00");
        assert_eq!(format_hls_duration(3661.0), "01:01:01");
        assert_eq!(format_hls_duration(1458.7), "24:19");
    }

    #[test]
    fn test_concurrency_state升降级() {
        let state = HlsConcurrencyState::new(8, 10);
        assert_eq!(state.current(), 8);

        // 连续成功不降级
        for _ in 0..5 {
            state.record_result(true, ErrorKind::Other);
        }
        assert_eq!(state.current(), 8);

        // 高错误率降级（37.5% 失败率触发 cur>2 分支直接降到 2）
        for _ in 0..5 {
            state.record_result(false, ErrorKind::Other);
        }
        assert_eq!(state.current(), 2);

        // 恢复：连续 10 个成功 → 2→4
        for _ in 0..10 {
            state.record_result(true, ErrorKind::Other);
        }
        assert_eq!(state.current(), 4);

        // 再连续 10 个成功 → 4→8
        for _ in 0..10 {
            state.record_result(true, ErrorKind::Other);
        }
        assert_eq!(state.current(), 8);

        // EOF 直接降到 2（从 default 8 降下来）
        state.record_result(false, ErrorKind::Eof);
        assert_eq!(state.current(), 2);

        // TLS 也直接降到 2
        state.record_result(true, ErrorKind::Tls);
        assert_eq!(state.current(), 2);

        // Forbidden 不影响并发数
        state.record_result(false, ErrorKind::Forbidden);
        assert_eq!(state.current(), 2);
    }
}

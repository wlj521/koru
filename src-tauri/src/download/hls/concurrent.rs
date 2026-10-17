use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use aes::cipher::{BlockDecrypt, KeyInit};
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
    encryption_key: Option<&Vec<u8>>,
    encryption_iv: Option<&String>,
    // EXT-X-BYTERANGE 区间；多个分片共享同一 URL 时只取对应字节段。
    byte_range: Option<(u64, u64)>,
) -> Result<SegmentOk, SegmentErr> {
    let part_path = seg_dir.join(format!("{:06}.ts", index));
    let tmp_path = seg_dir.join(format!("{:06}.ts.part", index));

    // 断点续传：文件存在 + TS 同步字节校验
    if let Ok(meta) = tokio::fs::metadata(&part_path).await {
        if meta.len() > 188 * 3 && looks_like_ts(&part_path).await {
            return Ok(SegmentOk { index, bytes: 0 });
        }
    }

    let request = apply_media_headers(
        client.get(seg_url),
        seg_url,
        platform,
        referer,
        request_headers,
    );
    let request = match byte_range {
        Some((offset, length)) => request.header(
            reqwest::header::RANGE,
            format!("bytes={}-{}", offset, offset + length - 1),
        ),
        None => request,
    };
    let resp = request.send().await.map_err(|e| {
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
        let mut stream = resp.bytes_stream();

        // 加密流：需完整密文才能解密，先缓冲再解密写入；
        // 非加密流：边收边写，不整段驻留内存。
        let written = if let Some(key) = encryption_key {
            let mut buf = Vec::new();
            while let Some(chunk) = stream.next().await {
                if cancel.load(std::sync::atomic::Ordering::SeqCst) {
                    return Err(crate::download::types::paused_error());
                }
                buf.extend_from_slice(&chunk.map_err(|e| format!("读取数据: {e}"))?);
            }
            let data = decrypt_aes128_cbc(&buf, key, encryption_iv, index)?;
            let mut file = tokio::fs::File::create(&tmp_path)
                .await
                .map_err(|e| format!("创建临时文件: {e}"))?;
            file.write_all(&data)
                .await
                .map_err(|e| format!("写入数据: {e}"))?;
            file.flush().await.map_err(|e| format!("flush: {e}"))?;
            data.len() as u64
        } else {
            let mut file = tokio::fs::File::create(&tmp_path)
                .await
                .map_err(|e| format!("创建临时文件: {e}"))?;
            let mut written = 0u64;
            while let Some(chunk) = stream.next().await {
                if cancel.load(std::sync::atomic::Ordering::SeqCst) {
                    return Err(crate::download::types::paused_error());
                }
                let c = chunk.map_err(|e| format!("读取数据: {e}"))?;
                file.write_all(&c).await.map_err(|e| format!("写入数据: {e}"))?;
                written += c.len() as u64;
            }
            file.flush().await.map_err(|e| format!("flush: {e}"))?;
            written
        };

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
        Err(e) if e == crate::download::types::PAUSED_ERROR => Err(SegmentErr {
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
    encryption_key: &Option<Vec<u8>>,
    encryption_iv: &Option<String>,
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
            return Err(crate::download::types::paused_error());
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
            let key = encryption_key.clone();
            let iv_hex = encryption_iv.clone();
            let byte_range = seg.byte_range;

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
                    key.as_ref(),
                    iv_hex.as_ref(),
                    byte_range,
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
                        return Err(crate::download::types::paused_error());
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

    {
        let store = state.store.safe_lock();
        let _ = store.update_progress(task_id, downloaded_bytes);
        // 动态估算总大小：按"已下载字节 / 已完成时长 × 总时长"外推，让前端"文件大小"
        // 随下载收敛到真实值。这样 已下载/文件大小 == 已完成时长/总时长 == 进度条百分比，
        // 三者自洽，消除静态估算与实际不符导致的"进度不准"。
        if is_vod && finished_duration > 0.0 && total_duration > 0.0 && downloaded_bytes > 0 {
            let dynamic_total =
                (downloaded_bytes as f64 / finished_duration * total_duration).round() as u64;
            let _ = store.update_total_size(task_id, dynamic_total);
        }
    }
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

// ===== AES-128-CBC 解密（HLS 加密分片）=====

/// AES-128-CBC 解密 HLS 分片（IV 规则见 [`compute_segment_iv`]）。
fn decrypt_aes128_cbc(
    data: &[u8],
    key: &[u8],
    iv_hex: Option<&String>,
    segment_index: usize,
) -> Result<Vec<u8>, String> {
    if key.len() != 16 {
        return Err(format!("加密密钥长度异常: {}（应为 16）", key.len()));
    }
    if !data.len().is_multiple_of(16) {
        return Err(format!("加密分片大小不是 16 的倍数: {}", data.len()));
    }
    if data.is_empty() {
        return Ok(Vec::new());
    }

    let iv = compute_segment_iv(iv_hex.map(|s| s.as_str()), segment_index)?;

    // CBC 模式手动解密：逐块 AES 解密 + XOR 前一个密文块
    let key_arr: [u8; 16] = key[..16].try_into().unwrap();
    let aes_cipher = aes::Aes128::new(&key_arr.into());

    let mut plaintext = vec![0u8; data.len()];
    let mut prev_ciphertext = iv;

    for (i, chunk) in data.chunks(16).enumerate() {
        let mut ciphertext_block = [0u8; 16];
        ciphertext_block.copy_from_slice(chunk);

        // AES 解密当前密文块（decrypt_block 接受 &mut [u8; 16] 通过 Into 转换）
        let mut block_arr = ciphertext_block;
        aes_cipher.decrypt_block((&mut block_arr).into());

        // XOR 前一个密文块（CBC 模式）
        let out_start = i * 16;
        for j in 0..16 {
            plaintext[out_start + j] = block_arr[j] ^ prev_ciphertext[j];
        }
        prev_ciphertext = ciphertext_block;
    }

    // PKCS7 去填充
    strip_pkcs7(&plaintext)
}

/// 计算 HLS 分片的 AES-128-CBC 解密 IV（RFC 8216 §5.2）。
///
/// - m3u8 的 `#EXT-X-KEY` 提供了 IV → 所有分片直接使用该 IV，**不做任何 XOR**。
/// - 未提供 IV → 用分片媒体序号（这里即分片索引）作为 128-bit big-endian IV。
fn compute_segment_iv(iv_hex: Option<&str>, segment_index: usize) -> Result<[u8; 16], String> {
    let mut iv = [0u8; 16];
    match iv_hex {
        Some(hex) => {
            let hex = hex.trim().trim_start_matches("0x").trim_start_matches("0X");
            let decoded = hex::decode(hex).map_err(|e| format!("IV hex 解码失败: {e}"))?;
            let len = decoded.len().min(16);
            // 右对齐填入（IV 不足 16 字节时高位补 0）
            iv[16 - len..].copy_from_slice(&decoded[..len]);
        }
        None => {
            let idx_bytes = (segment_index as u64).to_be_bytes();
            iv[8..].copy_from_slice(&idx_bytes);
        }
    }
    Ok(iv)
}

/// PKCS7 去填充
fn strip_pkcs7(data: &[u8]) -> Result<Vec<u8>, String> {
    if data.is_empty() {
        return Ok(data.to_vec());
    }
    let pad = *data.last().ok_or("空数据")? as usize;
    if pad == 0 || pad > 16 || pad > data.len() {
        return Err(format!("无效 PKCS7 填充: {pad}"));
    }
    if data[data.len() - pad..].iter().any(|&b| b as usize != pad) {
        return Err("PKCS7 填充校验失败".to_string());
    }
    Ok(data[..data.len() - pad].to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compute_segment_iv_explicit() {
        // 有显式 IV：所有分片使用同一 IV，不受 index 影响（RFC 8216 §5.2）
        let iv_hex = "2518c308aafd82b74e492efacf50a7d7";
        let iv0 = compute_segment_iv(Some(iv_hex), 0).unwrap();
        let iv1 = compute_segment_iv(Some(iv_hex), 1).unwrap();
        let iv99 = compute_segment_iv(Some(iv_hex), 99).unwrap();
        assert_eq!(iv0, iv1);
        assert_eq!(iv0, iv99);
        assert_eq!(
            iv0,
            [
                0x25, 0x18, 0xc3, 0x08, 0xaa, 0xfd, 0x82, 0xb7, 0x4e, 0x49, 0x2e, 0xfa, 0xcf, 0x50,
                0xa7, 0xd7,
            ]
        );
        // 带 0x 前缀也应正确解析
        assert_eq!(
            compute_segment_iv(Some("0x2518c308aafd82b74e492efacf50a7d7"), 0).unwrap(),
            iv0
        );
    }

    #[test]
    fn test_compute_segment_iv_implicit() {
        // 无显式 IV：分片媒体序号作为 128-bit big-endian IV
        assert_eq!(compute_segment_iv(None, 0).unwrap(), [0u8; 16]);
        let mut expect1 = [0u8; 16];
        expect1[15] = 1;
        assert_eq!(compute_segment_iv(None, 1).unwrap(), expect1);
        let mut expect258 = [0u8; 16];
        expect258[14] = 1;
        expect258[15] = 2;
        assert_eq!(compute_segment_iv(None, 258).unwrap(), expect258);
    }

    #[test]
    fn test_decrypt_real_segment_first_block_is_ts_sync() {
        // 真实加密源（index=1 分片）：key + 显式 IV + 首个密文块，
        // 解密后应为有效 MPEG-TS：首字节 0x47（同步字节）。
        // 用固定 IV（正确）解出的首块第 16 字节为 0xff；旧的错误逻辑(IV XOR index)
        // 会得到 0xfe，因此这里同时锁定 0xff 以证明"显式 IV 不再 XOR 序号"。
        use aes::cipher::{BlockDecrypt, KeyInit};
        let key = hex::decode("03b6008d2747f3b2f4db5ca8788527ba").unwrap();
        let c0 = hex::decode("55254f35395c10c982df70d498ab8d37").unwrap();
        let iv = compute_segment_iv(Some("2518c308aafd82b74e492efacf50a7d7"), 1).unwrap();

        let key_arr: [u8; 16] = key.try_into().unwrap();
        let cipher = aes::Aes128::new(&key_arr.into());
        let mut block: [u8; 16] = c0.try_into().unwrap();
        cipher.decrypt_block((&mut block).into());
        for i in 0..16 {
            block[i] ^= iv[i];
        }
        assert_eq!(block[0], 0x47, "解密首字节应为 TS 同步字节 0x47");
        assert_eq!(
            block[15], 0xff,
            "固定 IV 解出的首块第 16 字节应为 0xff（openssl 参照）"
        );
    }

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

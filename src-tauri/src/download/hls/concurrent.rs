use std::collections::hash_map::DefaultHasher;
use std::collections::VecDeque;
use std::hash::{Hash, Hasher};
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

// ===== BYTERANGE 响应校验 =====

/// BYTERANGE 分片响应的可接受性校验。返回 Err 表示这次请求应当重试。
///
/// `#EXT-X-BYTERANGE` 的分片只是某个 URL 里的一段字节，只有 206 才说明服务器真的
/// 按 `Range` 返回了子区间。CDN 忽略 `Range` 时回的 200（整个文件）也算 `is_success`，
/// 旧逻辑会把它当成一个分片写进 `000123.ts` —— 完整 TS 能通过 `looks_like_ts`，
/// 最终拼出「整片重复 N 次」的产物，状态却是「已完成」。
///
/// `Content-Range` 存在时还要校验起点（格式 `bytes 1000-1999/50000`）；
/// 有些服务器不回这个头，此时只要状态码是 206 就放行。
fn check_byterange_response(
    status: u16,
    content_range: Option<&str>,
    offset: u64,
) -> Result<(), String> {
    if status != 206 {
        return Err(format!(
            "BYTERANGE 分片返回 HTTP {status}（应为 206 Partial Content），服务器可能忽略了 Range"
        ));
    }
    let Some(content_range) = content_range else {
        return Ok(());
    };
    // 形如 `bytes 1000-1999/50000`；range-unit 大小写不强制，这里不挑格式。
    let start = content_range
        .trim()
        .split_once(char::is_whitespace)
        .map(|(_, rest)| rest)
        .unwrap_or(content_range.trim())
        .split('-')
        .next()
        .and_then(|start| start.trim().parse::<u64>().ok())
        .ok_or_else(|| format!("Content-Range 无法解析: {content_range}"))?;
    if start != offset {
        return Err(format!(
            "Content-Range 起始字节 {start} 与请求的 offset {offset} 不一致: {content_range}"
        ));
    }
    Ok(())
}

// ===== BYTERANGE 写入上限 =====

/// BYTERANGE 分片单块允许写入的字节数。
///
/// 累计写入达到 `length` 后返回 0：调用方据此停止读取并丢弃多余字节，避免 CDN
/// 忽略 Range 时把整个文件写进一个分片。`limit == None` 表示不限（非 BYTERANGE 分片）。
fn byterange_write_len(chunk_len: usize, written: u64, limit: Option<u64>) -> usize {
    match limit {
        Some(length) => (chunk_len as u64).min(length.saturating_sub(written)) as usize,
        None => chunk_len,
    }
}

// ===== playlist 指纹（防止跨次续传复用错片）=====

/// 分片目录里的 playlist 指纹文件名。
const HLS_LAYOUT_FILE: &str = "hls.layout.txt";

/// 指纹里使用的 URL 身份哈希。
///
/// 只哈希 URL 的 path（丢掉 query/fragment）：带签名的 CDN 每次续传都会换
/// `?auth_key=...`/`?e=...` 之类的 query，整串参与哈希会导致指纹永远不一致、
/// 续传彻底失效。path 里通常带码率/分辨率目录，换清晰度或换源时会变，正是要检测的。
fn url_identity_hash(url: &str) -> u64 {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    let mut hasher = DefaultHasher::new();
    path.hash(&mut hasher);
    hasher.finish()
}

/// 当前 playlist 的指纹：片数 + 总时长（取整）+ 首尾分片 URL 哈希 + 是否加密。
///
/// 续传只看「`{:06}.ts` 存在 + 是有效 TS」是不够的：隔天再续时 master 可能选到
/// 另一个码率、CDN 可能重新签名/转码，旧分片会被当成新分片拼进去（错片、音画不同步，
/// 且状态显示已完成）。把指纹落盘，下次开始复用分片前比对，不一致就整目录重下。
fn playlist_fingerprint(
    segments: &[HlsSegment],
    total_duration: f64,
    has_encryption: bool,
) -> String {
    let head = segments
        .first()
        .map(|seg| url_identity_hash(&seg.url))
        .unwrap_or(0);
    let tail = segments
        .last()
        .map(|seg| url_identity_hash(&seg.url))
        .unwrap_or(0);
    format!(
        "v1 segments={} duration={} head={head:016x} tail={tail:016x} encrypted={}",
        segments.len(),
        total_duration.round() as i64,
        u8::from(has_encryption),
    )
}

fn layout_file_path(seg_dir: &Path) -> PathBuf {
    seg_dir.join(HLS_LAYOUT_FILE)
}

/// 读取上一次落盘的指纹；不存在或读失败都返回 `None`（视为「无法证明可复用」）。
async fn read_layout_fingerprint(seg_dir: &Path) -> Option<String> {
    let text = tokio::fs::read_to_string(layout_file_path(seg_dir))
        .await
        .ok()?;
    let trimmed = text.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

/// 复用旧分片前的目录准备：指纹一致才保留旧 `.ts`，否则整个目录清空重下。
///
/// 必须在任何「文件存在就算已下好」的判断之前执行（调用点在调度循环开始前），
/// 这样旧分片一定不会被当成新 playlist 的分片复用。
async fn prepare_segment_dir_for_reuse(seg_dir: &Path, fingerprint: &str) -> Result<(), String> {
    if read_layout_fingerprint(seg_dir).await.as_deref() == Some(fingerprint) {
        return Ok(());
    }
    let _ = tokio::fs::remove_dir_all(seg_dir).await;
    tokio::fs::create_dir_all(seg_dir)
        .await
        .map_err(|e| format!("create segment dir: {e}"))?;
    tokio::fs::write(layout_file_path(seg_dir), fingerprint)
        .await
        .map_err(|e| format!("write hls layout: {e}"))?;
    Ok(())
}

// ===== 断点续传的已有分片校验 =====

/// 断点续传时，已存在的 `{:06}.ts` 长度是否可接受（还要再过一遍 `looks_like_ts`）。
///
/// - 非 BYTERANGE：保持原语义（大于 3 个 TS 包）。
/// - BYTERANGE 未加密：区间长度就是文件长度，必须**精确相等** —— 旧逻辑在 CDN
///   忽略 Range 时会把整个文件落成这个分片，长度不符正是它的特征。
/// - BYTERANGE 加密：落盘的是解密后的明文，去 PKCS7 填充后必然比密文区间短，所以
///   用「不超过区间长度」判别（整文件明文会远超区间长度，仍会被挡掉）。
fn segment_size_acceptable(size: u64, byte_range: Option<(u64, u64)>, encrypted: bool) -> bool {
    match byte_range {
        Some((_, length)) if encrypted => size <= length,
        Some((_, length)) => size == length,
        None => size > 188 * 3,
    }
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
    // BYTERANGE 分片的预期字节数：写入硬上限与「是否完整」都以它为准。
    let expected_len = byte_range.map(|(_, length)| length);

    // 断点续传：文件存在 + 长度可接受 + TS 同步字节校验
    if let Ok(meta) = tokio::fs::metadata(&part_path).await {
        if segment_size_acceptable(meta.len(), byte_range, encryption_key.is_some())
            && looks_like_ts(&part_path).await
        {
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

    // BYTERANGE 分片必须真的是 206 + 对应区间，否则重试（见 check_byterange_response）。
    if let Some((offset, _)) = byte_range {
        let content_range = resp
            .headers()
            .get(reqwest::header::CONTENT_RANGE)
            .and_then(|v| v.to_str().ok());
        if let Err(message) = check_byterange_response(status.as_u16(), content_range, offset) {
            return Err(SegmentErr {
                index,
                kind: ErrorKind::Other,
                message,
            });
        }
    }

    let result = async {
        let mut stream = resp.bytes_stream();

            // 加密分片：整段缓冲密文后**原地**解密（见 decrypt_aes128_cbc_in_place），
            // 只保留一份缓冲区；非加密流：边收边写，不整段驻留内存。
            let written = if let Some(key) = encryption_key {
                let mut buf = Vec::new();
                while let Some(chunk) = stream.next().await {
                    if cancel.load(std::sync::atomic::Ordering::SeqCst) {
                        return Err(crate::download::types::paused_error());
                    }
                    buf.extend_from_slice(&chunk.map_err(|e| format!("读取数据: {e}"))?);
                }
                // BYTERANGE 的 length 是**密文**字节数（区间作用于 URL 资源），解密去 PKCS7
                // 填充后必然更短，所以这里校验密文长度，不能拿明文长度去比。
                if let Some(length) = expected_len {
                    if buf.len() as u64 != length {
                        return Err(format!("分片不完整(密文): {}/{length} 字节", buf.len()));
                    }
                }
                let mut data = decrypt_aes128_cbc_in_place(buf, key, encryption_iv, index)?;
                if let Some(length) = expected_len {
                    // BYTERANGE：CDN 忽略 Range 时 data 是整个文件，截断到本段长度。
                    data.truncate((data.len() as u64).min(length) as usize);
                }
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
                // BYTERANGE 硬上限：累计到 length 就停止读取，丢弃多余字节。
                let allowed = byterange_write_len(c.len(), written, expected_len);
                if allowed == 0 {
                    break;
                }
                let c = &c[..allowed];
                file.write_all(c)
                    .await
                    .map_err(|e| format!("写入数据: {e}"))?;
                written += c.len() as u64;
            }
            file.flush().await.map_err(|e| format!("flush: {e}"))?;
            // BYTERANGE 分片（未加密）：写入字节数必须恰好等于 length，缺字节说明这段
            // 没下全，交给上层重试，绝不能 rename 成正式分片。
            if let Some(length) = expected_len {
                if written != length {
                    return Err(format!("分片不完整: {written}/{length} 字节"));
                }
            }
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

    // 复用旧分片之前先确认它们属于「这一份 playlist」。
    // 没有指纹（首次下载 / 旧版本遗留）或指纹不一致（片数、时长、首尾 URL、加密标记
    // 变了）一律丢弃整个分片目录重下：宁可重下，也不能把上次的片拼进这次的内容里。
    let fingerprint = playlist_fingerprint(
        &playlist.segments,
        playlist.total_duration,
        playlist.has_encryption,
    );
    prepare_segment_dir_for_reuse(&seg_dir, &fingerprint).await?;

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
                // BYTERANGE 分片还要校验长度（挡住旧逻辑残留的「整文件」错片）。
                if segment_size_acceptable(meta.len(), seg.byte_range, encryption_key.is_some())
                    && looks_like_ts(&part_path).await
                    && !completed[idx]
                {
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
                                // 重签名后首尾 URL 可能整体换域/换 path（不只是换 query），
                                // 此时落盘指纹已过期：同步更新成刷新后的指纹，否则下次续传
                                // 会把这次刚下好、属于同一份 playlist 的分片全判为过期重下。
                                // 只在片数一致（结构没变）时更新——片数变了绝不能覆盖指纹，
                                // 那正是要检测的「换了内容」。
                                let refreshed = playlist_fingerprint(
                                    &playlist.segments,
                                    playlist.total_duration,
                                    playlist.has_encryption,
                                );
                                if refreshed != fingerprint {
                                    let _ =
                                        tokio::fs::write(layout_file_path(&seg_dir), &refreshed)
                                            .await;
                                }
                            }
                            // 片数不同（换码率/换源/live 追加分片）：不能把新 URL 按索引套到
                            // 已下载的旧分片上（那是错片），也不能清空正在并发写入的目录。
                            // 这里沿用原 playlist（已下分片仍有效、旧签名 URL 通常还在有效期内），
                            // 且**不**更新指纹，让下一次续传按「指纹不一致」整体重下。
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
    state.publish_task_progress(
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
    state.publish_task_progress(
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
///
/// **原地解密**：加密分片最长可达数十 MB，原先「密文 buf + 明文 Vec + 去填充再
/// `to_vec`」是 3 份完整数据，8 并发长分片下峰值数百 MB。这里复用入参缓冲区：
/// 加密块先读进 16 字节栈数组再写回，去填充只做 truncate，全程只有一份数据。
fn decrypt_aes128_cbc_in_place(
    mut data: Vec<u8>,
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
        return Ok(data);
    }

    let iv = compute_segment_iv(iv_hex.map(|s| s.as_str()), segment_index)?;
    let key_arr: [u8; 16] = key[..16].try_into().unwrap();
    let aes_cipher = aes::Aes128::new(&key_arr.into());

    let mut prev_ciphertext = iv;
    let blocks = data.len() / 16;
    for i in 0..blocks {
        let start = i * 16;
        let mut ciphertext_block = [0u8; 16];
        ciphertext_block.copy_from_slice(&data[start..start + 16]);

        let mut plain_block = ciphertext_block;
        aes_cipher.decrypt_block((&mut plain_block).into());
        for j in 0..16 {
            data[start + j] = plain_block[j] ^ prev_ciphertext[j];
        }
        prev_ciphertext = ciphertext_block;
    }

    // PKCS7 去填充：校验后直接截断，不再分配新 Vec。
    let pad = *data.last().ok_or("空数据")? as usize;
    if pad == 0 || pad > 16 || pad > data.len() {
        return Err(format!("无效 PKCS7 填充: {pad}"));
    }
    if data[data.len() - pad..].iter().any(|&b| b as usize != pad) {
        return Err("PKCS7 填充校验失败".to_string());
    }
    data.truncate(data.len() - pad);
    Ok(data)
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

#[cfg(test)]mod tests {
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

    // ===== BYTERANGE 响应校验 =====

    #[test]
    fn byterange_206_with_matching_content_range_is_accepted() {
        assert!(check_byterange_response(206, Some("bytes 1000-1999/50000"), 1000).is_ok());
        // 常见的单段形式（总长未知用 *）
        assert!(check_byterange_response(206, Some("bytes 0-99/*"), 0).is_ok());
        // range-unit 大小写不强制，别因为 "BYTES" 就误判为重试
        assert!(check_byterange_response(206, Some("BYTES 1000-1999/50000"), 1000).is_ok());
    }

    #[test]
    fn byterange_200_is_rejected() {
        // CDN 忽略 Range，返回整个文件 —— 旧逻辑会把整文件当分片写进去。
        let err = check_byterange_response(200, None, 0).unwrap_err();
        assert!(err.contains("200"), "错误信息应带实际状态码: {err}");
        let err = check_byterange_response(200, Some("bytes 0-49999/50000"), 1000).unwrap_err();
        assert!(err.contains("200"), "错误信息应带实际状态码: {err}");
    }

    #[test]
    fn byterange_206_with_wrong_offset_is_rejected() {
        let err = check_byterange_response(206, Some("bytes 0-999/50000"), 1000).unwrap_err();
        assert!(err.contains("1000"), "错误信息应包含请求 offset: {err}");
    }

    #[test]
    fn byterange_206_without_content_range_is_accepted() {
        // 有些服务器不回 Content-Range，只要确实是 206 就放行。
        assert!(check_byterange_response(206, None, 4096).is_ok());
    }

    #[test]
    fn byterange_unparsable_content_range_is_rejected() {
        // 头部存在但解析不了：无法证明是请求的那一段，保守重试。
        assert!(check_byterange_response(206, Some("garbage"), 0).is_err());
        assert!(check_byterange_response(206, Some("bytes x-y/z"), 0).is_err());
        assert!(check_byterange_response(206, Some("bytes 1000-"), 1000).is_ok());
    }

    // ===== 续传时已有分片的长度校验 =====

    #[test]
    fn segment_size_acceptable_matches_fragment_kind() {
        // 非 BYTERANGE：保持原语义（> 3 个 TS 包）
        assert!(segment_size_acceptable(565, None, false));
        assert!(!segment_size_acceptable(564, None, false));
        // BYTERANGE 未加密：必须精确等于区间长度
        assert!(segment_size_acceptable(1000, Some((0, 1000)), false));
        assert!(!segment_size_acceptable(999, Some((0, 1000)), false));
        // 旧逻辑落下「整个文件」时必须被挡掉
        assert!(!segment_size_acceptable(50000, Some((1000, 1000)), false));
        // BYTERANGE 加密：落盘是解密去填充后的明文，短于密文区间
        assert!(segment_size_acceptable(1000, Some((0, 1000)), true));
        assert!(segment_size_acceptable(990, Some((0, 1000)), true));
        assert!(!segment_size_acceptable(50000, Some((1000, 1000)), true));
    }

    // ===== BYTERANGE 写入上限 =====

    #[test]
    fn byterange_write_len_caps_at_remaining_bytes() {
        // 未到上限：整块写入
        assert_eq!(byterange_write_len(64, 0, Some(100)), 64);
        // 部分到上限：只写剩下的 40 字节，多余丢弃
        assert_eq!(byterange_write_len(64, 60, Some(100)), 40);
        // 已写满：0 → 调用方停止读取
        assert_eq!(byterange_write_len(64, 100, Some(100)), 0);
        assert_eq!(byterange_write_len(64, 200, Some(100)), 0);
        // 非 BYTERANGE 分片：不限
        assert_eq!(byterange_write_len(64, u64::MAX, None), 64);
    }

    // ===== playlist 指纹 =====

    fn test_segment(url: &str, duration: f64) -> HlsSegment {
        HlsSegment {
            url: url.to_string(),
            duration,
            byte_range: None,
        }
    }

    fn fingerprint_of(urls: &[&str], duration: f64, encrypted: bool) -> String {
        let segments: Vec<HlsSegment> = urls
            .iter()
            .map(|url| test_segment(url, duration / urls.len() as f64))
            .collect();
        playlist_fingerprint(&segments, duration, encrypted)
    }

    #[test]
    fn playlist_fingerprint_is_stable_for_same_playlist() {
        let urls = ["https://cdn/1080p/0.ts", "https://cdn/1080p/1.ts"];
        assert_eq!(
            fingerprint_of(&urls, 8.0, false),
            fingerprint_of(&urls, 8.0, false)
        );
    }

    #[test]
    fn playlist_fingerprint_changes_with_segment_count() {
        let a = fingerprint_of(&["https://cdn/0.ts", "https://cdn/1.ts"], 8.0, false);
        let b = fingerprint_of(&["https://cdn/0.ts"], 8.0, false);
        assert_ne!(a, b);
    }

    #[test]
    fn playlist_fingerprint_changes_with_head_or_tail_url() {
        let base = fingerprint_of(&["https://cdn/a/0.ts", "https://cdn/a/1.ts"], 8.0, false);
        let head = fingerprint_of(&["https://cdn/b/0.ts", "https://cdn/a/1.ts"], 8.0, false);
        let tail = fingerprint_of(&["https://cdn/a/0.ts", "https://cdn/b/1.ts"], 8.0, false);
        assert_ne!(base, head, "首片 URL 变化必须影响指纹");
        assert_ne!(base, tail, "尾片 URL 变化必须影响指纹");
    }

    #[test]
    fn playlist_fingerprint_changes_with_duration() {
        assert_ne!(
            fingerprint_of(&["https://cdn/0.ts"], 8.0, false),
            fingerprint_of(&["https://cdn/0.ts"], 9.0, false)
        );
    }

    #[test]
    fn playlist_fingerprint_changes_with_encryption_flag() {
        assert_ne!(
            fingerprint_of(&["https://cdn/0.ts"], 8.0, false),
            fingerprint_of(&["https://cdn/0.ts"], 8.0, true)
        );
    }

    #[test]
    fn playlist_fingerprint_ignores_signed_url_query() {
        // 带签名的 CDN 每次续传都会换 query；指纹必须忽略它，否则续传永远失效。
        assert_eq!(
            fingerprint_of(&["https://cdn/seg.ts?token=aaa&e=1"], 4.0, false),
            fingerprint_of(&["https://cdn/seg.ts?token=bbb&e=2"], 4.0, false)
        );
    }

    // ===== 分片目录复用前的指纹校验 =====

    fn test_runtime() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime")
    }

    fn temp_seg_dir(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!("koru_hls_layout_{tag}_{}", std::process::id()))
    }

    fn seed_seg_dir(dir: &Path, layout: Option<&str>) {
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir).expect("create segment dir");
        std::fs::write(dir.join("000000.ts"), b"old-segment").expect("write old segment");
        if let Some(layout) = layout {
            std::fs::write(dir.join(HLS_LAYOUT_FILE), layout).expect("write layout");
        }
    }

    #[test]
    fn matching_layout_fingerprint_keeps_existing_segments() {
        let rt = test_runtime();
        let dir = temp_seg_dir("match");
        let current = fingerprint_of(&["https://cdn/0.ts", "https://cdn/1.ts"], 8.0, false);
        seed_seg_dir(&dir, Some(&current));

        rt.block_on(prepare_segment_dir_for_reuse(&dir, &current))
            .expect("prepare segment dir");

        assert!(
            dir.join("000000.ts").exists(),
            "指纹一致时旧分片必须保留（续传）"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn mismatched_layout_fingerprint_discards_old_segments() {
        let rt = test_runtime();
        let dir = temp_seg_dir("mismatch");
        let old = fingerprint_of(&["https://cdn/0.ts", "https://cdn/1.ts"], 8.0, false);
        let new = fingerprint_of(&["https://cdn/0.ts", "https://cdn/1.ts"], 9.0, false);
        seed_seg_dir(&dir, Some(&old));

        rt.block_on(prepare_segment_dir_for_reuse(&dir, &new))
            .expect("prepare segment dir");

        assert!(
            !dir.join("000000.ts").exists(),
            "指纹不一致时旧分片必须丢弃"
        );
        assert_eq!(
            rt.block_on(read_layout_fingerprint(&dir)),
            Some(new),
            "应写入新指纹"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_layout_fingerprint_discards_old_segments() {
        // 升版前留下的分片没有指纹，无法证明属于当前 playlist → 重下。
        let rt = test_runtime();
        let dir = temp_seg_dir("missing");
        seed_seg_dir(&dir, None);

        rt.block_on(prepare_segment_dir_for_reuse(&dir, "v1 segments=1"))
            .expect("prepare segment dir");

        assert!(!dir.join("000000.ts").exists(), "无指纹时旧分片必须丢弃");
        assert_eq!(
            rt.block_on(read_layout_fingerprint(&dir)),
            Some("v1 segments=1".to_string())
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn in_place_decrypt_roundtrip_strips_padding() {
        use aes::cipher::{BlockEncrypt, KeyInit};

        // 手动做一次 CBC 加密，再走下载路径的原地解密，验证结果与 PKCS7 去填充。
        let key = hex::decode("000102030405060708090a0b0c0d0e0f").unwrap();
        let index = 3usize;
        let iv = compute_segment_iv(None, index).unwrap();
        let plaintext = b"koru hls aes in place".to_vec();
        let pad = 16 - (plaintext.len() % 16);
        let mut padded = plaintext.clone();
        padded.resize(padded.len() + pad, pad as u8);

        let key_arr: [u8; 16] = key.clone().try_into().unwrap();
        let cipher = aes::Aes128::new(&key_arr.into());
        let mut prev = iv;
        let mut ciphertext = Vec::with_capacity(padded.len());
        for block in padded.chunks(16) {
            let mut b = [0u8; 16];
            b.copy_from_slice(block);
            for j in 0..16 {
                b[j] ^= prev[j];
            }
            cipher.encrypt_block((&mut b).into());
            ciphertext.extend_from_slice(&b);
            prev = b;
        }

        let decrypted = decrypt_aes128_cbc_in_place(ciphertext, &key, None, index)
            .expect("in-place decrypt");
        assert_eq!(decrypted, plaintext);
    }
}

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use reqwest::header::RANGE;
use tokio::io::AsyncWriteExt;
use tokio::sync::Semaphore;

use crate::download::http::{
    apply_initial_media_range, apply_media_headers, get_file_info_with_headers, media_http_client,
    probe_range_support, send_media_request, should_retry_without_range, with_route_note,
};
use crate::download::types::*;
use crate::task::store::TaskRow;
use crate::utils::mutex::SafeLock;
use crate::utils::path::{
    ensure_free_space, part_file_path, segment_dir_path, segment_part_path, sidecar_path,
};
use crate::utils::url::{is_bilibili_media_url, is_bilibili_page_url, is_youtube_media_url};
use crate::AppState;

pub(crate) fn spawn_download(state: AppState, task_id: i64) -> Result<(), String> {
    // 一次性占位：判重与插入在同一把锁内完成，否则两个并发的 resume_task
    // 都能通过检查，于是同一任务被跑两份、同时写同一个 .part 文件。
    let cancel = Arc::new(AtomicBool::new(false));
    if !state.try_reserve_download(task_id, Arc::clone(&cancel)) {
        return Ok(());
    }

    let task = match state.store.safe_lock().get_task(task_id) {
        // 已完成：不需要下载，占位回滚
        Ok(Some(task)) if task.status == TaskStatus::Completed => {
            state.finish_download(task_id);
            return Ok(());
        }
        Ok(Some(task)) => task,
        Ok(None) => {
            state.finish_download(task_id);
            return Err(format!("task {task_id} not found"));
        }
        Err(error) => {
            state.finish_download(task_id);
            return Err(error);
        }
    };

    let task_state = state.clone();
    let handle = tauri::async_runtime::spawn(async move {
        // 占位之后、真正开跑之前可能已被删除/暂停：直接收尾，不要再 mark_downloading。
        if cancel.load(Ordering::SeqCst) {
            task_state.finish_download(task_id);
            return;
        }
        let result = run_download_task(task_state.clone(), task, Arc::clone(&cancel)).await;
        task_state.finish_download(task_id);

        if let Err(error) = result {
            let _ = task_state.store.safe_lock().mark_failed(task_id, &error);
        }
        task_state.emit_tasks_changed();
    });
    // 登记 JoinHandle，删除/退出时才能等任务真正退出再动文件。
    state.attach_download_handle(task_id, handle);

    Ok(())
}

/// 把下载函数的返回值翻译成最终结果。
///
/// 关键点：`Err(PAUSED_ERROR)` 是"用户暂停"，必须映射成 `DownloadResult::Paused`，
/// 而不是当成失败上抛——否则暂停会被 `mark_failed` 写成"下载失败"。
fn classify_download_outcome(
    outcome: Result<DownloadResult, String>,
) -> Result<DownloadResult, String> {
    match outcome {
        Ok(result) => Ok(result),
        Err(error) if error == crate::download::types::PAUSED_ERROR => Ok(DownloadResult::Paused),
        Err(error) => Err(error),
    }
}

pub(crate) async fn run_download_task(
    state: AppState,
    task: TaskRow,
    cancel: Arc<AtomicBool>,
) -> Result<(), String> {
    state.store.safe_lock().mark_downloading(task.id)?;

    let destination = crate::utils::path::task_file_path(&task);
    let cancel_for_subs = Arc::clone(&cancel);
    // HLS / ffmpeg 等路径用 `Err(PAUSED_ERROR)` 表示"用户暂停"。不在这里翻译的话，
    // 暂停会被 spawn_download 的通用 Err 分支 mark_failed，前端显示"下载失败"。
    let outcome = if is_youtube_stream_pair_task(&task) {
        crate::download::platforms::download_youtube_stream_pair(
            &state,
            &task,
            &destination,
            cancel,
        )
        .await
    } else if matches!(task.platform.as_deref(), Some("youtube")) && is_youtube_media_url(&task.url)
    {
        download_direct_file(&state, &task, &destination, cancel).await
    } else if matches!(task.platform.as_deref(), Some("youtube")) {
        crate::download::ytdlp::download_youtube_with_yt_dlp(&state, &task, &destination, cancel)
            .await
    } else if is_bilibili_stream_pair_task(&task) {
        crate::download::platforms::download_bilibili_stream_pair(
            &state,
            &task,
            &destination,
            cancel,
        )
        .await
    } else if is_bilibili_page_task(&task) {
        crate::download::platforms::download_bilibili_dash(&state, &task, &destination, cancel)
            .await
    } else if crate::download::hls::is_hls_task(&task) {
        // m3u8 / HLS：交给 ffmpeg 拉分片并合并成 mp4（支持 master playlist 与 AES-128）
        crate::download::hls::download_hls_with_ffmpeg(&state, &task, &destination, cancel).await
    } else if crate::download::dash::is_dash_task(&task) {
        // 通用 DASH：ffmpeg 解析 MPD，拉取音视频轨道并封装成 mp4
        crate::download::dash::download_dash_with_ffmpeg(&state, &task, &destination, cancel).await
    } else if matches!(task.platform.as_deref(), Some("tiktok")) {
        crate::download::ytdlp::download_tiktok_with_yt_dlp(&state, &task, &destination, cancel)
            .await
    } else {
        // 通用兜底：直连 HTTP 下载（适用于扩展已提取到直链的场景）
        download_direct_file(&state, &task, &destination, cancel).await
    };

    let result = classify_download_outcome(outcome)?;

    // YouTube 字幕已由 yt-dlp 处理（--write-subs --convert-subs srt），跳过自定义下载
    let yt_dlp_handled_subs = matches!(task.platform.as_deref(), Some("youtube"));

    if let DownloadResult::Completed(_) = &result {
        if !yt_dlp_handled_subs {
            download_task_subtitles(
                task.subtitle_urls.as_deref(),
                task.subtitle_langs.as_deref(),
                &destination,
                &cancel_for_subs,
            )
            .await;
        }
    }

    match result {
        DownloadResult::Completed(downloaded_size) => {
            let store = state.store.safe_lock();
            store.mark_completed(task.id, downloaded_size)?;
            // 完成后登记到 /serve 白名单，播放器才读得到
            drop(store);
            state.allow_servable(&destination);
        }
        DownloadResult::Paused => state.store.safe_lock().mark_paused(task.id)?,
    }

    Ok(())
}

/// 单任务直连下载：进度从 0 开始，total_size 就是整个文件大小。
///
/// 注意：本函数与下面的 `download_media_to_file` 结构相似但不是重复代码，
/// 差异在于**进度语义**——后者是「一个大任务里的某一路流」（例如 B站 DASH 的
/// 视频流/音频流），进度要叠加 `progress_offset`，total_size 是整体大小。
/// 直接合并会让这两套语义纠缠在一起，改动前请先补上覆盖两条路径的测试。
pub(crate) async fn download_direct_file(
    state: &AppState,
    task: &TaskRow,
    destination: &Path,
    cancel: Arc<AtomicBool>,
) -> Result<DownloadResult, String> {
    let url = crate::utils::url::normalize_media_url(&task.url);
    if let Some(parent) = destination.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("create download directory: {e}"))?;
    }

    let client = media_http_client()?;
    let info = get_file_info_with_headers(
        &client,
        &url,
        task.platform.as_deref(),
        task.referer.as_deref(),
        task.request_headers.as_deref(),
    )
    .await
    .unwrap_or(FileInfo {
        size: task.total_size,
        accept_ranges: false,
        mime_type: task.mime_type.clone(),
    });
    let known_total = if info.size > 0 {
        info.size
    } else {
        task.total_size
    };
    if known_total != task.total_size {
        state
            .store
            .safe_lock()
            .update_total_size(task.id, known_total)?;
    }

    let part_path = part_file_path(destination);
    let segment_dir = segment_dir_path(destination);
    let segment_count = if known_total > 0 {
        task.segments.max(choose_segment_count(known_total))
    } else {
        task.segments
    };
    let accepts_ranges = if known_total > 0 && segment_count > 1 {
        probe_range_support(
            &client,
            &url,
            task.platform.as_deref(),
            task.referer.as_deref(),
            task.request_headers.as_deref(),
        )
        .await
        .unwrap_or(info.accept_ranges)
    } else {
        info.accept_ranges
    };
    if segment_count != task.segments {
        state
            .store
            .safe_lock()
            .update_segments(task.id, segment_count)?;
    }
    let has_single_part = tokio::fs::metadata(&part_path).await.is_ok();
    let has_segment_parts = tokio::fs::metadata(&segment_dir).await.is_ok();
    if known_total > 0
        && accepts_ranges
        && segment_count > 1
        && (!has_single_part || has_segment_parts)
    {
        return download_segmented_file(
            state,
            task,
            client,
            &url,
            task.platform.as_deref(),
            task.referer.as_deref(),
            task.request_headers.as_deref(),
            destination,
            known_total,
            segment_count,
            0,
            cancel,
        )
        .await;
    }

    let existing_size = tokio::fs::metadata(&part_path)
        .await
        .map(|meta| meta.len())
        .unwrap_or(0);
    let mut resume_from = if accepts_ranges && existing_size > 0 {
        existing_size
    } else {
        0
    };

    if known_total > 0 && resume_from >= known_total {
        if cancel.load(Ordering::SeqCst) {
            // 用户在上报进度期间点了暂停：保留 .part，恢复时仍走这个分支。
            return Ok(DownloadResult::Paused);
        }
        finalize_part_file(&part_path, destination).await?;
        if let Err(error) = maybe_finalize_audio_output(state, task, destination, &cancel).await {
            if error == PAUSED_ERROR {
                // 提取还没替换目标文件，destination 仍是原始下载内容：
                // 回滚成 .part，恢复时不用重下整个文件。
                let _ = tokio::fs::rename(destination, &part_path).await;
            }
            return Err(error);
        }
        return Ok(DownloadResult::Completed(known_total));
    }

    // 空间预检：宁可提前给出"磁盘不足"，也不要让下载/合并跑到一半才失败。
    if known_total > 0 {
        ensure_free_space(destination, known_total.saturating_sub(existing_size))?;
    }

    let mut response = send_media_request(&client, "download request failed", &url, |client| {
        apply_initial_media_range(
            apply_media_headers(
                client.get(&url),
                &url,
                task.platform.as_deref(),
                task.referer.as_deref(),
                task.request_headers.as_deref(),
            ),
            &url,
            resume_from,
        )
    })
    .await?;
    let mut status = response.status();
    if should_retry_without_range(&url, status) {
        resume_from = 0;
        response = send_media_request(&client, "download retry failed", &url, |client| {
            apply_media_headers(
                client.get(&url),
                &url,
                task.platform.as_deref(),
                task.referer.as_deref(),
                task.request_headers.as_deref(),
            )
        })
        .await?;
        status = response.status();
    }
    if resume_from > 0 && status != reqwest::StatusCode::PARTIAL_CONTENT {
        resume_from = 0;
    }
    if !status.is_success() && status != reqwest::StatusCode::PARTIAL_CONTENT {
        return Err(with_route_note(format!("download got HTTP {status}")));
    }

    let response_len = response.content_length().unwrap_or(0);
    let total_size = if known_total > 0 {
        known_total
    } else {
        resume_from + response_len
    };
    if total_size > 0 && total_size != task.total_size {
        state
            .store
            .safe_lock()
            .update_total_size(task.id, total_size)?;
    }

    let mut file = if resume_from > 0 {
        tokio::fs::OpenOptions::new()
            .append(true)
            .open(&part_path)
            .await
            .map_err(|e| format!("open partial file: {e}"))?
    } else {
        tokio::fs::File::create(&part_path)
            .await
            .map_err(|e| format!("create partial file: {e}"))?
    };

    let mut downloaded = resume_from;
    // 进度写入只服务秒级展示，1s 一次足够：每次都要抢全局 DB 锁并开写事务，
    // 350ms 的频率对长时间下载是纯粹的写放大（SQLite WAL 也扛不住白写）。
    state
        .store
        .safe_lock()
        .update_progress(task.id, downloaded)?;
    let mut last_update = Instant::now();
    let mut stream = response.bytes_stream();

    while let Some(chunk) = stream.next().await {
        if cancel.load(Ordering::SeqCst) {
            file.flush()
                .await
                .map_err(|e| format!("flush paused file: {e}"))?;
            return Ok(DownloadResult::Paused);
        }
        let chunk = chunk.map_err(|e| format!("read download body: {e}"))?;
        file.write_all(&chunk)
            .await
            .map_err(|e| format!("write partial file: {e}"))?;
        downloaded += chunk.len() as u64;

        if last_update.elapsed() >= Duration::from_secs(1) {
            state
                .store
                .safe_lock()
                .update_progress(task.id, downloaded)?;
            let total_size = if known_total > 0 {
                known_total
            } else {
                task.total_size
            };
            let percent = if total_size > 0 {
                (downloaded as f64 / total_size as f64 * 100.0).round()
            } else {
                0.0
            };
            state.publish_task_progress(
                task.id,
                DownloadProgress {
                    total_bytes: total_size,
                    downloaded_bytes: downloaded,
                    speed: String::new(),
                    eta: String::new(),
                    percent,
                    phase: "downloading".to_string(),
                    message: format!("Downloaded {:.1}%", percent),
                    ..Default::default()
                },
            );
            last_update = Instant::now();
        }
    }

    file.flush()
        .await
        .map_err(|e| format!("flush partial file: {e}"))?;
    state
        .store
        .safe_lock()
        .update_progress(task.id, downloaded)?;

    if total_size > 0 && downloaded < total_size {
        return Err(format!(
            "download ended early: {downloaded}/{total_size} bytes"
        ));
    }

    if cancel.load(Ordering::SeqCst) {
        // 数据已收完但调用方已取消：保留 .part，交给下一次 resume 收尾。
        return Ok(DownloadResult::Paused);
    }

    finalize_part_file(&part_path, destination).await?;
    if let Err(error) = maybe_finalize_audio_output(state, task, destination, &cancel).await {
        if error == PAUSED_ERROR {
            // 与上面的早退分支一致：destination 还是原始内容，回滚成 .part 断点续传。
            let _ = tokio::fs::rename(destination, &part_path).await;
        }
        return Err(error);
    }
    Ok(DownloadResult::Completed(downloaded))
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn download_segmented_file(
    state: &AppState,
    task: &TaskRow,
    client: reqwest::Client,
    url: &str,
    platform: Option<&str>,
    referer: Option<&str>,
    request_headers: Option<&str>,
    destination: &Path,
    total_size: u64,
    segment_count: u32,
    progress_offset: u64,
    cancel: Arc<AtomicBool>,
) -> Result<DownloadResult, String> {
    let segment_dir = segment_dir_path(destination);
    let layout = SegmentLayout {
        total_size,
        segment_count,
    };
    let ranges = layout.ranges();
    if ranges.len() <= 1 {
        return Err("segmented download requires at least two ranges".to_string());
    }
    // 续传前比对布局：不一致说明旧的 part_000N 是按另一套边界切的，
    // 直接沿用会拼出错位文件，必须丢弃重下。
    if tokio::fs::metadata(&segment_dir).await.is_ok() {
        match read_segment_layout(&segment_dir).await {
            Some(existing) if existing == layout => {}
            Some(_) => {
                tokio::fs::remove_dir_all(&segment_dir)
                    .await
                    .map_err(|e| format!("discard stale segments: {e}"))?;
            }
            // 无布局记录（旧版本留下的分片目录）：无法确认边界，同样丢弃
            None => {
                tokio::fs::remove_dir_all(&segment_dir)
                    .await
                    .map_err(|e| format!("discard unverifiable segments: {e}"))?;
            }
        }
    }

    tokio::fs::create_dir_all(&segment_dir)
        .await
        .map_err(|e| format!("create segment directory: {e}"))?;
    write_segment_layout(&segment_dir, &layout).await?;

    let mut existing_total = 0u64;
    for (index, start, end) in &ranges {
        let part_path = segment_part_path(&segment_dir, *index);
        existing_total += current_segment_size(&part_path, end - start + 1).await?;
    }

    state
        .store
        .safe_lock()
        .update_progress(task.id, progress_offset + existing_total)?;

    // 分片 + 合并出来的副本 ≈ 两倍占用；已有分片的部分可以扣掉。
    if total_size > 0 {
        let remaining = total_size.saturating_sub(existing_total);
        ensure_free_space(destination, remaining.saturating_add(total_size))?;
    }

    if existing_total >= total_size {
        merge_segment_parts(destination, &segment_dir, &ranges, &cancel).await?;
        // 分片目录先留着：提取阶段被暂停时，恢复后只需重新合并 + 重试提取，不用重下。
        maybe_finalize_audio_output(state, task, destination, &cancel).await?;
        let _ = tokio::fs::remove_dir_all(&segment_dir).await;
        return Ok(DownloadResult::Completed(total_size));
    }

    let aggregate = Arc::new(AtomicU64::new(existing_total));
    let semaphore = Arc::new(Semaphore::new(MAX_SEGMENT_CONCURRENCY));
    let mut handles = Vec::with_capacity(ranges.len());

    for (index, start, end) in ranges.iter().copied() {
        let permit = Arc::clone(&semaphore);
        let client = client.clone();
        let url = url.to_string();
        let segment_dir = segment_dir.clone();
        let state = (*state).clone();
        let cancel = Arc::clone(&cancel);
        let aggregate = Arc::clone(&aggregate);
        let platform = platform.map(str::to_string);
        let referer = referer.map(str::to_string);
        let request_headers = request_headers.map(str::to_string);
        let task_id = task.id;

        handles.push(tauri::async_runtime::spawn(async move {
            let _permit = permit
                .acquire_owned()
                .await
                .map_err(|e| format!("acquire segment slot: {e}"))?;
            download_segment_part(
                &state,
                task_id,
                &client,
                &url,
                &segment_dir,
                index,
                start,
                end,
                platform.as_deref(),
                referer.as_deref(),
                request_headers.as_deref(),
                progress_offset,
                aggregate,
                cancel,
            )
            .await
        }));
    }

    let mut paused = false;
    let mut first_error = None;
    for handle in handles {
        match handle.await {
            Ok(Ok(SegmentResult::Completed)) => {}
            Ok(Ok(SegmentResult::Paused)) => paused = true,
            Ok(Err(error)) => {
                cancel.store(true, Ordering::SeqCst);
                if first_error.is_none() {
                    first_error = Some(error);
                }
            }
            Err(error) => {
                cancel.store(true, Ordering::SeqCst);
                if first_error.is_none() {
                    first_error = Some(format!("join segment task: {error}"));
                }
            }
        }
    }

    if let Some(error) = first_error {
        return Err(error);
    }

    let downloaded = aggregate.load(Ordering::SeqCst).min(total_size);
    state
        .store
        .safe_lock()
        .update_progress(task.id, progress_offset + downloaded)?;

    if paused || cancel.load(Ordering::SeqCst) {
        return Ok(DownloadResult::Paused);
    }

    for (index, start, end) in &ranges {
        let part_path = segment_part_path(&segment_dir, *index);
        let expected = end - start + 1;
        let actual = current_segment_size(&part_path, expected).await?;
        if actual < expected {
            return Err(format!(
                "segment {index} ended early: {actual}/{expected} bytes"
            ));
        }
    }

    merge_segment_parts(destination, &segment_dir, &ranges, &cancel).await?;
    // 同上面的早退分支：提取被暂停时保留分片目录，恢复后重新合并即可。
    maybe_finalize_audio_output(state, task, destination, &cancel).await?;
    let _ = tokio::fs::remove_dir_all(&segment_dir).await;
    Ok(DownloadResult::Completed(total_size))
}

/// 分段下载遇到的非 206 状态码里，哪些值得重试。
///
/// 只重试"同一次请求重发可能成功"的情况（CDN 抖动、限流、超时）。403/404/416
/// 这类重发不会变好，直接失败，避免白等；200 说明服务器忽略了 Range，重试同样没用。
fn is_retryable_range_status(status: u16) -> bool {
    matches!(status, 408 | 425 | 429 | 500 | 502 | 503 | 504)
}

#[allow(clippy::too_many_arguments)]
async fn download_segment_part(
    state: &AppState,
    task_id: i64,
    client: &reqwest::Client,
    url: &str,
    segment_dir: &Path,
    index: u32,
    start: u64,
    end: u64,
    platform: Option<&str>,
    referer: Option<&str>,
    request_headers: Option<&str>,
    progress_offset: u64,
    aggregate: Arc<AtomicU64>,
    cancel: Arc<AtomicBool>,
) -> Result<SegmentResult, String> {
    let part_path = segment_part_path(segment_dir, index);
    let expected_size = end - start + 1;

    for attempt in 0..MAX_SEGMENT_RETRIES {
        if cancel.load(Ordering::SeqCst) {
            return Ok(SegmentResult::Paused);
        }

        let existing_size = current_segment_size(&part_path, expected_size).await?;
        if existing_size >= expected_size {
            return Ok(SegmentResult::Completed);
        }

        let resume_from = start + existing_size;
        let response = match send_media_request(
            client,
            &format!("segment {index} request failed"),
            url,
            |client| {
                apply_media_headers(client.get(url), url, platform, referer, request_headers)
                    .header(RANGE, format!("bytes={resume_from}-{end}"))
            },
        )
        .await
        {
            Ok(response) => response,
            Err(_error) if attempt + 1 < MAX_SEGMENT_RETRIES => {
                tokio::time::sleep(Duration::from_millis(250 * (1u64 << attempt))).await;
                continue;
            }
            Err(error) => return Err(error),
        };

        // 非 206 不应直接判定整单失败：16 个分片里任意一个撞上一次 503/429，
        // 整个下载就报废，成功率明显低于会重试的 HLS 路径。瞬时错误按同样的
        // 指数退避重试，确定性错误（403/404/416/200）仍然立即失败。
        let status = response.status();
        if status != reqwest::StatusCode::PARTIAL_CONTENT {
            if is_retryable_range_status(status.as_u16()) && attempt + 1 < MAX_SEGMENT_RETRIES {
                tokio::time::sleep(Duration::from_millis(250 * (1u64 << attempt))).await;
                continue;
            }
            return Err(with_route_note(format!(
                "segment {index} range request got HTTP {status}"
            )));
        }

        let mut file = tokio::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&part_path)
            .await
            .map_err(|e| format!("open segment {index}: {e}"))?;

        let mut written_this_attempt = 0u64;
        let mut last_update = Instant::now();
        let mut stream = response.bytes_stream();
        let mut read_error = None;

        while let Some(chunk) = stream.next().await {
            if cancel.load(Ordering::SeqCst) {
                file.flush()
                    .await
                    .map_err(|e| format!("flush paused segment {index}: {e}"))?;
                return Ok(SegmentResult::Paused);
            }
            let chunk = match chunk {
                Ok(chunk) => chunk,
                Err(error) => {
                    read_error = Some(error.to_string());
                    break;
                }
            };

            let remaining = expected_size.saturating_sub(existing_size + written_this_attempt);
            if remaining == 0 {
                break;
            }
            let write_len = remaining.min(chunk.len() as u64) as usize;
            file.write_all(&chunk[..write_len])
                .await
                .map_err(|e| format!("write segment {index}: {e}"))?;
            written_this_attempt += write_len as u64;
            let downloaded =
                aggregate.fetch_add(write_len as u64, Ordering::SeqCst) + write_len as u64;

            if last_update.elapsed() >= Duration::from_secs(1) {
                state
                    .store
                    .safe_lock()
                    .update_progress(task_id, progress_offset + downloaded)?;
                last_update = Instant::now();
            }
            if existing_size + written_this_attempt >= expected_size {
                break;
            }
        }

        file.flush()
            .await
            .map_err(|e| format!("flush segment {index}: {e}"))?;
        let actual = current_segment_size(&part_path, expected_size).await?;
        state
            .store
            .safe_lock()
            .update_progress(task_id, progress_offset + aggregate.load(Ordering::SeqCst))?;

        if let Some(error) = read_error {
            if attempt + 1 < MAX_SEGMENT_RETRIES {
                tokio::time::sleep(Duration::from_millis(250 * (1u64 << attempt))).await;
                continue;
            }
            return Err(format!("read segment {index}: {error}"));
        }
        if actual >= expected_size {
            return Ok(SegmentResult::Completed);
        }
        if attempt + 1 < MAX_SEGMENT_RETRIES {
            tokio::time::sleep(Duration::from_millis(250 * (1u64 << attempt))).await;
        }
    }

    let actual = current_segment_size(&part_path, expected_size).await?;
    Err(format!(
        "segment {index} ended early: {actual}/{expected_size} bytes"
    ))
}

fn segment_ranges(total_size: u64, segment_count: u32) -> Vec<(u32, u64, u64)> {
    if total_size == 0 {
        return Vec::new();
    }
    let count = segment_count.max(1);
    let segment_size = total_size.div_ceil(u64::from(count));
    (0..count)
        .filter_map(|index| {
            let start = u64::from(index) * segment_size;
            if start >= total_size {
                return None;
            }
            let end = (start + segment_size - 1).min(total_size - 1);
            Some((index, start, end))
        })
        .collect()
}

/// 分段布局的落盘记录。
///
/// `segment_ranges` 是按「当前」total_size 算出来的：续传时如果文件大小变了
/// （服务器换了清晰度、CDN 返回了不同的 Content-Length），旧的 `part_000N`
/// 就会按新边界去拼接，结果是错位的内容。所以在创建分段目录时把布局写进
/// sidecar，续传前比对；不一致就丢弃旧分片重下。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
struct SegmentLayout {
    total_size: u64,
    segment_count: u32,
}

impl SegmentLayout {
    fn ranges(&self) -> Vec<(u32, u64, u64)> {
        segment_ranges(self.total_size, self.segment_count)
    }
}

fn segment_layout_path(segment_dir: &Path) -> PathBuf {
    segment_dir.join("layout.json")
}

async fn write_segment_layout(segment_dir: &Path, layout: &SegmentLayout) -> Result<(), String> {
    let json = serde_json::to_vec(layout).map_err(|e| format!("serialize segment layout: {e}"))?;
    tokio::fs::write(segment_layout_path(segment_dir), json)
        .await
        .map_err(|e| format!("write segment layout: {e}"))
}

async fn read_segment_layout(segment_dir: &Path) -> Option<SegmentLayout> {
    let bytes = tokio::fs::read(segment_layout_path(segment_dir))
        .await
        .ok()?;
    serde_json::from_slice(&bytes).ok()
}

async fn current_segment_size(path: &Path, expected_size: u64) -> Result<u64, String> {
    let Ok(meta) = tokio::fs::metadata(path).await else {
        return Ok(0);
    };
    if meta.len() <= expected_size {
        return Ok(meta.len());
    }
    let file = tokio::fs::OpenOptions::new()
        .write(true)
        .open(path)
        .await
        .map_err(|e| format!("open oversized segment: {e}"))?;
    file.set_len(expected_size)
        .await
        .map_err(|e| format!("truncate oversized segment: {e}"))?;
    Ok(expected_size)
}

async fn merge_segment_parts(
    destination: &Path,
    segment_dir: &Path,
    ranges: &[(u32, u64, u64)],
    cancel: &Arc<AtomicBool>,
) -> Result<(), String> {
    // 先校验所有分片完整，再动目标文件。
    // 反过来（先删 .part 再校验）一旦校验失败就丢了全部进度，而且目标文件
    // 已经被删掉，用户看到的是"下载失败 + 文件消失"。
    for (index, start, end) in ranges {
        let segment_path = segment_part_path(segment_dir, *index);
        let expected = end - start + 1;
        let actual = current_segment_size(&segment_path, expected).await?;
        if actual < expected {
            return Err(format!(
                "segment {index} is incomplete: {actual}/{expected} bytes"
            ));
        }
    }

    let part_path = part_file_path(destination);
    if tokio::fs::metadata(&part_path).await.is_ok() {
        tokio::fs::remove_file(&part_path)
            .await
            .map_err(|e| format!("replace partial file: {e}"))?;
    }
    let mut output = tokio::fs::File::create(&part_path)
        .await
        .map_err(|e| format!("create merged partial file: {e}"))?;
    for (index, _, _) in ranges {
        // 合并 1.5GB 的 4K 也要几十秒，必须能暂停：取消后删掉半成品 .part，
        // 分片仍然完整，恢复时重新合并即可，不会重下。
        if cancel.load(Ordering::SeqCst) {
            drop(output);
            let _ = tokio::fs::remove_file(&part_path).await;
            return Err(crate::download::types::paused_error());
        }
        let segment_path = segment_part_path(segment_dir, *index);
        let mut segment = tokio::fs::File::open(&segment_path)
            .await
            .map_err(|e| format!("open segment {index}: {e}"))?;
        tokio::io::copy(&mut segment, &mut output)
            .await
            .map_err(|e| format!("merge segment {index}: {e}"))?;
        // 这里不能逐片删除：取消或后续分片读取失败时，已删的分片就没了，
        // 续传要重下几个 GB。分片目录由调用方在完整成功后统一 remove_dir_all。
    }
    output
        .flush()
        .await
        .map_err(|e| format!("flush merged partial file: {e}"))?;
    finalize_part_file(&part_path, destination).await
}

pub(crate) async fn download_media_to_file(
    args: DownloadMediaArgs<'_>,
) -> Result<DownloadResult, String> {
    let url = crate::utils::url::normalize_media_url(args.url);
    let url = url.as_str();
    if let Some(parent) = args.destination.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("create media directory: {e}"))?;
    }

    let client = media_http_client()?;
    let info = get_file_info_with_headers(
        &client,
        url,
        args.platform,
        args.referer,
        args.request_headers,
    )
    .await
    .unwrap_or(FileInfo {
        size: 0,
        accept_ranges: false,
        mime_type: None,
    });
    let known_total = info.size;
    if known_total > 0 && args.progress_offset + known_total > args.task.total_size {
        args.state
            .store
            .safe_lock()
            .update_total_size(args.task.id, args.progress_offset + known_total)?;
    }

    let segment_count = choose_segment_count(known_total);
    if segment_count > args.task.segments {
        args.state
            .store
            .safe_lock()
            .update_segments(args.task.id, segment_count)?;
    }
    let accepts_ranges = if known_total > 0 && segment_count > 1 {
        probe_range_support(
            &client,
            url,
            args.platform,
            args.referer,
            args.request_headers,
        )
        .await
        .unwrap_or(info.accept_ranges)
    } else {
        info.accept_ranges
    };

    let existing_size = tokio::fs::metadata(args.destination)
        .await
        .map(|meta| meta.len())
        .unwrap_or(0);
    // 双流合并（B站/YouTube DASH）走的也是这里：每一路都要落盘，先按已知大小预检。
    if known_total > 0 {
        ensure_free_space(args.destination, known_total.saturating_sub(existing_size))?;
    }
    if known_total > 0 && existing_size >= known_total {
        args.state
            .store
            .safe_lock()
            .update_progress(args.task.id, args.progress_offset + known_total)?;
        return Ok(DownloadResult::Completed(known_total));
    }

    let segment_dir = segment_dir_path(args.destination);
    let has_segment_parts = tokio::fs::metadata(&segment_dir).await.is_ok();
    if known_total > 0
        && accepts_ranges
        && segment_count > 1
        && (existing_size == 0 || has_segment_parts)
    {
        return download_segmented_file(
            args.state,
            args.task,
            client.clone(),
            url,
            args.platform,
            args.referer,
            args.request_headers,
            args.destination,
            known_total,
            segment_count,
            args.progress_offset,
            args.cancel,
        )
        .await;
    }

    let mut resume_from = if accepts_ranges && existing_size > 0 {
        existing_size
    } else {
        0
    };
    if known_total > 0 && resume_from >= known_total {
        args.state
            .store
            .safe_lock()
            .update_progress(args.task.id, args.progress_offset + known_total)?;
        return Ok(DownloadResult::Completed(known_total));
    }

    let mut response = send_media_request(&client, "media request failed", url, |client| {
        apply_initial_media_range(
            apply_media_headers(
                client.get(url),
                url,
                args.platform,
                args.referer,
                args.request_headers,
            ),
            url,
            resume_from,
        )
    })
    .await?;
    let mut status = response.status();
    if should_retry_without_range(url, status) {
        resume_from = 0;
        response = send_media_request(&client, "media retry failed", url, |client| {
            apply_media_headers(
                client.get(url),
                url,
                args.platform,
                args.referer,
                args.request_headers,
            )
        })
        .await?;
        status = response.status();
    }
    if resume_from > 0 && status != reqwest::StatusCode::PARTIAL_CONTENT {
        resume_from = 0;
    }
    if !status.is_success() && status != reqwest::StatusCode::PARTIAL_CONTENT {
        return Err(with_route_note(format!("media request got HTTP {status}")));
    }

    let response_len = response.content_length().unwrap_or(0);
    let total_size = if known_total > 0 {
        known_total
    } else {
        resume_from + response_len
    };
    if total_size > 0 && args.progress_offset + total_size > args.task.total_size {
        args.state
            .store
            .safe_lock()
            .update_total_size(args.task.id, args.progress_offset + total_size)?;
    }

    let mut file = if resume_from > 0 {
        tokio::fs::OpenOptions::new()
            .append(true)
            .open(args.destination)
            .await
            .map_err(|e| format!("open media temp file: {e}"))?
    } else {
        tokio::fs::File::create(args.destination)
            .await
            .map_err(|e| format!("create media temp file: {e}"))?
    };
    let mut downloaded = resume_from;
    args.state
        .store
        .safe_lock()
        .update_progress(args.task.id, args.progress_offset + downloaded)?;
    let mut last_update = Instant::now();
    let mut stream = response.bytes_stream();

    while let Some(chunk) = stream.next().await {
        if args.cancel.load(Ordering::SeqCst) {
            file.flush()
                .await
                .map_err(|e| format!("flush paused media file: {e}"))?;
            return Ok(DownloadResult::Paused);
        }
        let chunk = chunk.map_err(|e| format!("read media body: {e}"))?;
        file.write_all(&chunk)
            .await
            .map_err(|e| format!("write media temp file: {e}"))?;
        downloaded += chunk.len() as u64;
        if last_update.elapsed() >= Duration::from_secs(1) {
            args.state
                .store
                .safe_lock()
                .update_progress(args.task.id, args.progress_offset + downloaded)?;
            last_update = Instant::now();
        }
    }

    file.flush()
        .await
        .map_err(|e| format!("flush media temp file: {e}"))?;
    args.state
        .store
        .safe_lock()
        .update_progress(args.task.id, args.progress_offset + downloaded)?;

    if total_size > 0 && downloaded < total_size {
        return Err(format!(
            "media download ended early: {downloaded}/{total_size} bytes"
        ));
    }
    Ok(DownloadResult::Completed(downloaded))
}

pub(crate) async fn finalize_part_file(part_path: &Path, destination: &Path) -> Result<(), String> {
    crate::utils::path::replace_file(part_path, destination).await
}

pub(crate) fn is_audio_extraction_task(task: &TaskRow) -> bool {
    task.filename.to_ascii_lowercase().ends_with(".mp3")
        && matches!(
            task.platform.as_deref(),
            Some("douyin") | Some("youtube") | Some("bilibili") | Some("xiaohongshu")
        )
}

pub(crate) async fn maybe_finalize_audio_output(
    state: &AppState,
    task: &TaskRow,
    destination: &Path,
    cancel: &Arc<AtomicBool>,
) -> Result<(), String> {
    if !is_audio_extraction_task(task) {
        return Ok(());
    }
    // 如果输入文件不存在或为空，跳过提取
    let meta = tokio::fs::metadata(destination)
        .await
        .map_err(|e| format!("audio output missing: {e}"))?;
    if meta.len() == 0 {
        return Err("audio output is empty".to_string());
    }
    // 已是 mp3(如直链下载到的 mp3)则跳过，避免无谓重编码；否则把下载到的内容
    // (整段视频，或纯音频 m4a/AAC/m4s)统一转成 mp3——extract_audio_to_mp3 只取
    // 0:a:0，两种来源都适用。
    if state.ffmpeg.first_audio_is_mp3(destination).await {
        return Ok(());
    }
    // 提取是分钟级的重编码，必须可取消；否则用户点暂停后任务会跑到结束，
    // 再把 paused 覆盖成 completed。
    if cancel.load(Ordering::SeqCst) {
        return Err(crate::download::types::paused_error());
    }
    let mp3_temp = sidecar_path(destination, "audio.mp3");
    if tokio::fs::metadata(&mp3_temp).await.is_ok() {
        tokio::fs::remove_file(&mp3_temp)
            .await
            .map_err(|e| format!("replace temporary mp3: {e}"))?;
    }
    state
        .ffmpeg
        .extract_audio_to_mp3(destination, &mp3_temp, cancel)
        .await?;
    // 关键：替换目标文件之前再查一次取消。此时 destination 仍是原始下载内容，
    // 调用方回滚成 .part 不会把 mp3 当原始流续传（那会写出损坏文件）。
    if cancel.load(Ordering::SeqCst) {
        let _ = tokio::fs::remove_file(&mp3_temp).await;
        return Err(crate::download::types::paused_error());
    }
    if tokio::fs::metadata(destination).await.is_ok() {
        crate::utils::path::replace_file(&mp3_temp, destination)
            .await
            .map_err(|e| format!("finalize mp3 output: {e}"))?;
        return Ok(());
    }
    tokio::fs::rename(&mp3_temp, destination)
        .await
        .map_err(|e| format!("finalize mp3 output: {e}"))?;
    Ok(())
}

pub(crate) fn choose_segment_count(size: u64) -> u32 {
    match size {
        0..=10_485_760 => 1,
        10_485_761..=104_857_600 => 4,
        104_857_601..=1_073_741_824 => 8,
        _ => 16,
    }
}

pub(crate) fn is_bilibili_stream_pair_task(task: &TaskRow) -> bool {
    // 扩展提交的 B站候选项天然是"视频流 + 音频流"配对：只要 task.url 不是页面 URL、
    // 且带着 B站音频直链，就必须走配对下载(下两条流再合并)。历史上这里还额外要求
    // url 命中 bilivideo 域名，海外/镜像 CDN(bilivideo.cn) 不匹配时退化成直下视频流,
    // 产出的文件就没有声音。
    matches!(task.platform.as_deref(), Some("bilibili"))
        && !is_bilibili_page_url(&task.url)
        && task.audio_url.as_deref().is_some_and(is_bilibili_media_url)
}

pub(crate) fn is_youtube_stream_pair_task(task: &TaskRow) -> bool {
    matches!(task.platform.as_deref(), Some("youtube"))
        && is_youtube_media_url(&task.url)
        && task.audio_url.as_deref().is_some_and(is_youtube_media_url)
}

fn is_bilibili_page_task(task: &TaskRow) -> bool {
    matches!(task.platform.as_deref(), Some("bilibili")) && is_bilibili_page_url(&task.url)
}

pub(crate) async fn resolve_output_file_size(
    destination: &Path,
) -> Result<(u64, Option<std::path::PathBuf>), String> {
    if let Ok(meta) = tokio::fs::metadata(destination).await {
        return Ok((meta.len(), None));
    }
    // Fallback:yt-dlp 可能改变了输出扩展名(如 .mp4 → .mkv)。
    // 只匹配与 destination 同 stem 的文件,避免把目录里的无关文件误判为输出。
    if let Some(parent) = destination.parent() {
        let target_stem = destination
            .file_stem()
            .and_then(|s| s.to_str())
            .map(|s| s.to_lowercase());
        let mut dir = tokio::fs::read_dir(parent)
            .await
            .map_err(|e| format!("read output dir: {e}"))?;
        let mut latest: Option<(std::time::SystemTime, u64, std::path::PathBuf)> = None;
        while let Ok(Some(entry)) = dir.next_entry().await {
            let path = entry.path();
            // 只考虑与目标同 stem 的文件,且不能是 destination 本身
            if target_stem.as_deref()
                != path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .map(|s| s.to_lowercase())
                    .as_deref()
            {
                continue;
            }
            if path == destination {
                continue;
            }
            if let Ok(meta) = entry.metadata().await {
                if meta.is_file() && meta.len() > 0 {
                    if let Ok(modified) = meta.modified() {
                        match &latest {
                            None => latest = Some((modified, meta.len(), path)),
                            Some((prev_time, _, _)) if modified > *prev_time => {
                                latest = Some((modified, meta.len(), path));
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        if let Some((_, size, path)) = latest {
            return Ok((size, Some(path)));
        }
    }
    tokio::fs::metadata(destination)
        .await
        .map(|meta| (meta.len(), None))
        .map_err(|e| format!("找不到输出文件: {e}"))
}

/// 下载字幕文件到视频同目录（非 YouTube 平台使用，YouTube 由 yt-dlp 处理）
async fn download_task_subtitles(
    subtitle_urls: Option<&str>,
    subtitle_langs: Option<&str>,
    destination: &Path,
    cancel: &Arc<AtomicBool>,
) {
    use crate::download::types::SubtitleTrack;

    let urls_json = match subtitle_urls.filter(|s| !s.trim().is_empty()) {
        Some(json) => json,
        None => return,
    };
    let all_tracks: Vec<SubtitleTrack> = match serde_json::from_str::<Vec<SubtitleTrack>>(urls_json)
    {
        Ok(tracks) if !tracks.is_empty() => tracks,
        _ => return,
    };

    let langs: Vec<String> = subtitle_langs
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();

    // subtitle_langs 为空表示用户未勾选字幕，跳过下载
    if langs.is_empty() {
        return;
    }

    let tracks: Vec<&SubtitleTrack> = all_tracks
        .iter()
        .filter(|t| langs.iter().any(|l| l == &t.lang))
        .collect();

    if tracks.is_empty() {
        return;
    }

    let client = match crate::download::http::media_http_client() {
        Ok(c) => c,
        Err(_) => return,
    };

    let stem = destination
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("subtitle");
    let parent = destination.parent().unwrap_or(Path::new("."));

    for track in &tracks {
        if cancel.load(Ordering::SeqCst) {
            break;
        }

        let ext = match track.format.as_str() {
            "vtt" => "vtt",
            "srt" => "srt",
            "ass" | "ssa" => "ass",
            _ => "srt",
        };
        // Sanitize the remote-provided lang (it may contain path separators / "..")
        // so it cannot escape the download directory, and only fetch http(s) URLs.
        let safe_lang = crate::utils::filename::sanitize_filename(&track.lang);
        let filename = format!("{stem}.{safe_lang}.{ext}");
        let output_path = parent.join(&filename);

        let url_lower = track.url.trim().to_ascii_lowercase();
        if !url_lower.starts_with("http://") && !url_lower.starts_with("https://") {
            log::debug!("subtitle skipped (non-http url) for {}", track.lang);
            continue;
        }

        let result = async {
            let resp = client
                .get(&track.url)
                .send()
                .await
                .map_err(|e| e.to_string())?;
            if !resp.status().is_success() {
                return Err(format!("HTTP {}", resp.status()));
            }
            let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
            tokio::fs::write(&output_path, &bytes)
                .await
                .map_err(|e| e.to_string())
        }
        .await;

        if let Err(err) = result {
            log::warn!("subtitle download failed for {}: {err}", track.lang);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::task::store::{NewTask, TaskStore};

    fn bilibili_task(url: &str, audio_url: Option<&str>) -> TaskRow {
        let store = TaskStore::open_in_memory().unwrap();
        let id = store
            .insert_task(&NewTask {
                url,
                filename: "v.mp4",
                save_path: "C:/tmp/v.mp4",
                total_size: 0,
                segments: 1,
                mime_type: None,
                platform: Some("bilibili"),
                audio_url,
                referer: Some("https://www.bilibili.com/"),
                request_headers: None,
                audio_request_headers: None,
                format_selector: None,
                subtitle_urls: None,
                subtitle_langs: None,
            })
            .unwrap();
        store.get_task(id).unwrap().unwrap()
    }

    #[test]
    fn overseas_dash_pair_routes_to_merge_path() {
        // 回归：海外/镜像 CDN 的 .cn 直链曾被判成"非 B站媒体流"，退化成只下视频流
        let video = "https://xy113x207x85x155xy.mcdn.bilivideo.cn:8082/v1/resource/upgcxcode/40/35/41367833540/41367833540-1-30032.m4s?agrr=1";
        let audio = "https://xy113x207x85x133xy.mcdn.bilivideo.cn:8082/v1/resource/upgcxcode/40/35/41367833540/41367833540-1-30216.m4s?agrr=1";
        assert!(is_bilibili_stream_pair_task(&bilibili_task(
            video,
            Some(audio)
        )));
        assert!(is_bilibili_stream_pair_task(&bilibili_task(
            "https://cn-gddg-ct-01-12.bilivideo.com/upgcxcode/40/35/41367833540/41367833540-1-30033.m4s",
            Some("https://cn-gddg-ct-01-12.bilivideo.com/upgcxcode/40/35/41367833540/41367833540-1-30280.m4s"),
        )));
    }

    #[test]
    fn bilibili_page_and_audio_only_are_not_pairs() {
        // 页面 URL 走 __playinfo__ 解析；纯音频(mp3)选项没有音频副流
        assert!(!is_bilibili_stream_pair_task(&bilibili_task(
            "https://www.bilibili.com/video/BV16mtN69Eya",
            Some("https://xxx.bilivideo.com/a.m4s"),
        )));
        assert!(!is_bilibili_stream_pair_task(&bilibili_task(
            "https://xy113x207x85x133xy.mcdn.bilivideo.cn:8082/v1/resource/x-1-30216.m4s",
            None,
        )));
    }

    #[test]
    fn paused_sentinel_becomes_paused_not_failed() {
        // 回归：HLS / ffmpeg 路径用 Err(PAUSED_ERROR) 表示用户暂停，
        // 曾被 spawn_download 的通用 Err 分支 mark_failed，暂停变"下载失败"。
        let paused = classify_download_outcome(Err(crate::download::types::paused_error()))
            .expect("暂停不应作为错误上抛");
        assert!(matches!(paused, DownloadResult::Paused));

        // 真正的失败必须原样上抛
        let failed = classify_download_outcome(Err("分片 3 多次失败".to_string()));
        assert!(failed.is_err());

        // 正常完成原样透传
        let done =
            classify_download_outcome(Ok(DownloadResult::Completed(1024))).expect("完成不应报错");
        assert!(matches!(done, DownloadResult::Completed(1024)));
    }

    #[test]
    fn segment_layout_is_stable_for_same_inputs() {
        // 同一 total_size / segment_count 必须算出同一套边界，否则落盘的布局
        // 与下次重算的布局会不一致，触发不必要的全量重下。
        let a = SegmentLayout {
            total_size: 1000,
            segment_count: 4,
        };
        let b = SegmentLayout {
            total_size: 1000,
            segment_count: 4,
        };
        assert_eq!(a, b);
        assert_eq!(a.ranges(), b.ranges());

        // 边界必须连续且覆盖 [0, total_size)
        let ranges = a.ranges();
        assert_eq!(ranges.len(), 4);
        assert_eq!(ranges[0].1, 0);
        assert_eq!(ranges.last().unwrap().2, 999);
        for pair in ranges.windows(2) {
            assert_eq!(pair[0].2 + 1, pair[1].1, "分片之间不能有缝隙或重叠");
        }
    }

    #[test]
    fn changed_total_size_or_segment_count_invalidates_the_layout() {
        // 文件大小变化（服务器换了流）→ 布局不等 → 旧分片必须丢弃
        let original = SegmentLayout {
            total_size: 1000,
            segment_count: 4,
        };
        let resized = SegmentLayout {
            total_size: 2000,
            segment_count: 4,
        };
        assert_ne!(original, resized);
        // 新旧边界的第 1 段就不同，拿旧分片按新边界拼必然错位
        assert_ne!(original.ranges()[0], resized.ranges()[0]);

        // 分片数变化同样会让 part_000N 对不上
        let rescoped = SegmentLayout {
            total_size: 1000,
            segment_count: 8,
        };
        assert_ne!(original, rescoped);
        assert_ne!(original.ranges()[0], rescoped.ranges()[0]);
    }

    /// 分片不完整时，合并必须报错且**不能**动目标文件，否则用户会看到
    /// "下载失败 + 已下载的文件消失"。
    #[tokio::test]
    async fn incomplete_segment_keeps_the_existing_part_file() {
        let root = std::env::temp_dir().join(format!("koru-merge-{}", uuid::Uuid::new_v4()));
        let seg_dir = root.join("dl.parts");
        tokio::fs::create_dir_all(&seg_dir).await.unwrap();

        let destination = root.join("dl.mp4");
        let part_path = part_file_path(&destination);
        // 模拟上一轮已经合并出一部分内容
        tokio::fs::write(&part_path, b"previous progress")
            .await
            .unwrap();

        let ranges = vec![(0u32, 0u64, 9u64), (1u32, 10u64, 19u64)];
        // 第 0 段完整，第 1 段缺失
        tokio::fs::write(segment_part_path(&seg_dir, 0), vec![0u8; 10])
            .await
            .unwrap();

        let cancel = Arc::new(AtomicBool::new(false));
        let error = merge_segment_parts(&destination, &seg_dir, &ranges, &cancel)
            .await
            .expect_err("分片不完整时必须报错");
        assert!(
            error.contains("incomplete"),
            "错误信息应指出分片不完整: {error}"
        );

        // 关键断言：旧进度仍在
        let kept = tokio::fs::read(&part_path)
            .await
            .expect("旧 .part 不能被删除");
        assert_eq!(kept, b"previous progress");

        let _ = tokio::fs::remove_dir_all(&root).await;
    }

    /// 合并中途取消必须保留全部分片：`merge_segment_parts` 的注释承诺
    /// 「取消后分片仍然完整，恢复时重新合并即可，不会重下」。
    /// 逐片删除会让已合并的分片消失，续传时重下几个 GB。
    ///
    /// 取消信号在复制期间置位：用大分片让 `tokio::io::copy` 多次 yield，
    /// 后台任务在第一次 yield 后立刻取消。这样必然走到「已复制若干片」的取消分支。
    #[tokio::test]
    async fn cancel_during_merge_keeps_all_segments() {
        const SEGMENT_SIZE: usize = 8 * 1024 * 1024;
        let root = std::env::temp_dir().join(format!("koru-merge-cancel-{}", uuid::Uuid::new_v4()));
        let seg_dir = root.join("dl.parts");
        tokio::fs::create_dir_all(&seg_dir).await.unwrap();

        let destination = root.join("dl.mp4");
        let ranges: Vec<(u32, u64, u64)> = (0..4u32)
            .map(|index| {
                let start = index as u64 * SEGMENT_SIZE as u64;
                (index, start, start + SEGMENT_SIZE as u64 - 1)
            })
            .collect();
        for (index, _, _) in &ranges {
            tokio::fs::write(segment_part_path(&seg_dir, *index), vec![0u8; SEGMENT_SIZE])
                .await
                .unwrap();
        }

        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_for_task = Arc::clone(&cancel);
        // 延迟到第一片复制完成之后再取消，确保走到「已经删过一片」的分支。
        let canceller = tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(2)).await;
            cancel_for_task.store(true, Ordering::SeqCst);
        });

        let result = merge_segment_parts(&destination, &seg_dir, &ranges, &cancel).await;
        canceller.await.unwrap();

        // 要么在复制前就取消（零片已删），要么复制到一半取消——两种都不该删分片。
        if let Err(error) = &result {
            assert!(error.contains("paused"), "应返回 paused，实际: {error}");
        }
        for (index, _, _) in &ranges {
            let segment = segment_part_path(&seg_dir, *index);
            assert!(
                tokio::fs::metadata(&segment).await.is_ok(),
                "取消后分片 {} 必须保留，否则续传要重下",
                segment.display()
            );
        }

        let _ = tokio::fs::remove_dir_all(&root).await;
    }

    /// 瞬时错误必须重试，确定性错误立即失败。
    /// 之前任何非 206 都直接报废整单：16 个分片里撞上一次 503 就全盘失败。
    #[test]
    fn retries_only_transient_range_statuses() {
        for status in [408u16, 425, 429, 500, 502, 503, 504] {
            assert!(is_retryable_range_status(status), "{status} 应当重试");
        }
        for status in [200u16, 206, 400, 401, 403, 404, 416] {
            assert!(!is_retryable_range_status(status), "{status} 不应重试");
        }
    }
}

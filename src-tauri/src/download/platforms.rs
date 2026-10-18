use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use crate::download::engine::download_media_to_file;
use crate::download::types::*;
use crate::task::store::TaskRow;
use crate::utils::mutex::SafeLock;
use crate::utils::path::sidecar_path;
use crate::AppState;

pub(crate) async fn download_bilibili_stream_pair(
    state: &AppState,
    task: &TaskRow,
    destination: &Path,
    cancel: Arc<AtomicBool>,
) -> Result<DownloadResult, String> {
    let audio_url = task
        .audio_url
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| "B站音频流缺失".to_string())?;
    let referer = task.referer.as_deref();
    let video_temp = sidecar_path(destination, "video.m4s");
    let audio_temp = sidecar_path(destination, "audio.m4s");

    let video_download = download_media_to_file(DownloadMediaArgs {
        state,
        task,
        url: &task.url,
        destination: &video_temp,
        platform: Some("bilibili"),
        referer,
        request_headers: task.request_headers.as_deref(),
        progress_offset: 0,
        cancel: Arc::clone(&cancel),
    })
    .await?;
    let DownloadResult::Completed(video_size) = video_download else {
        return Ok(DownloadResult::Paused);
    };

    let audio_download = download_media_to_file(DownloadMediaArgs {
        state,
        task,
        url: audio_url,
        destination: &audio_temp,
        platform: Some("bilibili"),
        referer,
        request_headers: task
            .audio_request_headers
            .as_deref()
            .or(task.request_headers.as_deref()),
        progress_offset: video_size,
        cancel: Arc::clone(&cancel),
    })
    .await?;
    if matches!(audio_download, DownloadResult::Paused) {
        return Ok(DownloadResult::Paused);
    }

    if tokio::fs::metadata(destination).await.is_ok() {
        tokio::fs::remove_file(destination)
            .await
            .map_err(|e| format!("replace existing output: {e}"))?;
    }

    state
        .ffmpeg
        .merge_audio_video(&audio_temp, &video_temp, destination, &cancel)
        .await?;
    let _ = tokio::fs::remove_file(&audio_temp).await;
    let _ = tokio::fs::remove_file(&video_temp).await;

    let final_size = tokio::fs::metadata(destination)
        .await
        .map(|meta| meta.len())
        .unwrap_or(video_size);
    state
        .store
        .safe_lock()
        .update_progress(task.id, final_size)?;
    Ok(DownloadResult::Completed(final_size))
}

pub(crate) async fn download_youtube_stream_pair(
    state: &AppState,
    task: &TaskRow,
    destination: &Path,
    cancel: Arc<AtomicBool>,
) -> Result<DownloadResult, String> {
    let audio_url = task
        .audio_url
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| "YouTube audio stream is missing".to_string())?;
    let referer = task.referer.as_deref();
    let video_temp = sidecar_path(destination, "video.stream");
    let audio_temp = sidecar_path(destination, "audio.stream");
    let video_temp_clone = video_temp.clone();
    let audio_temp_clone = audio_temp.clone();

    state.publish_task_progress(
        task.id,
        DownloadProgress {
            phase: "downloading".to_string(),
            merge_phase: "waiting".to_string(),
            ..Default::default()
        },
    );

    let state_clone = state.clone();
    let task_id = task.id;
    let video_temp_for_progress = video_temp.clone();
    let audio_temp_for_progress = audio_temp.clone();
    let cancel_for_progress = Arc::clone(&cancel);
    let progress_handle = tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_millis(400));
        let mut last_sqlite_total: u64 = 0;
        loop {
            interval.tick().await;
            // 必须能自己退出：外层 abort() 只 drop 这个 future 的外壳，一旦
            // 走到 5 秒超时的 abort 分支，这个循环会以 400ms 间隔永久跑下去，
            // 每轮两次 metadata + 两次 SQLite 写，还永久占一个 worker。
            if progress_loop_should_stop(&cancel_for_progress) {
                break;
            }
            let video_size = tokio::fs::metadata(&video_temp_for_progress)
                .await
                .map(|m| m.len())
                .unwrap_or(0);
            let audio_size = tokio::fs::metadata(&audio_temp_for_progress)
                .await
                .map(|m| m.len())
                .unwrap_or(0);
            let total = video_size + audio_size;
            state_clone.publish_task_progress(
                task_id,
                DownloadProgress {
                    total_bytes: total,
                    downloaded_bytes: total,
                    speed: String::new(),
                    eta: String::new(),
                    percent: 0.0,
                    phase: "downloading".to_string(),
                    message: if audio_size > 0 {
                        "视频 + 音频下载中".to_string()
                    } else {
                        "视频下载中".to_string()
                    },
                    video_total: video_size,
                    video_downloaded: video_size,
                    audio_total: audio_size,
                    audio_downloaded: audio_size,
                    merge_phase: "waiting".to_string(),
                    total_segments: 0,
                    completed_segments: 0,
                    total_duration: 0.0,
                    finished_duration: 0.0,
                },
            );
            let _ = state_clone
                .store
                .safe_lock()
                .update_progress(task_id, total);
            // 同步更新 SQLite total_size，防止音频完成后进度回退
            if total > last_sqlite_total {
                last_sqlite_total = total;
                let _ = state_clone
                    .store
                    .safe_lock()
                    .update_total_size(task_id, total);
            }
        }
    });

    let video_handle = tokio::spawn({
        let state = state.clone();
        let task_clone = task.clone();
        let cancel = Arc::clone(&cancel);
        let url = task.url.clone();
        let referer = referer.map(|s| s.to_string());
        let headers = task.request_headers.clone();
        async move {
            download_media_to_file(DownloadMediaArgs {
                state: &state,
                task: &task_clone,
                url: &url,
                destination: &video_temp_clone,
                platform: Some("youtube"),
                referer: referer.as_deref(),
                request_headers: headers.as_deref(),
                progress_offset: 0,
                cancel,
            })
            .await
        }
    });

    let audio_handle = tokio::spawn({
        let state = state.clone();
        let task_clone = task.clone();
        let cancel = Arc::clone(&cancel);
        let audio_url = audio_url.to_string();
        let referer = referer.map(|s| s.to_string());
        let headers = task
            .audio_request_headers
            .as_deref()
            .or(task.request_headers.as_deref())
            .map(|s| s.to_string());
        async move {
            download_media_to_file(DownloadMediaArgs {
                state: &state,
                task: &task_clone,
                url: &audio_url,
                destination: &audio_temp_clone,
                platform: Some("youtube"),
                referer: referer.as_deref(),
                request_headers: headers.as_deref(),
                progress_offset: 0,
                cancel,
            })
            .await
        }
    });

    // Join both downloads, then ALWAYS stop the progress poller before any `?`
    // early-return — otherwise a JoinError would leak the infinite poll loop.
    let video_join = video_handle.await;
    let audio_join = audio_handle.await;
    progress_handle.abort();

    let video_result = video_join.map_err(|e| format!("video download task failed: {e}"))?;
    let audio_result = audio_join.map_err(|e| format!("audio download task failed: {e}"))?;

    let video_result = video_result.map_err(|e| format!("video download failed: {e}"))?;
    let audio_result = audio_result.map_err(|e| format!("audio download failed: {e}"))?;

    if matches!(video_result, DownloadResult::Paused)
        || matches!(audio_result, DownloadResult::Paused)
    {
        return Ok(DownloadResult::Paused);
    }

    let video_size = match video_result {
        DownloadResult::Completed(size) => size,
        _ => return Err("video download failed".to_string()),
    };
    let audio_size = match audio_result {
        DownloadResult::Completed(size) => size,
        _ => return Err("audio download failed".to_string()),
    };

    let premerge_size = video_size + audio_size;
    state.publish_task_progress(
        task.id,
        DownloadProgress {
            total_bytes: premerge_size,
            downloaded_bytes: premerge_size,
            phase: "merging".to_string(),
            merge_phase: "merging".to_string(),
            message: "正在合并音视频...".to_string(),
            ..Default::default()
        },
    );
    // 合并前同步 total_size，防止进度回退
    let _ = state
        .store
        .safe_lock()
        .update_total_size(task.id, premerge_size);

    if tokio::fs::metadata(destination).await.is_ok() {
        tokio::fs::remove_file(destination)
            .await
            .map_err(|e| format!("replace existing output: {e}"))?;
    }

    state
        .ffmpeg
        .merge_audio_video(&audio_temp, &video_temp, destination, &cancel)
        .await?;
    let _ = tokio::fs::remove_file(&audio_temp).await;
    let _ = tokio::fs::remove_file(&video_temp).await;

    let final_size = tokio::fs::metadata(destination)
        .await
        .map(|meta| meta.len())
        .unwrap_or(video_size);
    state
        .store
        .safe_lock()
        .update_progress(task.id, final_size)?;

    state.publish_task_progress(
        task.id,
        DownloadProgress {
            total_bytes: final_size,
            downloaded_bytes: final_size,
            percent: 100.0,
            phase: "completed".to_string(),
            merge_phase: "done".to_string(),
            message: "下载完成".to_string(),
            video_downloaded: video_size,
            ..Default::default()
        },
    );

    Ok(DownloadResult::Completed(final_size))
}

pub(crate) async fn download_bilibili_dash(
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

    let client = crate::download::http::media_http_client()?;
    let response =
        crate::download::http::send_media_request(&client, "fetch bilibili page", &url, |client| {
            crate::download::http::apply_media_headers(
                client.get(&url),
                &url,
                Some("bilibili"),
                Some(&url),
                task.request_headers.as_deref(),
            )
        })
        .await?;

    if !response.status().is_success() {
        return Err(crate::download::http::with_route_note(format!(
            "fetch bilibili page got HTTP {}",
            response.status()
        )));
    }

    let html = response
        .text()
        .await
        .map_err(|e| format!("read bilibili page: {e}"))?;
    let playinfo = extract_bilibili_playinfo(&html)
        .ok_or_else(|| "B站页面里没有找到 DASH 播放信息".to_string())?;
    let (videos, audios) = parse_bilibili_dash(&playinfo);
    let video = select_best_bilibili_video(&videos)
        .cloned()
        .ok_or_else(|| "B站播放信息里没有可下载的视频流".to_string())?;
    let audio = select_best_bilibili_audio(&audios).cloned();

    let video_temp = sidecar_path(destination, "video.m4s");
    let audio_temp = sidecar_path(destination, "audio.m4s");

    let video_download = download_media_to_file(DownloadMediaArgs {
        state,
        task,
        url: &video.url,
        destination: &video_temp,
        platform: Some("bilibili"),
        referer: Some(&task.url),
        request_headers: task.request_headers.as_deref(),
        progress_offset: 0,
        cancel: Arc::clone(&cancel),
    })
    .await?;
    let DownloadResult::Completed(video_size) = video_download else {
        return Ok(DownloadResult::Paused);
    };

    let has_audio = audio.is_some();
    if let Some(audio) = audio {
        let audio_download = download_media_to_file(DownloadMediaArgs {
            state,
            task,
            url: &audio.url,
            destination: &audio_temp,
            platform: Some("bilibili"),
            referer: Some(&task.url),
            request_headers: task
                .audio_request_headers
                .as_deref()
                .or(task.request_headers.as_deref()),
            progress_offset: video_size,
            cancel: Arc::clone(&cancel),
        })
        .await?;
        if matches!(audio_download, DownloadResult::Paused) {
            return Ok(DownloadResult::Paused);
        }
    }

    if tokio::fs::metadata(destination).await.is_ok() {
        tokio::fs::remove_file(destination)
            .await
            .map_err(|e| format!("replace existing output: {e}"))?;
    }

    if has_audio {
        state
            .ffmpeg
            .merge_audio_video(&audio_temp, &video_temp, destination, &cancel)
            .await?;
        let _ = tokio::fs::remove_file(&audio_temp).await;
    } else {
        state.ffmpeg.remux_to_mp4(&video_temp, destination).await?;
    }
    let _ = tokio::fs::remove_file(&video_temp).await;

    let final_size = tokio::fs::metadata(destination)
        .await
        .map(|meta| meta.len())
        .unwrap_or(video_size);
    state
        .store
        .safe_lock()
        .update_progress(task.id, final_size)?;
    Ok(DownloadResult::Completed(final_size))
}

// ---- Bilibili DASH parsing ----

#[derive(Debug, Clone)]
struct DashStream {
    url: String,
    height: u64,
    codecid: u64,
    bandwidth: u64,
}

pub(crate) fn extract_bilibili_playinfo(html: &str) -> Option<String> {
    let re =
        regex::Regex::new(r#"(?s)window\.__playinfo__\s*=\s*(\{.*?\})\s*;?\s*</script>"#).ok()?;
    let captures = re.captures(html)?;
    Some(
        captures
            .get(1)?
            .as_str()
            .trim()
            .trim_end_matches(';')
            .to_string(),
    )
}

fn parse_bilibili_dash(api_response: &str) -> (Vec<DashStream>, Vec<DashStream>) {
    let json: serde_json::Value = serde_json::from_str(api_response)
        .ok()
        .unwrap_or(serde_json::Value::Null);
    let dash = &json["data"]["dash"];

    let videos: Vec<DashStream> = dash["video"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| {
                    v["id"].as_u64()?; // filter out entries without id
                    Some(DashStream {
                        url: v["baseUrl"].as_str()?.to_string(),
                        height: v["height"].as_u64().unwrap_or(0),
                        codecid: v["codecid"].as_u64().unwrap_or(0),
                        bandwidth: v["bandwidth"].as_u64().unwrap_or(0),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let audios: Vec<DashStream> = dash["audio"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| {
                    v["id"].as_u64()?; // filter out entries without id
                    Some(DashStream {
                        url: v["baseUrl"].as_str()?.to_string(),
                        height: 0,
                        codecid: v["codecid"].as_u64().unwrap_or(0),
                        bandwidth: v["bandwidth"].as_u64().unwrap_or(0),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    (videos, audios)
}

fn select_best_bilibili_video(videos: &[DashStream]) -> Option<&DashStream> {
    fn codec_priority(codecid: u64) -> u32 {
        match codecid {
            13 => 3,
            12 => 2,
            7 => 1,
            _ => 0,
        }
    }
    let mut sorted: Vec<&DashStream> = videos.iter().collect();
    sorted.sort_by(|a, b| {
        // 分辨率优先，编码只在同分辨率之间做取舍。
        // 之前是编码优先（AV1 > HEVC > AVC），在"1080p 只有 AVC、720p 有 AV1"时
        // （未登录 / 部分稿件常见）会选到 720p，用户明确选了 1080p 却拿到低分辨率。
        b.height.cmp(&a.height).then_with(|| {
            let a_priority = codec_priority(a.codecid);
            let b_priority = codec_priority(b.codecid);
            b_priority.cmp(&a_priority)
        })
    });
    sorted.first().copied()
}

fn select_best_bilibili_audio(audios: &[DashStream]) -> Option<&DashStream> {
    audios.iter().max_by_key(|a| a.bandwidth)
}

pub(crate) fn extract_bilibili_subtitles(
    playinfo_json: &str,
) -> Vec<crate::download::types::SubtitleTrack> {
    use crate::download::types::SubtitleTrack;
    let json: serde_json::Value =
        serde_json::from_str(playinfo_json).unwrap_or(serde_json::Value::Null);
    let subtitles = match json["data"]["subtitle"]["subtitles"].as_array() {
        Some(arr) => arr,
        None => return Vec::new(),
    };
    subtitles
        .iter()
        .filter_map(|s| {
            let lang = s["lan"].as_str()?.to_string();
            let label = s["lan_doc"].as_str().unwrap_or(&lang).to_string();
            let mut url = s["subtitle_url"].as_str()?.to_string();
            if url.starts_with("//") {
                url = format!("https:{url}");
            }
            Some(SubtitleTrack {
                lang,
                label,
                url,
                format: "bilibili-json".to_string(),
            })
        })
        .collect()
}

/// 进度轮询是否该退出。抽成函数是为了让「循环有退出条件」这件事可被单测锁定。
fn progress_loop_should_stop(cancel: &AtomicBool) -> bool {
    cancel.load(Ordering::SeqCst)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stream(url: &str, height: u64, codecid: u64) -> DashStream {
        DashStream {
            url: url.to_string(),
            height,
            codecid,
            bandwidth: 0,
        }
    }

    /// 进度轮询必须能被取消信号终止。原先循环没有任何退出条件，靠外层
    /// `abort()` 停——但 `tauri::async_runtime` 的 abort 只 drop 外层 future，
    /// 不会传播到裸 `tokio::spawn` 出来的子任务，于是 5 秒超时后它以 400ms
    /// 间隔永久跑下去，还永久占一个 tokio worker。
    #[test]
    fn progress_poll_stops_when_download_is_cancelled() {
        let cancel = Arc::new(AtomicBool::new(false));
        assert!(!progress_loop_should_stop(&cancel));
        cancel.store(true, Ordering::SeqCst);
        assert!(progress_loop_should_stop(&cancel));
    }

    /// 回归：未登录 / 部分稿件会出现"1080p 只有 AVC、720p 才有 AV1"。
    /// 旧的编码优先排序会选到 720p，用户选了 1080p 却拿到低分辨率。
    #[test]
    fn bilibili_prefers_resolution_over_codec() {
        let videos = [stream("720-av1", 720, 13), stream("1080-avc", 1080, 7)];
        let best = select_best_bilibili_video(&videos).expect("应当选中一路");
        assert_eq!(best.height, 1080);
        assert_eq!(best.url, "1080-avc");
    }

    /// 同分辨率之间仍按编码偏好取舍（保持原有行为不变）。
    #[test]
    fn bilibili_breaks_resolution_ties_by_codec() {
        let videos = [stream("1080-avc", 1080, 7), stream("1080-av1", 1080, 13)];
        let best = select_best_bilibili_video(&videos).expect("应当选中一路");
        assert_eq!(best.url, "1080-av1");
    }
}

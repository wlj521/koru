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

use tokio::io::{AsyncBufReadExt, AsyncWriteExt};

use crate::download::error_hints::manifest_error_hint;
use crate::download::http::{apply_media_headers, media_http_client};
use crate::download::types::{DownloadProgress, DownloadResult};
use crate::task::store::TaskRow;
use crate::utils::mutex::SafeLock;
use crate::utils::path::{ensure_free_space, segment_dir_path, sidecar_path};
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

    // fMP4 流（#EXT-X-MAP）→ 回退到 ffmpeg 原生处理（分片格式不兼容简单拼接）
    if playlist.has_fmp4 {
        return download_manifest_with_ffmpeg(
            state,
            task,
            &base_url,
            destination,
            referer,
            request_headers,
            playlist.total_duration,
            &cancel,
            "HLS",
            "hls.part",
        )
        .await;
    }

    // AES-128 加密流 → 下载密钥后走并发下载 + 解密
    let encryption_key: Option<Vec<u8>> = if playlist.has_encryption {
        if let Some(ref key_url) = playlist.encryption_key_url {
            Some(fetch_encryption_key(&client, key_url, platform, referer, request_headers).await?)
        } else {
            return Err("HLS 流标记为加密但未找到密钥 URL".to_string());
        }
    } else {
        None
    };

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

    // 分片 + 合并副本同时存在，峰值约为文件大小的两倍。缺了这一步，5GB 的 4K
    // HLS 要下几十分钟，直到最后合并才发现磁盘不够，而且数 GB 分片残留在盘上。
    if estimated_total > 0 {
        ensure_free_space(destination, peak_disk_need(estimated_total))?;
    }

    // 2) 并发下载分片到临时目录。
    let seg_dir = segment_dir_path(destination);
    tokio::fs::create_dir_all(&seg_dir)
        .await
        .map_err(|e| format!("create segment dir: {e}"))?;

    let concurrency = types::HlsConcurrencyState::new(8, 20);
    let encryption_iv = playlist.encryption_iv.clone();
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
        &encryption_key,
        &encryption_iv,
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
    // 合并阶段也要响应暂停：否则函数会一路跑完，最后用「已完成」覆盖 pause_task
    // 写进 DB 的 paused 状态（进度窗口也不再响应）。失败/取消时删掉半成品 merged.ts，
    // 但**不**删分片目录——分片要留着给续传用。
    let concat_result =
        concat_segments(&seg_dir, playlist.segments.len(), &merged_ts, &cancel).await;
    if let Err(error) = concat_result {
        let _ = tokio::fs::remove_file(&merged_ts).await;
        return Err(error);
    }
    if cancel.load(Ordering::SeqCst) {
        let _ = tokio::fs::remove_file(&merged_ts).await;
        return Err(crate::download::types::paused_error());
    }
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
            // 用 finalize_part_file 而不是裸 rename：Windows 上目标已存在时
            // rename 会直接失败（不能覆盖），重下同名文件就会报错。
            crate::download::engine::finalize_part_file(&merged_ts, destination).await?;
        } else {
            let _ = tokio::fs::remove_file(&merged_ts).await;
        }
    } else {
        crate::download::engine::finalize_part_file(&merged_ts, destination).await?;
    }
    // remux（最长 120 秒）期间用户仍可能点暂停：上报「完成」前再确认一次，
    // 否则 paused 会被紧接着写入的 completed 覆盖。此时 destination 已是完整成品，
    // 保留它（续传会覆盖），分片目录同样保留（不删，供续传复核）。
    if cancel.load(Ordering::SeqCst) {
        return Err(crate::download::types::paused_error());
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
    state.publish_task_progress(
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

// ===== AES-128 密钥获取 =====

/// 下载 AES-128 加密密钥（16 字节）。
async fn fetch_encryption_key(
    client: &reqwest::Client,
    key_url: &str,
    platform: Option<&str>,
    referer: Option<&str>,
    request_headers: Option<&str>,
) -> Result<Vec<u8>, String> {
    let resp = apply_media_headers(
        client.get(key_url),
        key_url,
        platform,
        referer,
        request_headers,
    )
    .send()
    .await
    .map_err(|e| format!("获取加密密钥失败: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("获取加密密钥 HTTP {}", resp.status()));
    }
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("读取加密密钥失败: {e}"))?
        .to_vec();
    if bytes.len() != 16 {
        return Err(format!("加密密钥长度异常: {} 字节（应为 16）", bytes.len()));
    }
    Ok(bytes)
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
            return Err(crate::download::types::paused_error());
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
pub(crate) fn pick_best_variant(text: &str, base: &str) -> Option<String> {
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
    let mut encryption_key_url: Option<String> = None;
    let mut encryption_iv: Option<String> = None;
    let mut current_byte_range: Option<(Option<u64>, u64)> = None;
    // EXT-X-BYTERANGE 允许省略 offset，表示「紧接上一段」。需要跨分片记住位置。
    let mut next_byte_offset: u64 = 0;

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
        // 解析 #EXT-X-KEY：提取 METHOD、URI、IV
        if line.starts_with("#EXT-X-KEY") && !line.contains("METHOD=NONE") {
            has_encryption = true;
            // 提取 URI="..."
            if let Some(uri_start) = line.find("URI=\"") {
                let rest = &line[uri_start + 5..];
                if let Some(uri_end) = rest.find('"') {
                    let key_uri = rest[..uri_end].to_string();
                    let resolved = resolve_url(base, &key_uri).unwrap_or(key_uri);
                    encryption_key_url = Some(resolved);
                }
            }
            // 提取 IV=0x...
            if let Some(iv_start) = line.find("IV=0x") {
                let hex_str = &line[iv_start + 5..];
                let hex_clean: String = hex_str
                    .chars()
                    .take_while(|c| c.is_ascii_hexdigit())
                    .collect();
                encryption_iv = Some(hex_clean);
            }
        }
        if line.starts_with("#EXT-X-MAP") {
            has_fmp4 = true;
        }
        // #EXT-X-BYTERANGE:<length>[@<offset>]：一段字节区间，作用于下一行 URI。
        if let Some(rest) = line.strip_prefix("#EXT-X-BYTERANGE:") {
            if let Some((offset, length)) = parse_byte_range(rest) {
                current_byte_range = Some((offset, length));
            }
            continue;
        }
        // discontinuity 和 byterange 不再阻止下载（广告分界标记不影响分片拼接）
        if line.starts_with('#') {
            continue;
        }
        if let Some(abs) = resolve_url(base, line) {
            // offset 省略时接续上一段结束位置
            let byte_range = current_byte_range.take().map(|(offset, length)| {
                let start = offset.unwrap_or(next_byte_offset);
                next_byte_offset = start + length;
                (start, length)
            });
            segments.push(types::HlsSegment {
                url: abs,
                duration: current_duration.take().unwrap_or(0.0),
                byte_range,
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
        encryption_key_url,
        encryption_iv,
    })
}

/// 解析 `#EXT-X-BYTERANGE:<length>[@<offset>]` 的主体部分。
/// offset 可省略（接续上一段），此时返回 None。
fn parse_byte_range(spec: &str) -> Option<(Option<u64>, u64)> {
    let spec = spec.trim();
    let (length_str, offset_str) = match spec.split_once('@') {
        Some((len, off)) => (len, Some(off)),
        None => (spec, None),
    };
    let length: u64 = length_str.trim().parse().ok()?;
    if length == 0 {
        return None;
    }
    let offset = match offset_str {
        Some(off) => Some(off.trim().parse().ok()?),
        None => None,
    };
    Some((offset, length))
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
///
/// 每个分片前检查取消：几百个分片 / 上 GB 的视频拼接要几十秒，用户此时点暂停
/// 必须能立刻中断，由调用方把 `paused_error()` 翻译成 `DownloadResult::Paused`。
async fn concat_segments(
    seg_dir: &Path,
    count: usize,
    output: &Path,
    cancel: &Arc<AtomicBool>,
) -> Result<(), String> {
    let mut out = tokio::fs::File::create(output)
        .await
        .map_err(|e| format!("创建合并文件: {e}"))?;
    for index in 0..count {
        if cancel.load(Ordering::SeqCst) {
            return Err(crate::download::types::paused_error());
        }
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

// ===== ffmpeg 原生 HLS 回退（加密/fMP4 流）=====

/// HLS 加密/fMP4 流或通用 DASH：并发下载器无法处理，回退到 ffmpeg 原生拉流。
/// ffmpeg 会自动处理 AES-128 解密、master playlist / MPD 选择、分片下载和 remux。
#[allow(clippy::too_many_arguments)]
pub(crate) async fn download_manifest_with_ffmpeg(
    state: &AppState,
    task: &TaskRow,
    base_url: &str,
    destination: &Path,
    referer: Option<&str>,
    request_headers: Option<&str>,
    total_duration: f64,
    cancel: &Arc<AtomicBool>,
    format_label: &str,
    part_suffix: &str,
) -> Result<DownloadResult, String> {
    if !state.ffmpeg.is_available() {
        return Err(format!("ffmpeg 不可用，无法下载 {format_label} 流"));
    }

    if let Some(parent) = destination.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("create download directory: {e}"))?;
    }

    state.store.safe_lock().update_progress(task.id, 0)?;

    // 构建 ffmpeg -headers：把 referer、自定义 headers 传给 ffmpeg。
    let mut ffmpeg_headers = String::new();
    if let Some(r) = referer {
        if !r.is_empty() {
            ffmpeg_headers.push_str(&format!("Referer: {r}\r\n"));
        }
    }
    if let Some(h) = request_headers {
        for line in h.lines() {
            let line = line.trim();
            if !line.is_empty() {
                ffmpeg_headers.push_str(line);
                ffmpeg_headers.push_str("\r\n");
            }
        }
    }

    // 先写 sidecar `.part`，成功后替换目标文件：直接写最终路径时，失败/取消会在
    // 用户可见的位置留下一个截断的 mp4，播放器/白名单会读到半成品。
    let part_path = sidecar_path(destination, part_suffix);
    let part_path_arg = part_path.to_string_lossy().to_string();

    let mut args: Vec<&str> = vec!["-y", "-hide_banner", "-progress", "pipe:1"];

    if !ffmpeg_headers.is_empty() {
        args.push("-headers");
        // Safety: ffmpeg_headers lives in this scope and is not moved.
        args.push(&ffmpeg_headers);
    }

    args.push("-i");
    args.push(base_url);
    args.push("-c");
    args.push("copy");
    args.push("-movflags");
    args.push("+faststart");
    // sidecar 以 .part 结尾时 ffmpeg 无法从扩展名推断容器；显式指定 mp4。
    args.push("-f");
    args.push("mp4");
    args.push(&part_path_arg);

    let mut cmd = tokio::process::Command::new(state.ffmpeg.binary());
    #[cfg(target_os = "windows")]
    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    let mut child = cmd
        .args(&args)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("启动 ffmpeg 失败: {e}"))?;

    let child_id = child.id();
    let cancel_clone = Arc::clone(cancel);

    // 从 stderr 读取总时长（Duration: 00:07:19.87），从 stdout 读取进度（out_time_us）。
    let stderr = child.stderr.take();
    let stdout = child.stdout.take();
    let state_for_monitor = state.clone();
    let task_id_for_monitor = task.id;
    let total_duration_for_monitor = total_duration;

    // stderr 保留最后几行：fMP4/加密流失败时只报退出码没法定位（403、协议不支持都在 stderr）。
    let stderr_tail: Arc<std::sync::Mutex<String>> = Arc::new(std::sync::Mutex::new(String::new()));
    let stderr_tail_for_task = Arc::clone(&stderr_tail);
    let stderr_task = stderr.map(|s| {
        tokio::spawn(async move {
            let mut reader = tokio::io::BufReader::new(s);
            let mut line = String::new();
            let mut lines: std::collections::VecDeque<String> = std::collections::VecDeque::new();
            loop {
                line.clear();
                match reader.read_line(&mut line).await {
                    Ok(0) => break,
                    Ok(_) => {
                        let trimmed = line.trim();
                        if !trimmed.is_empty() {
                            lines.push_back(trimmed.to_string());
                            if lines.len() > 8 {
                                lines.pop_front();
                            }
                        }
                    }
                    Err(_) => break,
                }
            }
            *stderr_tail_for_task.safe_lock() = lines.into_iter().collect::<Vec<_>>().join(" | ");
        })
    });

    let monitor = tokio::spawn(async move {
        // 总时长已从 m3u8 playlist 获取，无需从 stderr 解析；stderr 由上面的任务单独收集。
        // 逐行读取 stdout（-progress pipe:1 输出），支持取消中断。
        if let Some(s) = stdout {
            let mut reader = tokio::io::BufReader::new(s);
            let mut current_time_us: u64 = 0;
            let mut total_size: u64 = 0;
            let mut line = String::new();
            loop {
                line.clear();
                let read_fut = reader.read_line(&mut line);
                tokio::select! {
                    biased;
                    _ = tokio::time::sleep(std::time::Duration::from_millis(500)) => {
                        if cancel_clone.load(Ordering::SeqCst) {
                            if let Some(id) = child_id {
                                let _ = tokio::process::Command::new("taskkill")
                                    .args(["/F", "/PID", &id.to_string()])
                                    .output()
                                    .await;
                            }
                            break;
                        }
                    }
                    result = read_fut => {
                        match result {
                            Ok(0) => break, // EOF
                            Ok(_) => {
                                let trimmed = line.trim();
                                if let Some(val) = trimmed.strip_prefix("out_time_us=") {
                                    current_time_us = val.trim().parse().unwrap_or(0);
                                }
                                if let Some(val) = trimmed.strip_prefix("total_size=") {
                                    total_size = val.trim().parse().unwrap_or(0);
                                }
                                if trimmed.starts_with("progress=") && total_duration_for_monitor > 0.0 {
                                    let current_secs = current_time_us as f64 / 1_000_000.0;
                                    let pct = (current_secs / total_duration_for_monitor * 100.0).min(99.0);
                                    // 动态估算总大小：按已写字节/已下载时长外推到总时长，
                                    // 让"文件大小"随下载收敛到真实值。
                                    let dynamic_total = if current_secs > 0.0 {
                                        (total_size as f64 / current_secs
                                            * total_duration_for_monitor)
                                            .round() as u64
                                    } else {
                                        total_size
                                    };
                                    {
                                        let store = state_for_monitor.store.safe_lock();
                                        let _ =
                                            store.update_progress(task_id_for_monitor, total_size);
                                        let _ = store
                                            .update_total_size(task_id_for_monitor, dynamic_total);
                                    }
                                    // total_segments=1 触发 get_task 的 HLS overlay → 前端走时长进度；
                                    // total_bytes=0 避免 overlay 用 max() 覆盖上面写入的动态总大小。
                                    state_for_monitor.publish_task_progress(
                                        task_id_for_monitor,
                                        DownloadProgress {
                                            total_bytes: 0,
                                            downloaded_bytes: total_size,
                                            percent: pct,
                                            phase: "downloading".to_string(),
                                            message: format!("ffmpeg 正在下载... {pct:.0}%"),
                                            total_segments: 1,
                                            total_duration: total_duration_for_monitor,
                                            finished_duration: current_secs,
                                            ..Default::default()
                                        },
                                    );
                                }
                            }
                            Err(_) => break,
                        }
                    }
                }
            }
        }
    });

    // 等待 ffmpeg 完成。
    let status = child
        .wait()
        .await
        .map_err(|e| format!("ffmpeg 等待: {e}"))?;
    let _ = monitor.await;
    if let Some(task) = stderr_task {
        let _ = task.await;
    }
    let stderr_tail = stderr_tail.safe_lock().clone();

    if cancel.load(Ordering::SeqCst) {
        let _ = tokio::fs::remove_file(&part_path).await;
        return Err(crate::download::types::paused_error());
    }

    if !status.success() {
        let _ = tokio::fs::remove_file(&part_path).await;
        return Err(manifest_ffmpeg_error(
            format_label,
            status.code(),
            &stderr_tail,
        ));
    }

    // 成功后替换目标文件（Windows 上 rename 不能覆盖已存在文件）。
    crate::utils::path::replace_file(&part_path, destination)
        .await
        .map_err(|e| format!("finalize hls output: {e}"))?;

    // 完成上报：用最终文件实际大小。
    let final_bytes = tokio::fs::metadata(destination)
        .await
        .map(|m| m.len())
        .unwrap_or(0);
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
    state.publish_task_progress(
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

/// 下载 HLS 需要的峰值磁盘空间：全部分片 + 合并出的副本。
/// 用 saturating_mul 而非 `* 2`：极大值回绕成小数会让预检形同虚设。
fn peak_disk_need(file_size: u64) -> u64 {
    file_size.saturating_mul(2)
}

fn manifest_ffmpeg_error(format_label: &str, code: Option<i32>, stderr_tail: &str) -> String {
    let detail = if stderr_tail.trim().is_empty() {
        "无 stderr 输出"
    } else {
        stderr_tail.trim()
    };
    match manifest_error_hint(detail) {
        Some(hint) => format!(
            "ffmpeg {format_label} 下载失败：{hint}（exit {:?}）\n{detail}",
            code
        ),
        None => format!("ffmpeg {format_label} 下载失败 (exit {:?}): {detail}", code),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// HLS 的峰值占用是「全部分片 + 合并副本」≈ 2 倍文件大小。
    /// 预检若只按 1 倍算，5GB 的视频会在合并阶段才失败。
    #[test]
    fn hls_peak_disk_need_is_twice_the_file_size() {
        assert_eq!(peak_disk_need(0), 0);
        assert_eq!(peak_disk_need(1), 2);
        assert_eq!(
            peak_disk_need(5 * 1024 * 1024 * 1024),
            10 * 1024 * 1024 * 1024
        );
    }

    /// 极大值不能溢出回绕成一个很小的数（那会让预检形同虚设）。
    #[test]
    fn hls_peak_disk_need_saturates_instead_of_overflowing() {
        assert_eq!(peak_disk_need(u64::MAX), u64::MAX);
    }

    fn parse(text: &str) -> types::HlsPlaylist {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime");
        rt.block_on(parse_media_playlist(
            text,
            "https://example.com/media.m3u8",
            &reqwest::Client::new(),
            None,
            None,
            None,
            &Arc::new(AtomicBool::new(false)),
        ))
        .expect("playlist should parse")
    }

    #[test]
    fn byterange_with_explicit_offset_is_parsed() {
        let text = "#EXTM3U\n#EXT-X-VERSION:4\n#EXTINF:4.0,\n#EXT-X-BYTERANGE:1000@0\nsegment.ts\n#EXTINF:4.0,\n#EXT-X-BYTERANGE:2000@1000\nsegment.ts\n#EXT-X-ENDLIST\n";
        let playlist = parse(text);
        assert_eq!(playlist.segments.len(), 2);
        assert_eq!(playlist.segments[0].url, playlist.segments[1].url);
        assert_eq!(playlist.segments[0].byte_range, Some((0, 1000)));
        assert_eq!(playlist.segments[1].byte_range, Some((1000, 2000)));
    }

    #[test]
    fn byterange_without_offset_continues_from_previous_end() {
        let text = "#EXTM3U\n#EXTINF:4.0,\n#EXT-X-BYTERANGE:1000@500\nsegment.ts\n#EXTINF:4.0,\n#EXT-X-BYTERANGE:700\nsegment.ts\n#EXT-X-ENDLIST\n";
        let playlist = parse(text);
        assert_eq!(playlist.segments[0].byte_range, Some((500, 1000)));
        assert_eq!(playlist.segments[1].byte_range, Some((1500, 700)));
    }

    #[test]
    fn plain_playlist_has_no_byte_ranges() {
        let text = "#EXTM3U\n#EXTINF:4.0,\na.ts\n#EXTINF:4.0,\nb.ts\n#EXT-X-ENDLIST\n";
        let playlist = parse(text);
        assert_eq!(playlist.segments.len(), 2);
        assert!(playlist.segments.iter().all(|s| s.byte_range.is_none()));
        assert_eq!(playlist.total_duration, 8.0);
    }

    #[test]
    fn malformed_byte_range_is_ignored() {
        let text = "#EXTM3U\n#EXTINF:4.0,\n#EXT-X-BYTERANGE:not-a-number\na.ts\n#EXT-X-ENDLIST\n";
        let playlist = parse(text);
        assert_eq!(playlist.segments.len(), 1);
        assert_eq!(playlist.segments[0].byte_range, None);
    }

    #[test]
    fn byte_range_parser_handles_both_forms() {
        assert_eq!(parse_byte_range("1000@0"), Some((Some(0), 1000)));
        assert_eq!(parse_byte_range("700"), Some((None, 700)));
        assert_eq!(parse_byte_range("1000@abc"), None);
        assert_eq!(parse_byte_range("0@0"), None);
        assert_eq!(parse_byte_range(""), None);
    }

    /// 合并阶段必须可取消：暂停哨兵要原样冒泡，交给 classify_download_outcome
    /// 翻译成 DownloadResult::Paused（否则会被写成「已完成」/「失败」）。
    #[test]
    fn concat_segments_returns_paused_sentinel_when_cancelled() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime");
        let dir = std::env::temp_dir().join(format!("koru_concat_cancel_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create segment dir");
        std::fs::write(dir.join("000000.ts"), vec![0x47u8; 188 * 4]).expect("write segment");

        let output = dir.join("merged.ts");
        let cancelled = Arc::new(AtomicBool::new(true));
        let result = rt
            .block_on(concat_segments(&dir, 1, &output, &cancelled))
            .expect_err("取消时应返回 Err");
        assert_eq!(result, crate::download::types::paused_error());

        let running = Arc::new(AtomicBool::new(false));
        assert!(rt
            .block_on(concat_segments(&dir, 1, &output, &running))
            .is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

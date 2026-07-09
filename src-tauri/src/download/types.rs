use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum TaskStatus {
    Pending,
    Downloading,
    Paused,
    Completed,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileInfo {
    pub size: u64,
    pub accept_ranges: bool,
    pub mime_type: Option<String>,
}

/// Real-time progress for a single download task
/// Updated by the download thread and read by the HTTP API for the extension
#[derive(Debug, Clone, Serialize, Default)]
pub struct DownloadProgress {
    pub total_bytes: u64,
    pub downloaded_bytes: u64,
    pub speed: String,
    pub eta: String,
    pub percent: f64,
    pub phase: String,
    pub message: String,
    /// YouTube: 视频流总字节
    pub video_total: u64,
    /// YouTube: 视频流已下载字节
    pub video_downloaded: u64,
    /// YouTube: 音频流总字节
    pub audio_total: u64,
    /// YouTube: 音频流已下载字节
    pub audio_downloaded: u64,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubtitleTrack {
    pub lang: String,
    pub label: String,
    pub url: String,
    pub format: String,
}

pub(crate) enum DownloadResult {
    Completed(u64),
    Paused,
}

pub(crate) enum SegmentResult {
    Completed,
    Paused,
}

pub(crate) struct DownloadMediaArgs<'a> {
    pub state: &'a crate::AppState,
    pub task: &'a crate::task::store::TaskRow,
    pub url: &'a str,
    pub destination: &'a Path,
    pub platform: Option<&'a str>,
    pub referer: Option<&'a str>,
    pub request_headers: Option<&'a str>,
    pub progress_offset: u64,
    pub cancel: Arc<AtomicBool>,
}

pub(crate) const BROWSER_USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36";
pub(crate) const MAX_SEGMENT_CONCURRENCY: usize = 4;
pub(crate) const MAX_SEGMENT_RETRIES: u32 = 3;

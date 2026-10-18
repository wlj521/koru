use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
// 序列化成小写（"pending" / "completed" ...），与数据库里存的值、前端判等保持一致。
// 之前是 `#[derive(Serialize)]` 默认输出 "Pending"，导致前端 38 处 `.toLowerCase()`
// 全在给这个不一致打补丁。
#[serde(rename_all = "lowercase")]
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

/// 暂停哨兵：下载函数用 `Err(PAUSED_ERROR)` 表示"用户暂停"，而不是真失败。
///
/// 调用方（`run_download_task`）必须把它翻译成 `DownloadResult::Paused`，
/// 否则暂停会被当成失败写进数据库，前端显示"下载失败"。
pub(crate) const PAUSED_ERROR: &str = "__paused__";

pub(crate) fn paused_error() -> String {
    PAUSED_ERROR.to_string()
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

#[cfg(test)]
mod tests {
    use super::*;

    /// 前端把 status 当联合类型（'pending' | 'downloading' ...）使用，
    /// 并直接与字面量比较、用作 CSS class。序列化必须是小写，
    /// 否则前端所有判断都会落空（历史上靠 38 处 .toLowerCase() 打补丁）。
    #[test]
    fn task_status_serializes_to_lowercase() {
        let cases = [
            (TaskStatus::Pending, "\"pending\""),
            (TaskStatus::Downloading, "\"downloading\""),
            (TaskStatus::Paused, "\"paused\""),
            (TaskStatus::Completed, "\"completed\""),
            (TaskStatus::Failed, "\"failed\""),
        ];
        for (status, expected) in cases {
            let json = serde_json::to_string(&status).expect("serialize");
            assert_eq!(json, expected);
        }
    }

    /// 数据库里存的就是小写，反序列化必须能读回来（否则读取任务会失败）。
    #[test]
    fn task_status_deserializes_from_lowercase() {
        for text in ["pending", "downloading", "paused", "completed", "failed"] {
            let parsed: TaskStatus =
                serde_json::from_str(&format!("\"{text}\"")).expect("deserialize");
            assert_eq!(
                serde_json::to_string(&parsed).unwrap(),
                format!("\"{text}\"")
            );
        }
    }
}

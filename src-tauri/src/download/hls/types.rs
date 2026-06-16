use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// HLS 分片描述（含 EXTINF 时长）
pub(crate) struct HlsSegment {
    pub index: usize,
    pub url: String,
    /// #EXTINF 中的时长（秒）。解析失败时为 0.0。
    pub duration: f64,
}

/// 解析出的 HLS 流描述（新版，用于自适应并发路径）
pub(crate) struct HlsPlaylist {
    pub segments: Vec<HlsSegment>,
    /// 是否为 VOD（含 #EXT-X-ENDLIST）
    pub is_vod: bool,
    /// 所有分片时长之和（秒）
    pub total_duration: f64,
    /// 是否为简单 TS 流（无加密、无 fMP4、无 discontinuity）
    pub is_simple_ts: bool,
    /// AES-128 加密信息（有 KEY 行时填充）
    pub key: Option<HlsKey>,
}

/// AES-128 密钥信息（加密流路径使用）
pub(crate) struct HlsKey {
    pub key: Vec<u8>,
    pub iv: Option<[u8; 16]>,
}

/// 分片下载成功结果
pub(crate) struct SegmentOk {
    pub index: usize,
    pub bytes: u64,
}

/// 分片下载失败结果
pub(crate) struct SegmentErr {
    pub index: usize,
    pub kind: ErrorKind,
    pub message: String,
}

/// 错误分类，用于自适应并发决策
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ErrorKind {
    Eof,
    Tls,
    RateLimit,
    Forbidden,
    Transient,
    Other,
}

pub(crate) fn classify_error(err: &str) -> ErrorKind {
    let lower = err.to_ascii_lowercase();
    if lower.contains("eof") || lower.contains("reset") || lower.contains("broken pipe") {
        ErrorKind::Eof
    } else if lower.contains("tls") || lower.contains("certificate") {
        ErrorKind::Tls
    } else if lower.contains("429")
        || lower.contains("503")
        || lower.contains("too many requests")
        || lower.contains("service unavailable")
    {
        ErrorKind::RateLimit
    } else if lower.contains("403") || lower.contains("forbidden") {
        ErrorKind::Forbidden
    } else if lower.contains("timeout") || lower.contains("connect") {
        ErrorKind::Transient
    } else {
        ErrorKind::Other
    }
}

/// HLS 自适应并发状态
pub(crate) struct HlsConcurrencyState {
    current: AtomicUsize,
    default_concurrency: usize,
    window: Mutex<VecDeque<bool>>,
    window_size: usize,
}

impl HlsConcurrencyState {
    pub fn new(default: usize, window_size: usize) -> Self {
        Self {
            current: AtomicUsize::new(default),
            default_concurrency: default,
            window: Mutex::new(VecDeque::with_capacity(window_size)),
            window_size,
        }
    }

    pub fn record_result(&self, success: bool, error_kind: ErrorKind) {
        {
            let mut window = self.window.lock().unwrap();
            window.push_back(success);
            if window.len() > self.window_size {
                window.pop_front();
            }
        }
        match error_kind {
            ErrorKind::Eof | ErrorKind::Tls | ErrorKind::RateLimit => {
                self.current.store(2, Ordering::SeqCst);
            }
            ErrorKind::Forbidden => {}
            ErrorKind::Transient | ErrorKind::Other => {
                self.adjust_by_error_rate();
            }
        }
        if success {
            self.try_recover();
        }
    }

    fn adjust_by_error_rate(&self) {
        let window = self.window.lock().unwrap();
        if window.len() < 5 {
            return;
        }
        let failures = window.iter().filter(|&&s| !s).count();
        let rate = failures as f64 / window.len() as f64;
        let cur = self.current.load(Ordering::SeqCst);
        if rate >= 0.5 && cur > 4 {
            self.current.store(4, Ordering::SeqCst);
        } else if rate >= 0.3 && cur > 2 {
            self.current.store(2, Ordering::SeqCst);
        }
    }

    fn try_recover(&self) {
        let window = self.window.lock().unwrap();
        if window.len() < 10 {
            return;
        }
        let all_ok = window.iter().rev().take(10).all(|&s| s);
        drop(window);
        if !all_ok {
            return;
        }
        let cur = self.current.load(Ordering::SeqCst);
        let def = self.default_concurrency;
        if cur < def {
            let next = if cur < 4 { 4 } else { def };
            self.current.store(next, Ordering::SeqCst);
        }
    }

    pub fn current(&self) -> usize {
        self.current.load(Ordering::SeqCst)
    }
}

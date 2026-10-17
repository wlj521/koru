use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// HLS 分片描述（含 EXTINF 时长）
pub(crate) struct HlsSegment {
    pub url: String,
    /// #EXTINF 中的时长（秒）。解析失败时为 0.0。
    pub duration: f64,
    /// #EXT-X-BYTERANGE 指定的字节区间 `(offset, length)`。
    ///
    /// 出现这个标记时，一个「分片」只是 `url` 里的一段字节：多个分片共享同一个
    /// URL，不按区间请求就会把整个文件重复下载 N 遍，且拼出来的内容是错的。
    /// offset 为 None 表示「紧接着上一个区间」（协议允许省略）。
    pub byte_range: Option<(u64, u64)>,
}

/// 解析出的 HLS 流描述（新版，用于自适应并发路径）
pub(crate) struct HlsPlaylist {
    pub segments: Vec<HlsSegment>,
    /// 是否为 VOD（含 #EXT-X-ENDLIST）
    pub is_vod: bool,
    /// 所有分片时长之和（秒）
    pub total_duration: f64,
    /// 是否有加密（#EXT-X-KEY 非 NONE）
    pub has_encryption: bool,
    /// 是否有 fMP4 分片（#EXT-X-MAP）
    pub has_fmp4: bool,
    /// AES-128 加密密钥 URL（从 #EXT-X-KEY:URI= 解析）
    pub encryption_key_url: Option<String>,
    /// AES-128 初始化向量（从 #EXT-X-KEY:IV= 解析，十六进制字符串）
    pub encryption_iv: Option<String>,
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

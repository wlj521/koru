#![allow(dead_code)]

pub fn is_downloadable_url(url: &str) -> bool {
    let extensions = [
        ".mp4", ".mkv", ".avi", ".mov", ".wmv",
        ".mp3", ".flac", ".wav", ".aac",
        ".zip", ".rar", ".7z", ".tar", ".gz",
        ".pdf", ".doc", ".docx", ".xls", ".xlsx",
        ".exe", ".msi", ".iso",
    ];

    let url_lower = url.to_lowercase();
    if let Some(path) = url_lower.split('?').next() {
        if extensions.iter().any(|ext| path.ends_with(ext)) {
            return true;
        }
    }
    false
}

pub fn filename_from_url(url: &str) -> String {
    let path = url.split('?').next().unwrap_or(url);
    let filename = path.split('/').next_back().unwrap_or("download");
    if filename.is_empty() {
        "download".to_string()
    } else {
        filename.to_string()
    }
}

pub fn is_hls_url(url: &str) -> bool {
    url.to_lowercase().contains(".m3u8")
}

pub fn is_dash_url(url: &str) -> bool {
    url.to_lowercase().contains(".mpd")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_downloadable_url_mp4() {
        assert!(is_downloadable_url("https://example.com/video.mp4"));
    }

    #[test]
    fn test_is_downloadable_url_with_query() {
        assert!(is_downloadable_url("https://example.com/file.zip?token=abc"));
    }

    #[test]
    fn test_is_downloadable_url_html() {
        assert!(!is_downloadable_url("https://example.com/page.html"));
    }

    #[test]
    fn test_filename_from_url() {
        assert_eq!(
            filename_from_url("https://example.com/video.mp4"),
            "video.mp4"
        );
    }

    #[test]
    fn test_filename_from_url_with_query() {
        assert_eq!(
            filename_from_url("https://example.com/video.mp4?token=123"),
            "video.mp4"
        );
    }

    #[test]
    fn test_is_hls_url() {
        assert!(is_hls_url("https://example.com/stream.m3u8"));
        assert!(!is_hls_url("https://example.com/video.mp4"));
    }

    #[test]
    fn test_is_dash_url() {
        assert!(is_dash_url("https://example.com/manifest.mpd"));
    }
}

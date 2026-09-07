//! URL detection and normalization utilities

pub(crate) fn normalize_media_url(url: &str) -> String {
    if !is_youtube_media_url(url) {
        return url.to_string();
    }

    let Ok(mut parsed) = reqwest::Url::parse(url) else {
        return url.to_string();
    };
    let filtered_pairs = parsed
        .query_pairs()
        .filter(|(key, _)| !matches!(key.as_ref(), "range" | "rn" | "rbuf"))
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect::<Vec<_>>();
    parsed.set_query(None);
    if !filtered_pairs.is_empty() {
        let mut pairs = parsed.query_pairs_mut();
        for (key, value) in filtered_pairs {
            pairs.append_pair(&key, &value);
        }
    }
    parsed.to_string()
}

pub(crate) fn is_youtube_page_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.contains("youtube.com/watch")
        || lower.contains("youtube.com/shorts/")
        || lower.contains("youtube.com/live/")
        || lower.contains("youtube.com/embed/")
        || lower.contains("youtu.be/")
}

pub(crate) fn is_youtube_media_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.contains("googlevideo.com") || lower.contains("youtube.com/videoplayback")
}

pub(crate) fn is_bilibili_page_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.contains("bilibili.com/video/") || lower.contains("bilibili.com/bangumi/play/")
}

pub(crate) fn is_bilibili_media_url(url: &str) -> bool {
    // B站 CDN 有两套顶级域：*.bilivideo.com（境内主站）和 *.mcdn.bilivideo.cn
    // / *.m2cdn.bilivideo.cn（海外/镜像，常带 :8082 端口）。只看 .com 会把海外
    // 出口 IP 拿到的直链判成"非 B站媒体"，音视频配对随之失效（下载结果无声）。
    let lower = url.to_ascii_lowercase();
    lower.contains("bilivideo.com") || lower.contains("bilivideo.cn")
}

pub(crate) fn infer_platform_from_url(url: &str) -> Option<String> {
    let lower = url.to_ascii_lowercase();
    if lower.contains("bilibili.com")
        || lower.contains("bilivideo.com")
        || lower.contains("bilivideo.cn")
    {
        Some("bilibili".to_string())
    } else if lower.contains("xiaohongshu.com")
        || lower.contains("xhscdn.com")
        || lower.contains("sns-video")
    {
        Some("xiaohongshu".to_string())
    } else if lower.contains("douyin.com") || lower.contains("douyinvod.com") {
        Some("douyin".to_string())
    } else if lower.contains("youtube.com") || lower.contains("googlevideo.com") {
        Some("youtube".to_string())
    } else if lower.contains("kuaishou.com") || lower.contains("gifshow.com") {
        Some("kuaishou".to_string())
    } else if lower.contains("tiktok.com") || lower.contains("tiktokcdn") {
        Some("tiktok".to_string())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OVERSEAS_VIDEO: &str = "https://xy113x207x85x155xy.mcdn.bilivideo.cn:8082/v1/resource/upgcxcode/40/35/41367833540/41367833540-1-30032.m4s?agrr=1&os=bcache";
    const OVERSEAS_AUDIO: &str = "https://xy113x207x85x133xy.mcdn.bilivideo.cn:8082/v1/resource/upgcxcode/40/35/41367833540/41367833540-1-30216.m4s?agrr=1&os=bcache";
    const MAINLAND_VIDEO: &str = "https://cn-gddg-ct-01-12.bilivideo.com/upgcxcode/40/35/41367833540/41367833540-1-30033.m4s?e=abc";

    #[test]
    fn bilibili_media_url_covers_both_cdns() {
        assert!(is_bilibili_media_url(MAINLAND_VIDEO));
        assert!(is_bilibili_media_url(OVERSEAS_VIDEO));
        assert!(is_bilibili_media_url(OVERSEAS_AUDIO));
        assert!(!is_bilibili_media_url(
            "https://www.bilibili.com/video/BV16mtN69Eya"
        ));
    }

    #[test]
    fn bilibili_media_urls_infer_bilibili_platform() {
        assert_eq!(
            infer_platform_from_url(OVERSEAS_AUDIO).as_deref(),
            Some("bilibili")
        );
        assert_eq!(
            infer_platform_from_url(MAINLAND_VIDEO).as_deref(),
            Some("bilibili")
        );
    }
}

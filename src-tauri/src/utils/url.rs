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
    url.to_ascii_lowercase().contains("bilivideo.com")
}

pub(crate) fn infer_platform_from_url(url: &str) -> Option<String> {
    let lower = url.to_ascii_lowercase();
    if lower.contains("bilibili.com") || lower.contains("bilivideo.com") {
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

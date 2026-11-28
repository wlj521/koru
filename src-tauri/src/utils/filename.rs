use std::path::Path;

pub(crate) fn infer_filename_from_url(url: &str) -> String {
    let candidate = url
        .split('?')
        .next()
        .unwrap_or(url)
        .split('#')
        .next()
        .unwrap_or(url)
        .rsplit('/')
        .next()
        .unwrap_or("download");
    if candidate.trim().is_empty() {
        "download.bin".to_string()
    } else if candidate.contains('.') {
        candidate.to_string()
    } else {
        format!("{candidate}.bin")
    }
}

pub(crate) fn sanitize_filename(filename: &str) -> String {
    let basename = Path::new(filename)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(filename)
        .trim();
    let cleaned: String = basename
        .chars()
        .map(|ch| match ch {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            _ => ch,
        })
        .collect();

    if cleaned.is_empty() {
        "download.bin".to_string()
    } else {
        cleaned
    }
}

pub(crate) fn normalize_download_filename(
    filename: &str,
    url: &str,
    platform: Option<&str>,
    audio_url: Option<&str>,
    mime_type: Option<&str>,
    output_format: Option<&str>,
) -> String {
    // 音频选项统一转码为请求的音频容器（当前 mp3）。音频意图优先，避免下方
    // 各平台的视频扩展名逻辑把 .mp3 改回 .mp4/.mkv。
    if matches!(output_format, Some("mp3")) {
        return force_extension(filename, "mp3");
    }

    let lower_name = filename.to_ascii_lowercase();
    let lower_url = url.to_ascii_lowercase();
    // HLS / DASH 清单本身不是最终视频；下载结果统一封装为 mp4。
    if lower_name.ends_with(".m3u8") || lower_name.ends_with(".mpd") {
        return force_extension(filename, "mp4");
    }
    if matches!(platform, Some("youtube")) {
        let extension = output_format
            .filter(|f| *f == "mkv" || *f == "mp4")
            .or_else(|| existing_video_extension(&lower_name))
            .unwrap_or_else(|| youtube_output_extension(url, audio_url, mime_type));
        if lower_name.ends_with(".m4s")
            || lower_name.ends_with(".m4a")
            || lower_name.ends_with(".bin")
            || !lower_name.contains('.')
            || lower_url.contains("youtube.com/watch")
            || lower_url.contains("googlevideo.com")
            || lower_url.contains("youtube.com/videoplayback")
        {
            return force_extension(filename, extension);
        }
    }

    let needs_mp4 = matches!(
        platform,
        Some("bilibili") | Some("xiaohongshu") | Some("douyin")
    ) && (lower_name.ends_with(".m4s")
        || lower_name.ends_with(".m4a")
        || lower_name.ends_with(".bin")
        || !lower_name.contains('.')
        || lower_url.contains("bilibili.com/video/")
        || lower_url.contains("bilibili.com/bangumi/play/"));

    if needs_mp4 {
        force_extension(filename, "mp4")
    } else {
        filename.to_string()
    }
}

fn existing_video_extension(lower_name: &str) -> Option<&'static str> {
    if lower_name.ends_with(".mkv") {
        return Some("mkv");
    }
    if lower_name.ends_with(".mp4") {
        return Some("mp4");
    }
    if lower_name.ends_with(".webm") {
        return Some("webm");
    }
    None
}

fn youtube_output_extension(
    url: &str,
    audio_url: Option<&str>,
    mime_type: Option<&str>,
) -> &'static str {
    let audio = audio_url.unwrap_or_default();
    if contains_webm(url) || contains_webm(audio) || mime_type.is_some_and(contains_webm) {
        "mkv"
    } else {
        "mp4"
    }
}

fn contains_webm(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    lower.contains("webm")
        || lower.contains("mime=video%2fwebm")
        || lower.contains("mime=audio%2fwebm")
}

pub(crate) fn force_extension(filename: &str, extension: &str) -> String {
    let stem = Path::new(filename)
        .file_stem()
        .and_then(|value| value.to_str())
        .filter(|value| !value.trim().is_empty())
        .unwrap_or("video");
    format!("{stem}.{extension}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mp3_output_format_forces_mp3_extension() {
        // 音频选项：不论平台或来源扩展名，output_format=mp3 一律落成 .mp3
        assert_eq!(
            normalize_download_filename(
                "song.m4a",
                "https://www.youtube.com/watch?v=x",
                Some("youtube"),
                None,
                Some("audio/mp4"),
                Some("mp3"),
            ),
            "song.mp3"
        );
        assert_eq!(
            normalize_download_filename(
                "song.mp4",
                "https://xxx.bilivideo.com/a.m4s",
                Some("bilibili"),
                None,
                Some("audio/mp4"),
                Some("mp3"),
            ),
            "song.mp3"
        );
    }

    #[test]
    fn youtube_video_normalizes_without_output_format() {
        // 回归：无 output_format 时 youtube 视频扩展名逻辑不变
        assert_eq!(
            normalize_download_filename(
                "clip.m4a",
                "https://www.youtube.com/watch?v=x",
                Some("youtube"),
                None,
                Some("video/mp4"),
                None,
            ),
            "clip.mp4"
        );
    }

    #[test]
    fn manifest_extensions_normalize_to_mp4() {
        assert_eq!(
            normalize_download_filename(
                "playlist.m3u8",
                "https://example.com/playlist.m3u8",
                None,
                None,
                Some("application/vnd.apple.mpegurl"),
                None,
            ),
            "playlist.mp4"
        );
        assert_eq!(
            normalize_download_filename(
                "manifest.mpd",
                "https://example.com/manifest.mpd",
                None,
                None,
                Some("application/dash+xml"),
                None,
            ),
            "manifest.mp4"
        );
    }
}

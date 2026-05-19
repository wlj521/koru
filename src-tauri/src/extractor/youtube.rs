#![allow(dead_code)]

use serde_json::Value;

pub fn extract_player_response(html: &str) -> Option<String> {
    let prefix = "ytInitialPlayerResponse";
    let start = html.find(prefix)?;
    let after_eq = html[start + prefix.len()..].find('=')?;
    let json_start = start + prefix.len() + after_eq + 1;
    let json_start = json_start + html[json_start..].chars().position(|c| c == '{')?;

    let mut depth = 0u32;
    let mut in_string = false;
    let mut escaped = false;
    for (i, c) in html[json_start..].char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match c {
            '\\' => escaped = true,
            '"' if !escaped => in_string = !in_string,
            '{' if !in_string => depth += 1,
            '}' if !in_string => {
                depth -= 1;
                if depth == 0 {
                    return Some(html[json_start..=json_start + i].to_string());
                }
            }
            _ => {}
        }
    }
    None
}

pub fn extract_title(player_response: &str) -> Option<String> {
    let json: Value = serde_json::from_str(player_response).ok()?;
    json["videoDetails"]["title"].as_str().map(|s| s.to_string())
}

pub fn extract_stream_urls(player_response: &str) -> Vec<(String, String, String)> {
    let mut streams = Vec::new();
    let json: Value = serde_json::from_str(player_response).ok().unwrap_or(Value::Null);

    if let Some(formats) = json["streamingData"]["formats"].as_array() {
        for fmt in formats {
            let url = fmt["url"].as_str().unwrap_or("").to_string();
            let quality = fmt["qualityLabel"].as_str().unwrap_or("unknown").to_string();
            let mime = fmt["mimeType"].as_str().unwrap_or("").to_string();
            if !url.is_empty() {
                streams.push((url, quality, mime));
            }
        }
    }

    if let Some(formats) = json["streamingData"]["adaptiveFormats"].as_array() {
        for fmt in formats {
            let url = fmt["url"].as_str().unwrap_or("").to_string();
            let quality = fmt["qualityLabel"]
                .as_str()
                .or_else(|| fmt["audioQuality"].as_str())
                .unwrap_or("unknown")
                .to_string();
            let mime = fmt["mimeType"].as_str().unwrap_or("").to_string();
            if !url.is_empty() {
                streams.push((url, quality, mime));
            }
        }
    }

    streams
}

pub fn select_best_streams(streams: &[(String, String, String)]) -> (Option<String>, Option<String>) {
    let mut best_video: Option<String> = None;
    let mut best_audio: Option<String> = None;

    for (url, quality, mime) in streams {
        if mime.starts_with("video/") && !quality.contains("audio") {
            if best_video.is_none() || quality.contains("1080") || quality.contains("720") {
                best_video = Some(url.clone());
            }
        }
        if mime.starts_with("audio/") {
            best_audio = Some(url.clone());
        }
    }

    (best_video, best_audio)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_player_response_found() {
        let html = r#"<script>var ytInitialPlayerResponse = {"videoDetails":{"title":"Test"}};</script>"#;
        let result = extract_player_response(html);
        assert!(result.is_some(), "extract_player_response returned None");
    }

    #[test]
    fn test_extract_player_response_not_found() {
        let html = "<html><body>no player here</body></html>";
        let result = extract_player_response(html);
        assert!(result.is_none());
    }

    #[test]
    fn test_extract_title() {
        let json = r#"{"videoDetails":{"title":"Hello World"}}"#;
        assert_eq!(extract_title(json), Some("Hello World".to_string()));
    }

    #[test]
    fn test_extract_stream_urls_empty() {
        let json = r#"{"streamingData":{}}"#;
        let urls = extract_stream_urls(json);
        assert!(urls.is_empty());
    }
}

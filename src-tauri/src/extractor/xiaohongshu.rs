#![allow(dead_code)]

use regex::Regex;

pub fn extract_video_from_dom(html: &str) -> Option<String> {
    let re = Regex::new(r#"<video[^>]*src=["']([^"']+)["']"#).ok()?;
    if let Some(cap) = re.captures(html) {
        return Some(cap[1].to_string());
    }

    let re2 = Regex::new(r#"window\.__INITIAL_STATE__\s*=\s*(\{.*?\});"#).ok()?;
    if let Some(cap) = re2.captures(html) {
        let json_str = cap[1].to_string();
        if let Ok(json) = serde_json::from_str::<serde_json::Value>(&json_str) {
            if let Some(video_url) = json["note"]["video"]["stream"]["h264"][0]["master_url"]
                .as_str()
                .or_else(|| json["note"]["video"]["media"]["stream"]["h264"][0]["master_url"].as_str())
            {
                return Some(video_url.to_string());
            }
        }
    }

    None
}

pub fn extract_video_from_api(api_response: &str) -> Option<String> {
    let json: serde_json::Value = serde_json::from_str(api_response).ok()?;

    if let Some(items) = json["data"]["items"].as_array() {
        for item in items {
            let note_card = item["note_card"].as_object()
                .or_else(|| item["noteCard"].as_object());
            let note_card = match note_card {
                Some(c) => c,
                None => continue,
            };
            if let Some(consumer) = note_card.get("video").and_then(|v| v.as_object()).and_then(|v| v.get("consumer")) {
                if let Some(key) = consumer["originVideoKey"].as_str() {
                    return Some(format!("https://sns-video-bd.xhscdn.com/{}", key));
                }
            }
            if let Some(master_url) = note_card
                .get("video")
                .and_then(|v| v.get("media"))
                .and_then(|v| v.get("stream"))
                .and_then(|v| v.get("h264"))
                .and_then(|v| v.as_array())
                .and_then(|arr| arr[0].get("masterUrl"))
                .and_then(|v| v.as_str())
            {
                return Some(master_url.to_string());
            }
        }
    }

    None
}

pub fn extract_images(html: &str) -> Vec<String> {
    let mut images = Vec::new();
    let re = Regex::new(r#"window\.__INITIAL_STATE__\s*=\s*(\{.*?\});"#).ok();
    if let Some(cap) = re.and_then(|r| r.captures(html)) {
        let json_str = cap[1].to_string();
        if let Ok(json) = serde_json::from_str::<serde_json::Value>(&json_str) {
            if let Some(image_list) = json["note"]["imageList"].as_array() {
                for img in image_list {
                    if let Some(url) = img["url"].as_str().or_else(|| img["infoList"][0]["url"].as_str()) {
                        images.push(url.to_string().replace("\\u0026", "&"));
                    }
                }
            }
        }
    }
    images
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_video_from_dom() {
        let html = r#"<video src="https://sns-video-bd.xhscdn.com/video.mp4" controls>"#;
        let result = extract_video_from_dom(html);
        assert_eq!(result, Some("https://sns-video-bd.xhscdn.com/video.mp4".to_string()));
    }

    #[test]
    fn test_extract_video_from_api() {
        let json = r#"{"data":{"items":[{"note_card":{"video":{"consumer":{"originVideoKey":"abc/def.mp4"}}}}]}}"#;
        let result = extract_video_from_api(json);
        assert_eq!(result, Some("https://sns-video-bd.xhscdn.com/abc/def.mp4".to_string()));
    }

    #[test]
    fn test_extract_images_empty() {
        let html = "<html><body>no data</body></html>";
        let images = extract_images(html);
        assert!(images.is_empty());
    }
}

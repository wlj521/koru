#![allow(dead_code)]

use regex::Regex;

pub fn extract_video_from_html(html: &str) -> Option<String> {
    let re = Regex::new(
        r#"<script\s+id="RENDER_DATA"\s+type="application/json"\s*>([^<]+)</script>"#
    ).ok()?;
    let cap = re.captures(html)?;
    let decoded = decode_render_data(&cap[1]);

    extract_play_addr(&decoded)
}

fn decode_render_data(input: &str) -> String {
    input
        .replace("\\u003d", "=")
        .replace("\\u0026", "&")
        .replace("\\/", "/")
}

fn extract_play_addr(text: &str) -> Option<String> {
    let re = Regex::new(r#""play_addr"[^}]*?"url_list"\s*:\s*\["([^"]+)"#).ok()?;
    let cap = re.captures(text)?;
    Some(cap[1].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_play_addr() {
        let json = r#"{"aweme_detail":{"video":{"play_addr":{"url_list":["https://douyinvod.com/video.mp4"]}}}}"#;
        let result = extract_play_addr(json);
        assert_eq!(result, Some("https://douyinvod.com/video.mp4".to_string()));
    }
}

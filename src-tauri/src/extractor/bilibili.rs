#![allow(dead_code)]

use serde_json::Value;

pub fn extract_video_info(initial_state: &str) -> Option<(String, u64, u64)> {
    let json: Value = serde_json::from_str(initial_state).ok()?;
    let title = json["videoData"]["title"].as_str()?.to_string();
    let aid = json["videoData"]["aid"].as_u64()?;
    let cid = json["videoData"]["cid"].as_u64()?;
    Some((title, aid, cid))
}

pub fn parse_dash_streams(api_response: &str) -> (Vec<DashStream>, Vec<DashStream>) {
    let json: Value = serde_json::from_str(api_response).ok().unwrap_or(Value::Null);
    let dash = &json["data"]["dash"];

    let videos: Vec<DashStream> = dash["video"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| {
                    Some(DashStream {
                        id: v["id"].as_u64()?,
                        url: v["baseUrl"].as_str()?.to_string(),
                        width: v["width"].as_u64().unwrap_or(0),
                        height: v["height"].as_u64().unwrap_or(0),
                        codecid: v["codecid"].as_u64().unwrap_or(0),
                        bandwidth: v["bandwidth"].as_u64().unwrap_or(0),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let audios: Vec<DashStream> = dash["audio"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| {
                    Some(DashStream {
                        id: v["id"].as_u64()?,
                        url: v["baseUrl"].as_str()?.to_string(),
                        width: 0,
                        height: 0,
                        codecid: v["codecid"].as_u64().unwrap_or(0),
                        bandwidth: v["bandwidth"].as_u64().unwrap_or(0),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    (videos, audios)
}

#[derive(Debug, Clone)]
pub struct DashStream {
    pub id: u64,
    pub url: String,
    pub width: u64,
    pub height: u64,
    pub codecid: u64,
    pub bandwidth: u64,
}

pub fn select_best_video(videos: &[DashStream]) -> Option<&DashStream> {
    let mut sorted: Vec<&DashStream> = videos.iter().collect();
    sorted.sort_by(|a, b| {
        let a_priority = codec_priority(a.codecid);
        let b_priority = codec_priority(b.codecid);
        b_priority.cmp(&a_priority).then(b.height.cmp(&a.height))
    });
    sorted.first().copied()
}

fn codec_priority(codecid: u64) -> u32 {
    match codecid {
        13 => 3,
        12 => 2,
        7  => 1,
        _  => 0,
    }
}

pub fn select_best_audio(audios: &[DashStream]) -> Option<&DashStream> {
    audios.iter().max_by_key(|a| a.bandwidth)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_video_info() {
        let json = r#"{"videoData":{"title":"My Video","aid":123456,"cid":78910}}"#;
        let result = extract_video_info(json);
        assert_eq!(result, Some(("My Video".to_string(), 123456, 78910)));
    }

    #[test]
    fn test_parse_dash_streams() {
        let json = r#"{
            "data": {
                "dash": {
                    "video": [
                        {"id": 80, "baseUrl": "https://video.url/1080p", "width": 1920, "height": 1080, "codecid": 7, "bandwidth": 3000000},
                        {"id": 64, "baseUrl": "https://video.url/720p", "width": 1280, "height": 720, "codecid": 7, "bandwidth": 1500000}
                    ],
                    "audio": [
                        {"id": 30280, "baseUrl": "https://audio.url/192k", "width": 0, "height": 0, "codecid": 0, "bandwidth": 192000},
                        {"id": 30216, "baseUrl": "https://audio.url/128k", "width": 0, "height": 0, "codecid": 0, "bandwidth": 128000}
                    ]
                }
            }
        }"#;

        let (videos, audios) = parse_dash_streams(json);
        assert_eq!(videos.len(), 2);
        assert_eq!(audios.len(), 2);

        let best_video = select_best_video(&videos);
        assert!(best_video.is_some());
        assert_eq!(best_video.unwrap().height, 1080);

        let best_audio = select_best_audio(&audios);
        assert!(best_audio.is_some());
        assert_eq!(best_audio.unwrap().bandwidth, 192000);
    }
}

#![allow(dead_code)]

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{self, Read, Write};

#[derive(Deserialize)]
struct BrowserMessage {
    #[serde(rename = "type")]
    msg_type: String,
    url: Option<String>,
    filename: Option<String>,
    platform: Option<String>,
    #[serde(rename = "pageUrl")]
    page_url: Option<String>,
    #[serde(rename = "audioUrl")]
    audio_url: Option<String>,
    #[serde(rename = "requestHeaders")]
    request_headers: Option<HashMap<String, String>>,
    #[serde(rename = "audioRequestHeaders")]
    audio_request_headers: Option<HashMap<String, String>>,
    #[serde(rename = "formatSelector")]
    format_selector: Option<String>,
    #[serde(rename = "contentLength")]
    content_length: Option<u64>,
    referer: Option<String>,
    candidates: Option<Vec<Candidate>>,
    tab_id: Option<u64>,
}

#[derive(Serialize, Deserialize, Clone)]
struct Candidate {
    url: String,
    filename: String,
    mime_type: String,
    source: String,
}

#[derive(Serialize)]
struct NmhResponse {
    status: String,
    message: String,
}

fn read_message() -> Result<BrowserMessage, String> {
    let mut len_buf = [0u8; 4];
    io::stdin().read_exact(&mut len_buf).map_err(|e| e.to_string())?;
    let len = u32::from_ne_bytes(len_buf) as usize;
    let mut msg_buf = vec![0u8; len];
    io::stdin().read_exact(&mut msg_buf).map_err(|e| e.to_string())?;
    serde_json::from_slice(&msg_buf).map_err(|e| e.to_string())
}

fn write_message(msg: &NmhResponse) -> Result<(), String> {
    let json = serde_json::to_vec(msg).map_err(|e| e.to_string())?;
    let len = (json.len() as u32).to_ne_bytes();
    io::stdout().write_all(&len).map_err(|e| e.to_string())?;
    io::stdout().write_all(&json).map_err(|e| e.to_string())?;
    io::stdout().flush().map_err(|e| e.to_string())?;
    Ok(())
}

fn forward_to_tauri(msg: &BrowserMessage) -> Result<(), String> {
    let port_path = std::env::temp_dir().join("video-tool-port.txt");
    let port_str =
        std::fs::read_to_string(&port_path).map_err(|_| "Tauri not running".to_string())?;
    let port: u16 = port_str
        .trim()
        .parse()
        .map_err(|_| "invalid port".to_string())?;

    let body = serde_json::json!({
        "url": msg.url,
        "filename": msg.filename,
        "platform": msg.platform,
        "pageUrl": msg.page_url,
        "audioUrl": msg.audio_url,
        "requestHeaders": msg.request_headers,
        "audioRequestHeaders": msg.audio_request_headers,
        "formatSelector": msg.format_selector,
        "contentLength": msg.content_length,
        "referer": msg.referer,
    });

    let _response = ureq::post(&format!("http://127.0.0.1:{}/download", port))
        .header("Content-Type", "application/json")
        .send_json(body)
        .map_err(|e| format!("HTTP error: {}", e))?;

    Ok(())
}

fn main() {
    while let Ok(msg) = read_message() {
        match msg.msg_type.as_str() {
            "download" | "DOWNLOAD_NOW" => match forward_to_tauri(&msg) {
                Ok(()) => {
                    let _ = write_message(&NmhResponse {
                        status: "ok".to_string(),
                        message: "download added".to_string(),
                    });
                }
                Err(e) => {
                    let _ = write_message(&NmhResponse {
                        status: "error".to_string(),
                        message: e,
                    });
                }
            },
            "candidates" | "DOWNLOAD_CANDIDATES" => {
                let _ = write_message(&NmhResponse {
                    status: "ok".to_string(),
                    message: "received".to_string(),
                });
            }
            _ => {
                let _ = write_message(&NmhResponse {
                    status: "ok".to_string(),
                    message: "received".to_string(),
                });
            }
        }
    }
}

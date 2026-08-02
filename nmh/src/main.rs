#![allow(dead_code)]

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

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

    let post = || {
        let port_path = std::env::temp_dir().join("koru-port.txt");
        let port_str =
            std::fs::read_to_string(&port_path).map_err(|_| "Tauri not running".to_string())?;
        let port: u16 = port_str
            .trim()
            .parse()
            .map_err(|_| "invalid port".to_string())?;
        ureq::post(&format!("http://127.0.0.1:{port}/download"))
            .header("Content-Type", "application/json")
            .send_json(body.clone())
            .map_err(|e| format!("HTTP error: {e}"))?;
        Ok::<(), String>(())
    };

    if post().is_ok() {
        return Ok(());
    }

    // 桌面端未运行：启动它并等待 HTTP API 就绪，然后重试。
    launch_koru()?;
    wait_for_tauri(Duration::from_secs(15))?;
    post()
}

/// nmh 与 Koru.exe 同装于安装目录下（nmh 位于其子目录 NativeMessagingHosts），
/// 因此可通过自身路径推断 Koru.exe 的位置，与用户选择的安装目录无关。
fn launch_koru() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("cannot locate nmh: {e}"))?;
    let koru_exe = exe
        .parent()
        .and_then(|dir| dir.parent())
        .map(|dir| dir.join("Koru.exe"))
        .ok_or_else(|| "cannot infer install directory".to_string())?;
    if !koru_exe.exists() {
        return Err(format!("Koru.exe not found at {}", koru_exe.display()));
    }
    Command::new(&koru_exe)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("failed to launch {}: {e}", koru_exe.display()))?;
    Ok(())
}

fn tauri_health_ok() -> bool {
    let port_path = std::env::temp_dir().join("koru-port.txt");
    let Ok(port_str) = std::fs::read_to_string(&port_path) else {
        return false;
    };
    let Ok(port) = port_str.trim().parse::<u16>() else {
        return false;
    };
    match ureq::get(&format!("http://127.0.0.1:{port}/health")).call() {
        Ok(resp) => resp.status() == 200,
        Err(_) => false,
    }
}

fn wait_for_tauri(timeout: Duration) -> Result<(), String> {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if tauri_health_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    Err("Koru did not start in time".to_string())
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

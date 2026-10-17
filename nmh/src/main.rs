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
    /// 仅在扩展请求握手时下发，供其直连本地 HTTP API 时携带。
    #[serde(skip_serializing_if = "Option::is_none")]
    token: Option<String>,
}

/// Chrome Native Messaging 单条消息上限 1MB。不设上限的话，
/// 一段伪造的长度前缀就能让 host 分配巨量内存。
const MAX_MESSAGE_BYTES: usize = 1024 * 1024;

fn read_message() -> Result<BrowserMessage, String> {
    let mut len_buf = [0u8; 4];
    io::stdin().read_exact(&mut len_buf).map_err(|e| e.to_string())?;
    let len = u32::from_ne_bytes(len_buf) as usize;
    if len > MAX_MESSAGE_BYTES {
        return Err(format!("message too large: {len} bytes"));
    }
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

/// 解析端口文件内容。格式为 `<port>\n<token>`（首行为端口的旧格式仍兼容，
/// 只是拿不到令牌，会因鉴权失败而退回"启动桌面端后重试"的路径）。
///
/// 必须只读首行：端口文件是两行，整份内容 parse 成 u16 必然失败。
fn parse_port_file(contents: &str) -> Option<(u16, String)> {
    let mut lines = contents.lines();
    let port: u16 = lines.next()?.trim().parse().ok()?;
    let token = lines.next().unwrap_or("").trim().to_string();
    Some((port, token))
}

fn read_port_file() -> Result<(u16, String), String> {
    let port_path = std::env::temp_dir().join("koru-port.txt");
    let contents = std::fs::read_to_string(&port_path).map_err(|_| "Tauri not running".to_string())?;
    parse_port_file(&contents).ok_or_else(|| "invalid port".to_string())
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
        let (port, token) = read_port_file()?;
        ureq::post(&format!("http://127.0.0.1:{port}/download"))
            .header("Content-Type", "application/json")
            .header("X-Koru-Token", &token)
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
    // 复用 read_port_file：端口文件是 `<port>\n<token>`，这里的解析规则
    // 必须与握手/转发完全一致，否则健康检查恒失败、wait_for_tauri 白等 15 秒。
    let Ok((port, _token)) = read_port_file() else {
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
            // 扩展启动/重连时握手：把端口与令牌交给它，供直连 HTTP API 兜底使用。
            // 令牌只走 Native Messaging（仅本扩展可调），不落到网页可读的位置。
            "handshake" | "HANDSHAKE" => {
                let response = match read_port_file() {
                    Ok((port, token)) => NmhResponse {
                        status: "ok".to_string(),
                        message: port.to_string(),
                        token: Some(token),
                    },
                    Err(e) => NmhResponse {
                        status: "error".to_string(),
                        message: e,
                        token: None,
                    },
                };
                let _ = write_message(&response);
            }
            "download" | "DOWNLOAD_NOW" => match forward_to_tauri(&msg) {
                Ok(()) => {
                    let _ = write_message(&NmhResponse {
                        status: "ok".to_string(),
                        message: "download added".to_string(),
                        token: None,
                    });
                }
                Err(e) => {
                    let _ = write_message(&NmhResponse {
                        status: "error".to_string(),
                        message: e,
                        token: None,
                    });
                }
            },
            "candidates" | "DOWNLOAD_CANDIDATES" => {
                let _ = write_message(&NmhResponse {
                    status: "ok".to_string(),
                    message: "received".to_string(),
                    token: None,
                });
            }
            _ => {
                let _ = write_message(&NmhResponse {
                    status: "ok".to_string(),
                    message: "received".to_string(),
                    token: None,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::parse_port_file;

    /// 端口文件是两行（port + token）。曾经这里把整份内容 parse 成 u16，
    /// 导致 `tauri_health_ok` 恒为 false、`wait_for_tauri` 白等 15 秒后失败。
    #[test]
    fn parses_two_line_port_file() {
        let token = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        assert_eq!(
            parse_port_file(&format!("17320\n{token}")),
            Some((17320, token.to_string()))
        );
        // Windows 上的端口文件是 CRLF
        assert_eq!(
            parse_port_file(&format!("17320\r\n{token}")),
            Some((17320, token.to_string()))
        );
    }

    /// 旧格式（只有端口）仍需可解析，只是拿不到令牌。
    #[test]
    fn parses_legacy_port_only_file() {
        assert_eq!(parse_port_file("17320"), Some((17320, String::new())));
        assert_eq!(parse_port_file("17320\n"), Some((17320, String::new())));
    }

    #[test]
    fn rejects_missing_or_invalid_port() {
        assert_eq!(parse_port_file(""), None);
        assert_eq!(parse_port_file("\n0123456789abcdef"), None);
        assert_eq!(parse_port_file("not-a-port\n0123456789abcdef"), None);
        // 端口越界（> 65535）
        assert_eq!(parse_port_file("70000"), None);
    }
}
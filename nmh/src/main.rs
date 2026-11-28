#![allow(dead_code)]

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Chrome 扩展发来的消息。字段名必须与 `extension/src/service.ts` 的
/// postMessage 保持一致（camelCase），否则 serde 只能拿到 None / 缺字段。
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
    #[serde(rename = "outputFormat")]
    output_format: Option<String>,
    #[serde(rename = "subtitleUrls")]
    subtitle_urls: Option<String>,
    #[serde(rename = "subtitleLangs")]
    subtitle_langs: Option<String>,
    referer: Option<String>,
    candidates: Option<Vec<Candidate>>,
    // 扩展发的是 camelCase 的 tabId（service.ts:281）；字段名不一致时 Option
    // 只会静默变成 None，看不出契约已经断了，所以显式 rename 对齐。
    #[serde(rename = "tabId")]
    tab_id: Option<u64>,
}

/// 扩展侧 Candidate 是 camelCase（extension/src/types.ts:14-38 的 `mimeType`），
/// 且不同平台会带很多本宿主不用的字段（height/formatSelector/subtitles...）。
/// 这里用 camelCase 对齐 + 缺失字段给默认值，避免“字段名对不上 → serde 解析失败
/// → 整个宿主退出”的契约事故。多余字段 serde 默认忽略，不要加 deny_unknown_fields。
#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Candidate {
    url: String,
    #[serde(default)]
    filename: String,
    #[serde(default)]
    mime_type: String,
    #[serde(default)]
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

/// 读取一条消息时的两类失败。必须区分：JSON 坏了但长度前缀已消费完，流仍然
/// 对齐，可以回错误继续；长度超限/管道坏了则无法重新同步消息边界，只能退出。
enum ReadError {
    /// 消息体已完整读出，但 JSON 结构不合法（字段对不上等）。可回错误后继续。
    Parse(String),
    /// 长度前缀不可信或 stdin I/O 失败，无法重新同步，进程必须退出。
    Fatal(String),
}

/// 读一条消息。
/// - `Ok(Some(msg))`：成功解析；
/// - `Ok(None)`：stdin EOF（Chrome 关闭端口 / 浏览器退出），主循环正常结束；
/// - `Err(Parse)`：JSON 解析失败，调用方回 `status:"error"` 后继续；
/// - `Err(Fatal)`：长度前缀超限或底层 I/O 错误，调用方退出。
fn read_message() -> Result<Option<BrowserMessage>, ReadError> {
    let mut len_buf = [0u8; 4];
    if let Err(e) = io::stdin().read_exact(&mut len_buf) {
        // Chrome 关闭端口时 stdin 在消息边界上 EOF，read_exact 报 UnexpectedEof；
        // “长度前缀只读了一半”同样报这个错，但两种情况下流都已不可用，按正常
        // 退出处理（与旧实现的 while let Ok 行为一致，只是不再吞掉其它 I/O 错误）。
        return match e.kind() {
            io::ErrorKind::UnexpectedEof => Ok(None),
            _ => Err(ReadError::Fatal(format!("read length prefix: {e}"))),
        };
    }
    let len = u32::from_ne_bytes(len_buf) as usize;
    if len > MAX_MESSAGE_BYTES {
        return Err(ReadError::Fatal(format!("message too large: {len} bytes")));
    }
    let mut msg_buf = vec![0u8; len];
    io::stdin()
        .read_exact(&mut msg_buf)
        .map_err(|e| ReadError::Fatal(format!("read message body: {e}")))?;
    parse_message(&msg_buf).map(Some).map_err(ReadError::Parse)
}

/// 单独抽出 JSON 解析，便于用扩展的真实消息形状写契约测试。
fn parse_message(bytes: &[u8]) -> Result<BrowserMessage, String> {
    serde_json::from_slice(bytes).map_err(|e| e.to_string())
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
    let contents =
        std::fs::read_to_string(&port_path).map_err(|_| "Tauri not running".to_string())?;
    parse_port_file(&contents).ok_or_else(|| "invalid port".to_string())
}

fn download_body(msg: &BrowserMessage) -> serde_json::Value {
    serde_json::json!({
        "url": msg.url,
        "filename": msg.filename,
        "platform": msg.platform,
        "pageUrl": msg.page_url,
        "audioUrl": msg.audio_url,
        "requestHeaders": msg.request_headers,
        "audioRequestHeaders": msg.audio_request_headers,
        "formatSelector": msg.format_selector,
        "contentLength": msg.content_length,
        "outputFormat": msg.output_format,
        "subtitleUrls": msg.subtitle_urls,
        "subtitleLangs": msg.subtitle_langs,
        "referer": msg.referer,
    })
}

fn forward_to_tauri(msg: &BrowserMessage) -> Result<(), String> {
    let body = download_body(msg);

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
    #[cfg(target_os = "windows")]
    const APP_BINARY: &str = "Koru.exe";
    #[cfg(target_os = "macos")]
    const APP_BINARY: &str = "Koru";
    #[cfg(all(unix, not(target_os = "macos")))]
    const APP_BINARY: &str = "koru";

    let exe = std::env::current_exe().map_err(|e| format!("cannot locate nmh: {e}"))?;
    let host_dir = exe
        .parent()
        .ok_or_else(|| "cannot infer host directory".to_string())?;
    let koru_exe = std::fs::read_to_string(host_dir.join("app-path.txt"))
        .ok()
        .map(|path| PathBuf::from(path.trim()))
        .filter(|path| path.is_file())
        .or_else(|| {
            host_dir
                .parent()
                .map(|dir| dir.join(APP_BINARY))
                .filter(|path| path.is_file())
        })
        .ok_or_else(|| format!("{APP_BINARY} not found next to native host"))?;
    if !koru_exe.exists() {
        return Err(format!("{APP_BINARY} not found at {}", koru_exe.display()));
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
    loop {
        let msg = match read_message() {
            Ok(Some(msg)) => msg,
            // stdin EOF：Chrome 关闭端口 / 浏览器退出，正常结束。
            Ok(None) => break,
            Err(ReadError::Parse(e)) => {
                // JSON 坏了但长度前缀已消费完，流仍对齐：回 error 让扩展可见，
                // 然后继续等下一条。旧实现会让整个宿主在这里静默退出。
                let _ = write_message(&NmhResponse {
                    status: "error".to_string(),
                    message: e,
                    token: None,
                });
                continue;
            }
            Err(ReadError::Fatal(e)) => {
                // 长度前缀超限 / 管道损坏，消息边界已丢失，只能退出。
                eprintln!("koru-nmh: fatal protocol error: {e}");
                break;
            }
        };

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
    use super::{download_body, parse_message, parse_port_file};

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

    /// 契约测试：扩展真实发的 candidates 消息是 camelCase（service.ts:277-283），
    /// 且带很多本宿主不用的额外字段。`mimeType` 必须被接受——旧结构体只认
    /// `mime_type`，遇到扩展消息会解析失败并把整个宿主带下线。
    #[test]
    fn parses_extension_candidates_message() {
        let payload = r#"{
            "type": "candidates",
            "tabId": 7,
            "candidates": [
                {
                    "url": "https://x/a.mp4",
                    "filename": "a.mp4",
                    "mimeType": "video/mp4",
                    "source": "generic",
                    "extraField": 1
                }
            ]
        }"#;
        let msg =
            parse_message(payload.as_bytes()).expect("extension candidates payload must parse");
        assert_eq!(msg.msg_type, "candidates");
        assert_eq!(msg.tab_id, Some(7));
        let candidates = msg.candidates.expect("candidates should be present");
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].url, "https://x/a.mp4");
        assert_eq!(candidates[0].filename, "a.mp4");
        // camelCase 的 mimeType 必须映射到 mime_type 字段
        assert_eq!(candidates[0].mime_type, "video/mp4");
        assert_eq!(candidates[0].source, "generic");
    }

    /// filename/mime_type/source 缺失时不应让整条消息失败（防御性默认值）。
    #[test]
    fn candidate_missing_optional_fields_use_defaults() {
        let msg =
            parse_message(br#"{"type":"candidates","candidates":[{"url":"https://x/a.mp4"}]}"#)
                .expect("candidate with only url must parse");
        let candidate = &msg.candidates.expect("candidates should be present")[0];
        assert_eq!(candidate.filename, "");
        assert_eq!(candidate.mime_type, "");
        assert_eq!(candidate.source, "");
    }

    /// 坏 JSON 只返回 Err，由主循环回 status:"error" 后继续，不应 panic/退出。
    #[test]
    fn malformed_json_returns_error() {
        assert!(parse_message(b"{not json").is_err());
    }

    /// 契约测试：扩展 fallback 会发 outputFormat / subtitleUrls（service.ts:170），
    /// 宿主转发给桌面 API 的 body 必须把它们带上。serde 默认忽略未知字段，
    /// 漏一个字段不会报错——只会让 B站 mp3 请求退回页面 URL、字幕永不下载。
    #[test]
    fn forwards_output_format_and_subtitles() {
        let payload = r#"{
            "type": "download",
            "url": "https://x/a.mp4",
            "outputFormat": "mp3",
            "subtitleUrls": "[{\"lang\":\"zh\",\"url\":\"https://x/zh.vtt\"}]",
            "subtitleLangs": "zh"
        }"#;
        let msg = parse_message(payload.as_bytes()).expect("download payload must parse");
        let body = download_body(&msg);
        assert_eq!(body["outputFormat"], "mp3");
        assert_eq!(
            body["subtitleUrls"],
            "[{\"lang\":\"zh\",\"url\":\"https://x/zh.vtt\"}]"
        );
        assert_eq!(body["subtitleLangs"], "zh");
    }

    /// 桌面 API 的 DownloadRequest（server.rs:38-56）接受的键，宿主必须原样转发。
    /// 这里逐一断言，避免以后再加字段时又漏掉一处。
    #[test]
    fn forwards_every_field_desktop_api_accepts() {
        let payload = r#"{
            "type": "download",
            "url": "https://x/a.mp4",
            "filename": "a.mp4",
            "platform": "bilibili",
            "pageUrl": "https://x/page",
            "audioUrl": "https://x/a.m4a",
            "requestHeaders": {"cookie": "k=v"},
            "audioRequestHeaders": {"referer": "https://x"},
            "formatSelector": "bestvideo",
            "contentLength": 123,
            "referer": "https://x/page",
            "outputFormat": "mp3",
            "subtitleUrls": "[]",
            "subtitleLangs": "zh"
        }"#;
        let msg = parse_message(payload.as_bytes()).expect("download payload must parse");
        let body = download_body(&msg);
        for key in [
            "url",
            "filename",
            "platform",
            "pageUrl",
            "audioUrl",
            "requestHeaders",
            "audioRequestHeaders",
            "formatSelector",
            "contentLength",
            "referer",
            "outputFormat",
            "subtitleUrls",
            "subtitleLangs",
        ] {
            assert!(body.get(key).is_some(), "body must carry `{key}`");
        }
    }
}

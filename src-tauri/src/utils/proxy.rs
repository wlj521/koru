#[cfg(target_os = "windows")]
use winreg::enums::HKEY_CURRENT_USER;
#[cfg(target_os = "windows")]
use winreg::RegKey;

pub(crate) fn configured_proxy_url() -> Option<String> {
    env_proxy_url().or_else(windows_internet_proxy_url)
}

fn env_proxy_url() -> Option<String> {
    ["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy"]
        .into_iter()
        .filter_map(|name| std::env::var(name).ok())
        .map(|value| value.trim().to_string())
        .find(|value| !value.is_empty())
        .map(normalize_proxy_url)
}

#[cfg(target_os = "windows")]
fn windows_internet_proxy_url() -> Option<String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let settings = hkcu
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Internet Settings")
        .ok()?;
    let proxy_enabled: u32 = settings.get_value("ProxyEnable").ok()?;
    if proxy_enabled == 0 {
        return None;
    }
    let proxy_server: String = settings.get_value("ProxyServer").ok()?;
    proxy_from_proxy_server(&proxy_server).map(normalize_proxy_url)
}

#[cfg(not(target_os = "windows"))]
fn windows_internet_proxy_url() -> Option<String> {
    None
}

fn proxy_from_proxy_server(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    if !trimmed.contains(';') {
        return Some(trimmed.to_string());
    }
    for key in ["https", "http", "socks"] {
        if let Some(proxy) = trimmed.split(';').find_map(|part| {
            let (name, proxy) = part.split_once('=')?;
            name.eq_ignore_ascii_case(key)
                .then(|| proxy.trim().to_string())
        }) {
            if !proxy.is_empty() {
                return Some(proxy);
            }
        }
    }
    None
}

fn normalize_proxy_url(value: String) -> String {
    if value.contains("://") {
        value
    } else {
        format!("http://{value}")
    }
}

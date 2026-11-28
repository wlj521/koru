use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::utils::mutex::SafeLock;

#[cfg(target_os = "windows")]
use winreg::enums::HKEY_CURRENT_USER;
#[cfg(target_os = "windows")]
use winreg::RegKey;

/// 代理可用性探测结论的缓存时长：一次探测最多阻塞 `PROBE_TIMEOUT`，
/// 之后 60 秒内直接复用，代理开/关最迟一分钟后被感知。
const PROBE_TTL: Duration = Duration::from_secs(60);
/// 本地代理端口不通时通常是「立即拒绝」，不需要等太久。
/// 这个探测发生在 async 上下文里，超时越长越容易拖住 tokio worker。
const PROBE_TIMEOUT: Duration = Duration::from_millis(800);

fn configured_proxy_url() -> Option<String> {
    env_proxy_url().or_else(windows_internet_proxy_url)
}

/// 实际应当使用的代理：既要配置过，端口也得真的在监听。
/// 代理软件关掉之后 `HTTP(S)_PROXY` 环境变量常常残留（或注册表 ProxyServer 还指着
/// 已退出的本地端口），此时继续走代理只会 connection refused；直连才是对的——
/// 浏览器此刻也是直连的，B站直链正是按浏览器 IP 签发的。
pub(crate) fn usable_proxy_url() -> Option<String> {
    let configured = configured_proxy_url();
    {
        let cached = probe_cache().safe_lock();
        if let Some(probe) = cached.as_ref() {
            if probe.proxy == configured && probe.at.elapsed() < PROBE_TTL {
                return probe.proxy.clone().filter(|_| probe.reachable);
            }
        }
    } // 先放开锁再探测：持锁做 TCP 连接会阻塞同期所有其他调用方

    let reachable = configured.as_deref().is_some_and(proxy_is_listening);
    *probe_cache().safe_lock() = Some(Probe {
        at: Instant::now(),
        proxy: configured.clone(),
        reachable,
    });
    configured.filter(|_| reachable)
}

struct Probe {
    at: Instant,
    proxy: Option<String>,
    reachable: bool,
}

/// 这次请求到底走了什么链路，用于错误信息。"配了代理但代理没开"这种情况必须能一眼
/// 看出来，否则用户只会看到一句 connection refused。
pub(crate) fn proxy_route_note() -> String {
    let configured = configured_proxy_url();
    let usable = usable_proxy_url();
    match (configured.as_deref(), usable.as_deref()) {
        (Some(proxy), Some(_)) => format!("经由代理 {proxy}"),
        (Some(proxy), None) => format!("配置的代理 {proxy} 端口不通，本次走直连"),
        (None, _) => "直连（未配置代理）".to_string(),
    }
}

fn probe_cache() -> &'static Mutex<Option<Probe>> {
    static CACHE: OnceLock<Mutex<Option<Probe>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(None))
}

/// TCP 连一次代理端口。解析不出 host:port 时算“可用”——交给 reqwest 自己判断，
/// 不因探测器的猜测而绕开代理。
fn proxy_is_listening(proxy_url: &str) -> bool {
    match proxy_socket_addr(proxy_url) {
        Some(addr) => TcpStream::connect_timeout(&addr, PROBE_TIMEOUT).is_ok(),
        None => true,
    }
}

fn proxy_socket_addr(proxy_url: &str) -> Option<SocketAddr> {
    let authority = proxy_url
        .split_once("://")
        .map_or(proxy_url, |(_, rest)| rest)
        .split(['/', '?'])
        .next()?
        .rsplit('@')
        .next()?; // 去掉 user:pass@
    let (host, port) = authority.rsplit_once(':')?;
    let port: u16 = port.parse().ok()?;
    let host = host.trim_start_matches('[').trim_end_matches(']');
    if host.is_empty() {
        return None;
    }
    (host, port).to_socket_addrs().ok()?.next()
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

#[cfg(target_os = "windows")]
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proxy_addr_is_extracted_from_common_forms() {
        let loopback: SocketAddr = "127.0.0.1:7897".parse().unwrap();
        assert_eq!(proxy_socket_addr("http://127.0.0.1:7897"), Some(loopback));
        assert_eq!(proxy_socket_addr("127.0.0.1:7897"), Some(loopback));
        assert_eq!(
            proxy_socket_addr("http://user:pass@127.0.0.1:7897/pac"),
            Some(loopback)
        );
        assert_eq!(proxy_socket_addr("socks5://127.0.0.1:7897"), Some(loopback));
        // 没有显式端口：不探测
        assert_eq!(proxy_socket_addr("http://proxy.example.com"), None);
        assert_eq!(proxy_socket_addr("http://"), None);
    }

    #[test]
    fn listening_proxy_is_reachable_and_dead_one_is_not() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let live = format!("http://{}", listener.local_addr().unwrap());
        assert!(proxy_is_listening(&live));
        drop(listener);

        // 端口随进程结束而失效：指向一个没人监听的本地端口应当判为不可用
        let dead = "http://127.0.0.1:1";
        assert!(!proxy_is_listening(dead));
    }
}

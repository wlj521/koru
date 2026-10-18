//! 内网目标提示（产品决策：只提示、不拦截）。
//!
//! 扩展抓到的候选 URL 完全由页面控制。不做任何检查时，恶意页面可以把 `<video src>`
//! 指向 `127.0.0.1` / `192.168.x.x`，让桌面端替它访问内网。扩展侧的
//! `isSafeCandidateUrl` 只能拦住 IP 字面量，域名（`127.0.0.1.nip.io` 之类）能绕过。
//!
//! 这里在创建下载前解析目标地址，命中本机/内网时给确认窗口一句提示；按产品决策
//! **不阻断下载**，只在用户确认前把风险摆出来。

use std::net::{IpAddr, ToSocketAddrs};
use std::time::Duration;

/// 解析这些 URL 指向的地址；命中本机/内网时返回提示文案。
pub(crate) async fn private_target_warning(urls: Vec<String>) -> Option<String> {
    if urls.is_empty() {
        return None;
    }
    // DNS 是阻塞调用，且域名由页面控制：限时 1 秒，不能让确认窗口等一个恶意慢 DNS。
    let result = tokio::time::timeout(
        Duration::from_secs(1),
        tokio::task::spawn_blocking(move || find_private_target(&urls)),
    )
    .await
    .ok()?
    .ok()?;
    result.map(|(host, ip)| {
        // IP 字面量时 host 和 ip 是同一个值，别显示成 "1.2.3.4（1.2.3.4）"。
        let target = if host == ip.to_string() {
            ip.to_string()
        } else {
            format!("{host}（{ip}）")
        };
        format!(
            "该链接指向本机/内网地址 {target}，可能被网页用来探测你的局域网设备；确认来源可信再继续。"
        )
    })
}

fn find_private_target(urls: &[String]) -> Option<(String, IpAddr)> {
    for raw in urls {
        let Ok(parsed) = reqwest::Url::parse(raw) else {
            continue;
        };
        let Some(host) = parsed.host_str() else {
            continue;
        };
        // IPv6 字面量在 URL 里带方括号。
        let host_owned = host.trim_matches(['[', ']']).to_string();
        if let Ok(ip) = host_owned.parse::<IpAddr>() {
            if is_private_target(ip) {
                return Some((host_owned, ip));
            }
            continue;
        }
        // 域名：解析后逐个判断。DNS 失败不提示（真正请求时会报错）。
        let port = parsed.port_or_known_default().unwrap_or(80);
        let Ok(addrs) = (host_owned.as_str(), port).to_socket_addrs() else {
            continue;
        };
        for addr in addrs {
            if is_private_target(addr.ip()) {
                return Some((host_owned, addr.ip()));
            }
        }
    }
    None
}

/// 本机 / 私网 / 链路本地 / CGNAT / 云元数据等「内网目标」。
fn is_private_target(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local() // 含 169.254.169.254 云元数据地址
                || v4.is_unspecified()
                || v4.is_broadcast()
                || v4.is_multicast()
                // 100.64.0.0/10（运营商级 NAT）
                || (v4.octets()[0] == 100 && (64..=127).contains(&v4.octets()[1]))
        }
        IpAddr::V6(v6) => {
            if v6.is_loopback() || v6.is_unspecified() || v6.is_multicast() {
                return true;
            }
            let segments = v6.segments();
            // fc00::/7 唯一本地地址、fe80::/10 链路本地
            if (segments[0] & 0xfe00) == 0xfc00 || (segments[0] & 0xffc0) == 0xfe80 {
                return true;
            }
            // ::ffff:10.0.0.1 这类 IPv4-mapped 按 IPv4 规则再判一次
            v6.to_ipv4_mapped()
                .is_some_and(|v4| is_private_target(IpAddr::V4(v4)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::is_private_target;
    use std::net::IpAddr;

    fn private(ip: &str) -> bool {
        is_private_target(ip.parse::<IpAddr>().expect("valid ip"))
    }

    #[test]
    fn private_and_loopback_targets_are_flagged() {
        for ip in [
            "127.0.0.1",
            "10.0.0.5",
            "172.16.3.4",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "0.0.0.0",
            "::1",
            "fc00::1",
            "fe80::1",
            "::ffff:10.0.0.1",
            "::ffff:192.168.0.1",
        ] {
            assert!(private(ip), "{ip} 应判定为内网目标");
        }
    }

    #[test]
    fn public_targets_are_not_flagged() {
        for ip in [
            "8.8.8.8",
            "1.1.1.1",
            "203.0.113.7",
            "172.15.0.1",
            "172.32.0.1",
            "2400:3200::1",
            "::ffff:8.8.8.8",
        ] {
            assert!(!private(ip), "{ip} 不应判定为内网目标");
        }
    }
}

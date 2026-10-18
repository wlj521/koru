//! 本地 HTTP API 的访问令牌。
//!
//! 服务只监听 127.0.0.1，但本机上的**任意进程**都能访问 loopback 端口。
//! 没有令牌时，`/serve?path=` 等于"任意文件读取"，`/download` 等于"任意路径写入"。
//!
//! 令牌保存在数据目录（`%LOCALAPPDATA%\Koru\api-token.txt`），随进程重启保持稳定，
//! 这样浏览器扩展不需要在每次启动后重新获取。

use std::path::PathBuf;

/// 读取或创建令牌。写入失败时返回内存中的临时令牌（仅本次运行有效）。
pub fn load_or_create() -> String {
    let path = token_path();
    if let Ok(existing) = std::fs::read_to_string(&path) {
        let trimmed = existing.trim();
        if is_valid(trimmed) {
            return trimmed.to_string();
        }
    }

    let token = generate();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    if std::fs::write(&path, &token).is_err() {
        log::error!("[api] 无法写入令牌文件，本次运行使用临时令牌（扩展需重新获取）");
    }
    token
}

/// 令牌是否匹配。空期望值视为"未启用校验"，直接放行。
pub fn matches(expected: &str, provided: Option<&str>) -> bool {
    if expected.is_empty() {
        return true;
    }
    match provided {
        Some(value) => constant_time_eq(expected.as_bytes(), value.as_bytes()),
        None => false,
    }
}

fn token_path() -> PathBuf {
    crate::utils::path::koru_data_dir().join("api-token.txt")
}

fn is_valid(value: &str) -> bool {
    // 32 字节随机数的 hex 形式；过短的值多半是残留/损坏，重新生成
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

fn generate() -> String {
    // 用 uuid v4 拼两次得到 256 位熵，避免额外引入 rand 依赖
    let a = uuid::Uuid::new_v4().simple().to_string();
    let b = uuid::Uuid::new_v4().simple().to_string();
    format!("{a}{b}")
}

/// 定长比较，避免按字节提前返回泄露前缀信息。
fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_token_is_64_hex_chars() {
        let token = generate();
        assert_eq!(token.len(), 64);
        assert!(token.bytes().all(|b| b.is_ascii_hexdigit()));
        assert!(is_valid(&token));
    }

    #[test]
    fn malformed_tokens_are_rejected() {
        assert!(!is_valid(""));
        assert!(!is_valid("deadbeef"));
        // 非 hex
        assert!(!is_valid(&"z".repeat(64)));
    }

    #[test]
    fn empty_expectation_disables_the_check() {
        // 未启用校验时一律放行，避免把开发环境锁死
        assert!(matches("", None));
        assert!(matches("", Some("anything")));
    }

    #[test]
    fn token_must_match_exactly() {
        let token = generate();
        assert!(matches(&token, Some(&token)));
        assert!(!matches(&token, None));
        assert!(!matches(&token, Some("wrong")));
        // 前缀不算匹配
        assert!(!matches(&token, Some(&token[..32])));
    }
}

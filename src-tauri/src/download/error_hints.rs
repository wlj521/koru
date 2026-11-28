//! 把 ffmpeg / yt-dlp 的常见错误翻译成用户能看懂的原因。

pub(crate) fn manifest_error_hint(stderr: &str) -> Option<&'static str> {
    let lower = stderr.to_ascii_lowercase();
    if lower.contains("403") || lower.contains("forbidden") {
        Some("服务器拒绝访问（403），Cookie / Referer 可能已失效")
    } else if lower.contains("401") || lower.contains("unauthorized") {
        Some("需要登录或令牌已失效（401）")
    } else if lower.contains("404") || lower.contains("not found") {
        Some("清单或分片地址不存在（404）")
    } else if lower.contains("timed out") || lower.contains("timeout") {
        Some("网络超时")
    } else if lower.contains("decrypt") || lower.contains("drm") {
        Some("流受 DRM 或加密保护，无法解密")
    } else if lower.contains("unable to choose an output format")
        || lower.contains("invalid merge output format")
    {
        Some("输出容器或输出格式无效")
    } else if lower.contains("invalid data found") {
        Some("清单或分片格式无效")
    } else if lower.contains("unsupported") || lower.contains("protocol not found") {
        Some("流协议或编码不受支持")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_common_manifest_failures() {
        assert!(manifest_error_hint("Server returned 403 Forbidden").is_some());
        assert!(manifest_error_hint("HTTP error 404 Not Found").is_some());
        assert!(manifest_error_hint("decryption error").is_some());
        assert!(manifest_error_hint("Unable to choose an output format").is_some());
        assert!(manifest_error_hint("something exotic").is_none());
    }
}

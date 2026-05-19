use reqwest::Client;

use super::types::FileInfo;

pub async fn get_file_info(client: &Client, url: &str) -> Result<FileInfo, String> {
    let resp = client
        .head(url)
        .send()
        .await
        .map_err(|e| format!("HEAD request failed: {e}"))?;

    let size = resp
        .headers()
        .get(reqwest::header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0);

    let accept_ranges = resp
        .headers()
        .get(reqwest::header::ACCEPT_RANGES)
        .and_then(|v| v.to_str().ok())
        .map(|v| v == "bytes")
        .unwrap_or(false);

    let mime_type = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.to_string());

    Ok(FileInfo {
        size,
        accept_ranges,
        mime_type,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_get_file_info() {
        let client = Client::new();
        let url = "https://httpbin.org/response-headers?Content-Length=1000&Accept-Ranges=bytes";
        let info = get_file_info(&client, url).await.unwrap();
        assert_eq!(info.size, 1000);
        assert!(info.accept_ranges);
    }
}

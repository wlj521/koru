#![allow(dead_code)]

use reqwest::Client;
use tokio::io::AsyncWriteExt;

const MAX_RETRIES: u32 = 3;

pub async fn download_segment(
    client: &Client,
    url: &str,
    start: u64,
    end: u64,
    path: &std::path::Path,
) -> Result<(), String> {
    let range = format!("bytes={start}-{end}");

    for attempt in 0..MAX_RETRIES {
        let resp = client
            .get(url)
            .header(reqwest::header::RANGE, &range)
            .send()
            .await
            .map_err(|e| format!("segment request failed: {e}"))?;

        if !resp.status().is_success() && resp.status() != reqwest::StatusCode::PARTIAL_CONTENT {
            let status = resp.status();
            if attempt + 1 < MAX_RETRIES {
                tokio::time::sleep(std::time::Duration::from_secs(1 << attempt)).await;
                continue;
            }
            return Err(format!("segment download got HTTP {status}"));
        }

        let bytes = resp.bytes().await.map_err(|e| format!("read body: {e}"))?;

        let mut file = tokio::fs::File::create(path)
            .await
            .map_err(|e| format!("create file: {e}"))?;
        file.write_all(&bytes)
            .await
            .map_err(|e| format!("write file: {e}"))?;
        file.flush().await.map_err(|e| format!("flush: {e}"))?;

        return Ok(());
    }

    Err("max retries exceeded".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_download_segment() {
        let client = Client::new();
        let tmp = std::env::temp_dir().join("test_segment.tmp");
        let _ = tokio::fs::remove_file(&tmp).await;

        let url = "https://httpbin.org/bytes/100";
        download_segment(&client, url, 0, 99, &tmp)
            .await
            .unwrap();

        let meta = tokio::fs::metadata(&tmp).await.unwrap();
        assert_eq!(meta.len(), 100);
        let _ = tokio::fs::remove_file(&tmp).await;
    }
}

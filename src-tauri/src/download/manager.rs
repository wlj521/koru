#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use reqwest::Client;
use tokio::sync::Semaphore;

use super::engine::get_file_info;
use super::merge::merge_segments;
use super::segment::download_segment;
use super::types::FileInfo;

const MAX_CONCURRENT: usize = 4;

pub struct DownloadManager;

impl DownloadManager {
    pub async fn fetch_file_info(client: &Client, url: &str) -> Result<FileInfo, String> {
        get_file_info(client, url).await
    }

    pub async fn download(
        client: &Client,
        url: &str,
        dest: &Path,
        num_segments: u32,
    ) -> Result<(), String> {
        let info = get_file_info(client, url).await?;
        if info.size == 0 {
            return Err("zero-length file".into());
        }

        let segment_size = (info.size + u64::from(num_segments) - 1) / u64::from(num_segments);
        let temp_dir = dest.with_extension("parts");
        tokio::fs::create_dir_all(&temp_dir)
            .await
            .map_err(|e| format!("create temp dir: {e}"))?;

        let semaphore = Arc::new(Semaphore::new(MAX_CONCURRENT));
        let mut handles = Vec::new();

        for i in 0..num_segments {
            let start = u64::from(i) * segment_size;
            let end = if i == num_segments - 1 {
                info.size - 1
            } else {
                start + segment_size - 1
            };

            let part_path = temp_dir.join(format!("part_{i:04}"));
            let client = client.clone();
            let url = url.to_string();
            let permit = Arc::clone(&semaphore);

            handles.push(tokio::spawn(async move {
                let _acquired = permit.acquire().await.unwrap();
                download_segment(&client, &url, start, end, &part_path).await?;
                Ok::<_, String>(part_path)
            }));
        }

        let mut parts: Vec<PathBuf> = Vec::new();
        for h in handles {
            parts.push(h.await.map_err(|e| format!("join error: {e}"))??);
        }

        parts.sort_by_key(|p| {
            let name = p.file_stem().and_then(|n| n.to_str()).unwrap_or("");
            let idx: u32 = name.strip_prefix("part_").and_then(|s| s.parse().ok()).unwrap_or(0);
            idx
        });

        merge_segments(dest, &parts).await?;
        tokio::fs::remove_dir_all(&temp_dir)
            .await
            .map_err(|e| format!("cleanup: {e}"))?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_manager_download() {
        let client = Client::new();
        let url = "https://httpbin.org/bytes/1024";
        let tmp = std::env::temp_dir().join("manager_test_output.bin");
        let _ = tokio::fs::remove_file(&tmp).await;

        DownloadManager::download(&client, url, &tmp, 4).await.unwrap();

        let meta = tokio::fs::metadata(&tmp).await.unwrap();
        assert!(meta.len() >= 1024);
        let _ = tokio::fs::remove_file(&tmp).await;
    }
}

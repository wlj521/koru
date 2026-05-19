#![allow(dead_code)]

pub async fn merge_segments(output: &std::path::Path, parts: &[std::path::PathBuf]) -> Result<(), String> {
    let mut out = tokio::fs::File::create(output)
        .await
        .map_err(|e| format!("create output: {e}"))?;

    for part in parts {
        let mut f = tokio::fs::File::open(part)
            .await
            .map_err(|e| format!("open part {part:?}: {e}"))?;
        tokio::io::copy(&mut f, &mut out)
            .await
            .map_err(|e| format!("copy part {part:?}: {e}"))?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncWriteExt;

    #[tokio::test]
    async fn test_merge_segments() {
        let dir = std::env::temp_dir().join("merge_test");
        let _ = tokio::fs::remove_dir_all(&dir).await;
        tokio::fs::create_dir_all(&dir).await.unwrap();

        let part1 = dir.join("part1");
        let part2 = dir.join("part2");
        let output = dir.join("merged");

        {
            let mut f = tokio::fs::File::create(&part1).await.unwrap();
            f.write_all(b"hello ").await.unwrap();
        }
        {
            let mut f = tokio::fs::File::create(&part2).await.unwrap();
            f.write_all(b"world").await.unwrap();
        }

        merge_segments(&output, &[part1, part2]).await.unwrap();

        let content = tokio::fs::read_to_string(&output).await.unwrap();
        assert_eq!(content, "hello world");

        let _ = tokio::fs::remove_dir_all(&dir).await;
    }
}

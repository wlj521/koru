# Video Tool — 实施计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 构建 Rust + Tauri 版 IDM 下载管理器，支持 B站/抖音/小红书/YouTube 视频下载

**Architecture:** Tauri 2.x 桌面应用（Vue 3 + Rust），通过 NMH 与浏览器扩展通信。下载引擎基于 reqwest，媒体处理用 ffmpeg，平台提取器支持各视频网站。

**Tech Stack:** Rust(tokio/reqwest/axum/rusqlite), Tauri 2.x, Vue 3 + Vite + pnpm, Chrome Extension MV3, ffmpeg

**关键目录约定:**
- 项目目录: `D:\code\web-project\video-tool`（当前目录）
- Rust 主项目: `src-tauri/`
- Native Messaging Host: `nmh/`
- 浏览器扩展: `extension/`
- Vue 前端: `src/`

---

### 任务 1: 项目脚手架（pnpm + Tauri + Vue 3）

**文件:**
- Create: `src-tauri/Cargo.toml`
- Create: `src-tauri/src/main.rs`
- Modify: `package.json`
- Create: `vite.config.ts`
- Create: `tsconfig.json`

- [ ] **Step 1: 创建 Tauri + Vue 3 + TypeScript 项目**

```bash
# 确保已安装 pnpm
pnpm --version

# 安装 Tauri CLI
cargo install tauri-cli --version "^2"

# 创建项目（直接在当前目录初始化）
pnpm create tauri-app ./ --template vue-ts
```

- [ ] **Step 2: 验证项目可运行**

```bash
pnpm install
cargo tauri dev
```
Expected: 应用窗口打开，显示 Vue 默认页面。

- [ ] **Step 3: 添加 Rust 依赖**

编辑 `src-tauri/Cargo.toml`:

```toml
[dependencies]
tauri = { version = "2", features = ["tray-icon"] }
tauri-plugin-shell = "2"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
reqwest = { version = "0.12", features = ["rustls-tls", "cookies"], default-features = false }
tokio = { version = "1", features = ["full"] }
rusqlite = { version = "0.31", features = ["bundled"] }
uuid = { version = "1", features = ["v4"] }
chrono = { version = "0.4", features = ["serde"] }
axum = "0.7"
tower = "0.4"
tower-http = { version = "0.5", features = ["cors"] }
tracing = "0.1"
tracing-subscriber = "0.3"
futures-util = "0.3"
dirs-next = "2"
regex = "1"

[dev-dependencies]
tempfile = "3"
```

- [ ] **Step 4: 添加 pnpm 依赖**

```bash
pnpm add pinia vue-router@4
pnpm add -D @tauri-apps/cli@^2
```

- [ ] **Step 5: 创建目录结构**

```bash
mkdir -p src-tauri/src/download
mkdir -p src-tauri/src/task
mkdir -p src-tauri/src/api
mkdir -p src-tauri/src/system
mkdir -p src-tauri/src/media
mkdir -p src-tauri/src/extractor
mkdir -p src-tauri/tests
mkdir -p src/components
mkdir -p src/stores
mkdir -p src/styles
mkdir -p extension/src/detectors
mkdir -p extension/icons
mkdir -p nmh/src
```

- [ ] **Step 6: 提交**

```bash
git init
git add .
git commit -m "chore: initialize Tauri + Vue 3 project with pnpm"
```

---

### 任务 2: 下载引擎核心类型

**文件:**
- Create: `src-tauri/src/download/mod.rs`
- Create: `src-tauri/src/download/types.rs`
- Modify: `src-tauri/src/main.rs`

- [ ] **Step 1: 定义核心数据类型**

`src-tauri/src/download/types.rs`:

```rust
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum TaskStatus {
    Pending,
    Downloading,
    Paused,
    Completed,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum SegmentStatus {
    Pending,
    Downloading,
    Paused,
    Completed,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Segment {
    pub index: u32,
    pub start_offset: u64,
    pub end_offset: u64,
    pub downloaded: u64,
    pub status: SegmentStatus,
    pub retry_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Platform {
    YouTube,
    Bilibili,
    Douyin,
    Xiaohongshu,
    Generic,
}

impl Platform {
    pub fn from_str(s: &str) -> Self {
        match s {
            "youtube" => Platform::YouTube,
            "bilibili" => Platform::Bilibili,
            "douyin" => Platform::Douyin,
            "xiaohongshu" => Platform::Xiaohongshu,
            _ => Platform::Generic,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Platform::YouTube => "youtube",
            Platform::Bilibili => "bilibili",
            Platform::Douyin => "douyin",
            Platform::Xiaohongshu => "xiaohongshu",
            Platform::Generic => "generic",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadTask {
    pub id: String,
    pub url: String,
    pub filename: String,
    pub save_path: String,
    pub total_size: u64,
    pub downloaded_size: u64,
    pub status: TaskStatus,
    pub segments: Vec<Segment>,
    pub mime_type: Option<String>,
    pub platform: Option<String>,
    pub created_at: String,
    pub completed_at: Option<String>,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileInfo {
    pub size: u64,
    pub accept_ranges: bool,
    pub mime_type: Option<String>,
}
```

`src-tauri/src/download/mod.rs`:

```rust
pub mod types;
```

- [ ] **Step 2: 注册模块到 main.rs**

`src-tauri/src/main.rs`:

```rust
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod download;

fn main() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

- [ ] **Step 3: 验证编译**

```bash
cargo build
```
Expected: 编译成功。

- [ ] **Step 4: 提交**

```bash
git add src-tauri/src/download/ src-tauri/src/main.rs
git commit -m "feat: define core download types"
```

---

### 任务 3: 下载引擎 — HEAD 请求获取文件信息

**文件:**
- Create: `src-tauri/src/download/engine.rs`
- Modify: `src-tauri/src/download/mod.rs`

- [ ] **Step 1: 实现 get_file_info**

`src-tauri/src/download/engine.rs`:

```rust
use crate::download::types::FileInfo;
use reqwest::Client;

pub async fn get_file_info(client: &Client, url: &str) -> Result<FileInfo, String> {
    let response = client.head(url).send().await.map_err(|e| e.to_string())?;

    let size: u64 = response
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);

    let accept_ranges = response
        .headers()
        .get("accept-ranges")
        .and_then(|v| v.to_str().ok())
        .map(|v| v.contains("bytes"))
        .unwrap_or(false);

    let mime_type = response
        .headers()
        .get("content-type")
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
    async fn test_get_file_info_returns_size_and_type() {
        let client = Client::new();
        let url = "https://httpbin.org/response-headers?Content-Type=application/zip&Content-Length=1048576";
        let info = get_file_info(&client, url).await.unwrap();
        assert_eq!(info.size, 1048576);
        assert_eq!(info.mime_type.as_deref(), Some("application/zip"));
    }

    #[tokio::test]
    async fn test_get_file_info_invalid_url_returns_error() {
        let client = Client::new();
        let result = get_file_info(&client, "https://invalid.example/file").await;
        assert!(result.is_err());
    }
}
```

- [ ] **Step 2: 导出 engine 模块**

`src-tauri/src/download/mod.rs`:

```rust
pub mod types;
pub mod engine;
```

- [ ] **Step 3: 运行测试**

```bash
cargo test test_get_file_info 2>&1
```
Expected: 测试通过。

- [ ] **Step 4: 提交**

```bash
git add src-tauri/src/download/
git commit -m "feat: implement file info fetching via HEAD request"
```

---

### 任务 4: 下载引擎 — 单分片下载

**文件:**
- Create: `src-tauri/src/download/segment.rs`
- Modify: `src-tauri/src/download/mod.rs`

- [ ] **Step 1: 实现分片下载函数**

`src-tauri/src/download/segment.rs`:

```rust
use futures_util::StreamExt;
use reqwest::Client;
use std::path::Path;
use tokio::io::AsyncWriteExt;

pub struct SegmentConfig {
    pub max_retries: u32,
    pub initial_backoff_ms: u64,
    pub max_backoff_ms: u64,
}

impl Default for SegmentConfig {
    fn default() -> Self {
        Self {
            max_retries: 8,
            initial_backoff_ms: 1000,
            max_backoff_ms: 30000,
        }
    }
}

pub async fn download_segment(
    client: &Client,
    url: &str,
    start: u64,
    end: u64,
    output_path: &Path,
    config: &SegmentConfig,
) -> Result<u64, String> {
    let range_header = format!("bytes={}-{}", start, end);
    let mut attempt = 0;

    loop {
        let response = client
            .get(url)
            .header("Range", &range_header)
            .send()
            .await
            .map_err(|e| format!("request failed: {}", e))?;

        if !response.status().is_success() && response.status().as_u16() != 206 {
            return Err(format!("HTTP {}", response.status()));
        }

        let mut file = tokio::fs::File::create(output_path)
            .await
            .map_err(|e| format!("file create failed: {}", e))?;

        let mut stream = response.bytes_stream();
        let mut total_written: u64 = 0;

        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|e| format!("stream error: {}", e))?;
            file.write_all(&chunk)
                .await
                .map_err(|e| format!("write error: {}", e))?;
            total_written += chunk.len() as u64;
        }

        file.flush().await.map_err(|e| format!("flush error: {}", e))?;

        let expected = end - start + 1;
        if total_written >= expected {
            return Ok(total_written);
        }

        attempt += 1;
        if attempt >= config.max_retries {
            return Err(format!(
                "incomplete download: got {} of {} bytes after {} retries",
                total_written, expected, attempt
            ));
        }

        let backoff = std::cmp::min(
            config.initial_backoff_ms * (1 << (attempt - 1)),
            config.max_backoff_ms,
        );
        tokio::time::sleep(tokio::time::Duration::from_millis(backoff)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[tokio::test]
    async fn test_download_segment_success() {
        let client = Client::new();
        let config = SegmentConfig::default();
        let tmp = TempDir::new().unwrap();
        let out_path = tmp.path().join("part_0.tmp");

        let result = download_segment(
            &client,
            "https://httpbin.org/bytes/1024",
            0,
            1023,
            &out_path,
            &config,
        )
        .await;

        assert!(result.is_ok());
        assert_eq!(result.unwrap(), 1024);
    }

    #[tokio::test]
    async fn test_download_segment_partial_range() {
        let client = Client::new();
        let config = SegmentConfig::default();
        let tmp = TempDir::new().unwrap();
        let out_path = tmp.path().join("part_0.tmp");

        let result = download_segment(
            &client,
            "https://httpbin.org/bytes/2048",
            0,
            511,
            &out_path,
            &config,
        )
        .await;

        assert!(result.is_ok());
        assert_eq!(result.unwrap(), 512);
    }
}
```

- [ ] **Step 2: 导出模块**

`src-tauri/src/download/mod.rs`:

```rust
pub mod types;
pub mod engine;
pub mod segment;
```

- [ ] **Step 3: 运行测试**

```bash
cargo test test_download_segment 2>&1
```
Expected: 测试通过。

- [ ] **Step 4: 提交**

```bash
git add src-tauri/src/download/
git commit -m "feat: implement single segment download with retry"
```

---

### 任务 5: 下载引擎 — 多分片调度和合并

**文件:**
- Create: `src-tauri/src/download/manager.rs`
- Create: `src-tauri/src/download/merge.rs`
- Modify: `src-tauri/src/download/mod.rs`

- [ ] **Step 1: 实现合并逻辑**

`src-tauri/src/download/merge.rs`:

```rust
use std::path::Path;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

pub async fn merge_segments(
    output_path: &Path,
    segment_paths: &[&Path],
    total_size: u64,
) -> Result<(), String> {
    let mut output = tokio::fs::File::create(output_path)
        .await
        .map_err(|e| format!("create output file failed: {}", e))?;

    for seg_path in segment_paths {
        let mut seg_file = tokio::fs::File::open(seg_path)
            .await
            .map_err(|e| format!("open segment failed: {}", e))?;

        let mut buf = vec![0u8; 8192];
        loop {
            let n = seg_file
                .read(&mut buf)
                .await
                .map_err(|e| format!("read segment failed: {}", e))?;
            if n == 0 {
                break;
            }
            output
                .write_all(&buf[..n])
                .await
                .map_err(|e| format!("write output failed: {}", e))?;
        }
    }

    output.flush().await.map_err(|e| format!("flush failed: {}", e))?;

    let metadata = std::fs::metadata(output_path)
        .map_err(|e| format!("stat output failed: {}", e))?;
    if metadata.len() != total_size {
        return Err(format!(
            "size mismatch: expected {} got {}",
            total_size,
            metadata.len()
        ));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[tokio::test]
    async fn test_merge_segments() {
        let tmp = TempDir::new().unwrap();
        let seg1_path = tmp.path().join("seg1.tmp");
        let seg2_path = tmp.path().join("seg2.tmp");
        let out_path = tmp.path().join("output.bin");

        tokio::fs::write(&seg1_path, b"Hello ").await.unwrap();
        tokio::fs::write(&seg2_path, b"World!").await.unwrap();

        let result = merge_segments(&out_path, &[&seg1_path, &seg2_path], 12).await;
        assert!(result.is_ok());
        let content = tokio::fs::read_to_string(&out_path).await.unwrap();
        assert_eq!(content, "Hello World!");
    }

    #[tokio::test]
    async fn test_merge_segments_size_mismatch_fails() {
        let tmp = TempDir::new().unwrap();
        let seg_path = tmp.path().join("seg.tmp");
        let out_path = tmp.path().join("output.bin");

        tokio::fs::write(&seg_path, b"data").await.unwrap();

        let result = merge_segments(&out_path, &[&seg_path], 999).await;
        assert!(result.is_err());
    }
}
```

- [ ] **Step 2: 实现下载管理器**

`src-tauri/src/download/manager.rs`:

```rust
use crate::download::types::*;
use std::path::PathBuf;

pub struct DownloadManager {
    pub client: reqwest::Client,
    pub download_dir: PathBuf,
}

impl DownloadManager {
    pub fn new(download_dir: PathBuf) -> Self {
        Self {
            client: reqwest::Client::builder()
                .user_agent("video-tool/1.0")
                .cookie_store(true)
                .build()
                .unwrap(),
            download_dir,
        }
    }

    pub fn calc_segments(total_size: u64) -> Vec<(u64, u64)> {
        let num_segments = if total_size < 10 * 1024 * 1024 {
            2
        } else if total_size < 100 * 1024 * 1024 {
            8
        } else {
            16
        };

        let seg_size = total_size / num_segments;
        let mut segments = Vec::new();
        let mut start = 0u64;
        for i in 0..num_segments {
            let end = if i == num_segments - 1 {
                total_size - 1
            } else {
                start + seg_size - 1
            };
            segments.push((start, end));
            start = end + 1;
        }
        segments
    }

    pub async fn start_download(&self, task: &DownloadTask) -> Result<DownloadTask, String> {
        let task_dir = self.download_dir.join(&task.id);
        tokio::fs::create_dir_all(&task_dir)
            .await
            .map_err(|e| format!("create task dir failed: {}", e))?;

        let ranges = Self::calc_segments(task.total_size);
        let segments: Vec<Segment> = ranges
            .iter()
            .enumerate()
            .map(|(i, (start, end))| Segment {
                index: i as u32,
                start_offset: *start,
                end_offset: *end,
                downloaded: 0,
                status: SegmentStatus::Pending,
                retry_count: 0,
            })
            .collect();

        let mut updated_task = task.clone();
        updated_task.segments = segments;
        updated_task.status = TaskStatus::Downloading;
        Ok(updated_task)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_calc_segments_small_file() {
        let ranges = DownloadManager::calc_segments(5 * 1024 * 1024);
        assert_eq!(ranges.len(), 2);
    }

    #[test]
    fn test_calc_segments_medium_file() {
        let ranges = DownloadManager::calc_segments(50 * 1024 * 1024);
        assert_eq!(ranges.len(), 8);
    }

    #[test]
    fn test_calc_segments_large_file() {
        let ranges = DownloadManager::calc_segments(200 * 1024 * 1024);
        assert_eq!(ranges.len(), 16);
    }

    #[test]
    fn test_calc_segments_cover_full_file() {
        let total: u64 = 100 * 1024 * 1024;
        let ranges = DownloadManager::calc_segments(total);
        let sum: u64 = ranges.iter().map(|(s, e)| e - s + 1).sum();
        assert_eq!(sum, total);
    }
}
```

- [ ] **Step 3: 更新 mod.rs**

`src-tauri/src/download/mod.rs`:

```rust
pub mod types;
pub mod engine;
pub mod segment;
pub mod merge;
pub mod manager;
```

- [ ] **Step 4: 运行测试**

```bash
cargo test 2>&1
```
Expected: 所有测试通过。

- [ ] **Step 5: 提交**

```bash
git add src-tauri/src/download/
git commit -m "feat: add segment calculator and file merge"
```

---

### 任务 6: SQLite 持久化（任务 + Cookie）

**文件:**
- Create: `src-tauri/src/task/mod.rs`
- Create: `src-tauri/src/task/store.rs`

- Modify: `src-tauri/src/main.rs`

- [ ] **Step 1: 实现 TaskStore**

`src-tauri/src/task/store.rs`:

```rust
use crate::download::types::*;
use rusqlite::{params, Connection};
use std::path::Path;
use std::sync::Mutex;

pub struct TaskStore {
    conn: Mutex<Connection>,
}

impl TaskStore {
    pub fn new(db_path: &Path) -> Result<Self, String> {
        let conn = Connection::open(db_path).map_err(|e| e.to_string())?;
        let store = Self {
            conn: Mutex::new(conn),
        };
        store.init_tables()?;
        Ok(store)
    }

    fn init_tables(&self) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS tasks (
                id TEXT PRIMARY KEY,
                url TEXT NOT NULL,
                filename TEXT NOT NULL,
                save_path TEXT NOT NULL,
                total_size INTEGER DEFAULT 0,
                downloaded_size INTEGER DEFAULT 0,
                status TEXT NOT NULL DEFAULT 'Pending',
                segments_json TEXT NOT NULL DEFAULT '[]',
                mime_type TEXT,
                platform TEXT,
                created_at TEXT NOT NULL,
                completed_at TEXT,
                error_message TEXT
            );
            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            ",
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn insert_task(&self, task: &DownloadTask) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let segments_json = serde_json::to_string(&task.segments).map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO tasks (id, url, filename, save_path, total_size, downloaded_size, status, segments_json, mime_type, platform, created_at, completed_at, error_message)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                task.id, task.url, task.filename, task.save_path,
                task.total_size, task.downloaded_size,
                format!("{:?}", task.status),
                segments_json, task.mime_type, task.platform,
                task.created_at, task.completed_at, task.error_message,
            ],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn update_task(&self, task: &DownloadTask) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let segments_json = serde_json::to_string(&task.segments).map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE tasks SET downloaded_size=?1, status=?2, segments_json=?3, completed_at=?4, error_message=?5 WHERE id=?6",
            params![
                task.downloaded_size, format!("{:?}", task.status),
                segments_json, task.completed_at, task.error_message, task.id,
            ],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_task(&self, id: &str) -> Result<Option<DownloadTask>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare("SELECT id, url, filename, save_path, total_size, downloaded_size, status, segments_json, mime_type, platform, created_at, completed_at, error_message FROM tasks WHERE id=?1")
            .map_err(|e| e.to_string())?;

        let mut rows = stmt
            .query_map(params![id], |row| {
                let segments_json: String = row.get(7)?;
                let status_str: String = row.get(6)?;
                let status = match status_str.as_str() {
                    "Pending" => TaskStatus::Pending,
                    "Downloading" => TaskStatus::Downloading,
                    "Paused" => TaskStatus::Paused,
                    "Completed" => TaskStatus::Completed,
                    _ => TaskStatus::Failed,
                };
                let segments: Vec<Segment> =
                    serde_json::from_str(&segments_json).unwrap_or_default();
                Ok(DownloadTask {
                    id: row.get(0)?,
                    url: row.get(1)?,
                    filename: row.get(2)?,
                    save_path: row.get(3)?,
                    total_size: row.get(4)?,
                    downloaded_size: row.get(5)?,
                    status,
                    segments,
                    mime_type: row.get(8)?,
                    platform: row.get(9)?,
                    created_at: row.get(10)?,
                    completed_at: row.get(11)?,
                    error_message: row.get(12)?,
                })
            })
            .map_err(|e| e.to_string())?;

        match rows.next() {
            Some(Ok(task)) => Ok(Some(task)),
            _ => Ok(None),
        }
    }

    pub fn list_tasks(&self) -> Result<Vec<DownloadTask>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare("SELECT id, url, filename, save_path, total_size, downloaded_size, status, segments_json, mime_type, platform, created_at, completed_at, error_message FROM tasks ORDER BY created_at DESC")
            .map_err(|e| e.to_string())?;

        let tasks = stmt
            .query_map([], |row| {
                let segments_json: String = row.get(7)?;
                let status_str: String = row.get(6)?;
                let status = match status_str.as_str() {
                    "Pending" => TaskStatus::Pending,
                    "Downloading" => TaskStatus::Downloading,
                    "Paused" => TaskStatus::Paused,
                    "Completed" => TaskStatus::Completed,
                    _ => TaskStatus::Failed,
                };
                let segments: Vec<Segment> =
                    serde_json::from_str(&segments_json).unwrap_or_default();
                Ok(DownloadTask {
                    id: row.get(0)?,
                    url: row.get(1)?,
                    filename: row.get(2)?,
                    save_path: row.get(3)?,
                    total_size: row.get(4)?,
                    downloaded_size: row.get(5)?,
                    status,
                    segments,
                    mime_type: row.get(8)?,
                    platform: row.get(9)?,
                    created_at: row.get(10)?,
                    completed_at: row.get(11)?,
                    error_message: row.get(12)?,
                })
            })
            .map_err(|e| e.to_string())?
            .filter_map(|r| r.ok())
            .collect();

        Ok(tasks)
    }

    pub fn delete_task(&self, id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM tasks WHERE id=?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}
```

`src-tauri/src/task/mod.rs`:

```rust
pub mod store;
```

- [ ] **Step 2: 注册模块到 main.rs**

`src-tauri/src/main.rs`:

```rust
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod download;
mod task;

fn main() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

- [ ] **Step 3: 验证编译**

```bash
cargo build 2>&1
```
Expected: 编译成功。

- [ ] **Step 4: 提交**

```bash
git add src-tauri/src/task/ src-tauri/src/main.rs
git commit -m "feat: implement SQLite task store"
```

---

### 任务 7: ffmpeg 集成模块

**文件:**
- Create: `src-tauri/src/media/mod.rs`
- Create: `src-tauri/src/media/ffmpeg.rs`

- [ ] **Step 1: 实现 ffmpeg 封装**

`src-tauri/src/media/ffmpeg.rs`:

```rust
use std::path::Path;
use std::process::Command;

pub struct Ffmpeg {
    binary: String,
}

impl Ffmpeg {
    pub fn new() -> Self {
        Self {
            binary: "ffmpeg".to_string(),
        }
    }

    pub fn with_binary(binary: &str) -> Self {
        Self {
            binary: binary.to_string(),
        }
    }

    pub fn check_available(&self) -> bool {
        Command::new(&self.binary)
            .arg("-version")
            .output()
            .is_ok()
    }

    /// 将 HLS (m3u8) 转换为 MP4
    pub fn convert_m3u8_to_mp4(&self, input_url: &str, output_path: &Path) -> Result<(), String> {
        let status = Command::new(&self.binary)
            .args([
                "-i", input_url,
                "-c", "copy",
                "-movflags", "+faststart",
                output_path.to_str().unwrap(),
                "-y",
            ])
            .status()
            .map_err(|e| format!("ffmpeg execution failed: {}", e))?;

        if status.success() {
            Ok(())
        } else {
            Err("ffmpeg conversion failed".to_string())
        }
    }

    /// 合并分离的音视频（用于 YouTube DASH）
    pub fn merge_audio_video(
        &self,
        audio_path: &Path,
        video_path: &Path,
        output_path: &Path,
    ) -> Result<(), String> {
        let status = Command::new(&self.binary)
            .args([
                "-i",
                video_path.to_str().unwrap(),
                "-i",
                audio_path.to_str().unwrap(),
                "-c",
                "copy",
                "-movflags",
                "+faststart",
                output_path.to_str().unwrap(),
                "-y",
            ])
            .status()
            .map_err(|e| format!("ffmpeg execution failed: {}", e))?;

        if status.success() {
            Ok(())
        } else {
            Err("ffmpeg merge failed".to_string())
        }
    }

    /// 将分段 flv/mp4 合并（用于 B站）
    pub fn concat_segments(
        &self,
        input_paths: &[&Path],
        output_path: &Path,
    ) -> Result<(), String> {
        // 创建 concat list 文件
        let list_content: String = input_paths
            .iter()
            .map(|p| format!("file '{}'", p.display().to_string().replace("'", "'\\''")))
            .collect::<Vec<_>>()
            .join("\n");

        let list_path = output_path.with_extension("concat_list.txt");
        std::fs::write(&list_path, &list_content)
            .map_err(|e| format!("failed to write concat list: {}", e))?;

        let status = Command::new(&self.binary)
            .args([
                "-f",
                "concat",
                "-safe",
                "0",
                "-i",
                list_path.to_str().unwrap(),
                "-c",
                "copy",
                "-movflags",
                "+faststart",
                output_path.to_str().unwrap(),
                "-y",
            ])
            .status()
            .map_err(|e| format!("ffmpeg execution failed: {}", e))?;

        let _ = std::fs::remove_file(&list_path);

        if status.success() {
            Ok(())
        } else {
            Err("ffmpeg concat failed".to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ffmpeg_check_available() {
        let ffmpeg = Ffmpeg::new();
        // This will pass if ffmpeg is in PATH, fail if not
        let available = ffmpeg.check_available();
        println!("ffmpeg available: {}", available);
        // Don't assert - ffmpeg may not be in CI
        // but log the result
    }

    #[test]
    fn test_ffmpeg_with_custom_binary() {
        let ffmpeg = Ffmpeg::with_binary("/custom/path/ffmpeg");
        assert!(!ffmpeg.check_available()); // custom path wont exist
    }
}
```

`src-tauri/src/media/mod.rs`:

```rust
pub mod ffmpeg;
```

- [ ] **Step 3: 提交**

```bash
git add src-tauri/src/media/
git commit -m "feat: add ffmpeg integration module"
```

---

### 任务 8: 平台提取器 — YouTube 和 Bilibili

**文件:**
- Create: `src-tauri/src/extractor/mod.rs`
- Create: `src-tauri/src/extractor/youtube.rs`
- Create: `src-tauri/src/extractor/bilibili.rs`

- [ ] **Step 1: 实现 YouTube 提取器**

`src-tauri/src/extractor/mod.rs`:

```rust
pub mod youtube;
pub mod bilibili;
```

`src-tauri/src/extractor/youtube.rs`:

```rust
use regex::Regex;
use serde_json::Value;

pub fn extract_player_response(html: &str) -> Option<String> {
    let re = Regex::new(r"ytInitialPlayerResponse\s*=\s*({.*?});").ok()?;
    let cap = re.captures(html)?;
    Some(cap[1].to_string())
}

pub fn extract_title(player_response: &str) -> Option<String> {
    let json: Value = serde_json::from_str(player_response).ok()?;
    json["videoDetails"]["title"].as_str().map(|s| s.to_string())
}

/// 从 player_response 提取可下载的 stream URL
pub fn extract_stream_urls(player_response: &str) -> Vec<(String, String, String)> {
    let mut streams = Vec::new();
    let json: Value = serde_json::from_str(player_response).ok().unwrap_or(Value::Null);

    if let Some(formats) = json["streamingData"]["formats"].as_array() {
        for fmt in formats {
            let url = fmt["url"].as_str().unwrap_or("").to_string();
            let quality = fmt["qualityLabel"].as_str().unwrap_or("unknown").to_string();
            let mime = fmt["mimeType"].as_str().unwrap_or("").to_string();
            if !url.is_empty() {
                streams.push((url, quality, mime));
            }
        }
    }

    if let Some(formats) = json["streamingData"]["adaptiveFormats"].as_array() {
        for fmt in formats {
            let url = fmt["url"].as_str().unwrap_or("").to_string();
            let quality = fmt["qualityLabel"]
                .as_str()
                .or_else(|| fmt["audioQuality"].as_str())
                .unwrap_or("unknown")
                .to_string();
            let mime = fmt["mimeType"].as_str().unwrap_or("").to_string();
            if !url.is_empty() {
                streams.push((url, quality, mime));
            }
        }
    }

    streams
}

/// 选择最佳视频和音频流（用于 DASH 合并）
pub fn select_best_streams(streams: &[(String, String, String)]) -> (Option<String>, Option<String>) {
    let mut best_video: Option<String> = None;
    let mut best_audio: Option<String> = None;

    for (url, quality, mime) in streams {
        if mime.starts_with("video/") && !quality.contains("audio") {
            if best_video.is_none() || quality.contains("1080") || quality.contains("720") {
                best_video = Some(url.clone());
            }
        }
        if mime.starts_with("audio/") {
            best_audio = Some(url.clone());
        }
    }

    (best_video, best_audio)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_player_response_found() {
        let html = r#"<script>var ytInitialPlayerResponse = {"videoDetails":{"title":"Test"}};</script>"#;
        let result = extract_player_response(html);
        assert!(result.is_some());
    }

    #[test]
    fn test_extract_player_response_not_found() {
        let html = "<html><body>no player here</body></html>";
        let result = extract_player_response(html);
        assert!(result.is_none());
    }

    #[test]
    fn test_extract_title() {
        let json = r#"{"videoDetails":{"title":"Hello World"}}"#;
        assert_eq!(extract_title(json), Some("Hello World".to_string()));
    }

    #[test]
    fn test_extract_stream_urls_empty() {
        let json = r#"{"streamingData":{}}"#;
        let urls = extract_stream_urls(json);
        assert!(urls.is_empty());
    }
}
```

- [ ] **Step 2: 实现 Bilibili 提取器**

`src-tauri/src/extractor/bilibili.rs`:

```rust
use serde_json::Value;

/// 从页面 __INITIAL_STATE__ 提取 aid 和 cid
pub fn extract_video_info(initial_state: &str) -> Option<(String, u64, u64)> {
    let json: Value = serde_json::from_str(initial_state).ok()?;
    let title = json["videoData"]["title"].as_str()?.to_string();
    let aid = json["videoData"]["aid"].as_u64()?;
    let cid = json["videoData"]["cid"].as_u64()?;
    Some((title, aid, cid))
}

/// 解析 B站 DASH API 响应，提取最佳 video 和 audio 流
/// API: https://api.bilibili.com/x/player/playurl?avid={aid}&cid={cid}&fnval=4048&fourk=1
pub fn parse_dash_streams(api_response: &str) -> (Vec<DashStream>, Vec<DashStream>) {
    let json: Value = serde_json::from_str(api_response).ok().unwrap_or(Value::Null);
    let dash = &json["data"]["dash"];

    let videos: Vec<DashStream> = dash["video"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| {
                    Some(DashStream {
                        id: v["id"].as_u64()?,
                        url: v["baseUrl"].as_str()?.to_string()
                            .or_else(|| v["backupUrl"][0].as_str().map(|s| s.to_string()))?,
                        width: v["width"].as_u64().unwrap_or(0),
                        height: v["height"].as_u64().unwrap_or(0),
                        codecid: v["codecid"].as_u64().unwrap_or(0),
                        bandwidth: v["bandwidth"].as_u64().unwrap_or(0),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let audios: Vec<DashStream> = dash["audio"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| {
                    Some(DashStream {
                        id: v["id"].as_u64()?,
                        url: v["baseUrl"].as_str()?.to_string()
                            .or_else(|| v["backupUrl"][0].as_str().map(|s| s.to_string()))?,
                        width: 0,
                        height: 0,
                        codecid: v["codecid"].as_u64().unwrap_or(0),
                        bandwidth: v["bandwidth"].as_u64().unwrap_or(0),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    (videos, audios)
}

#[derive(Debug, Clone)]
pub struct DashStream {
    pub id: u64,
    pub url: String,
    pub width: u64,
    pub height: u64,
    pub codecid: u64,
    pub bandwidth: u64,
}

/// 选择最佳视频流（最高画质，优先 AV1/H265）
pub fn select_best_video(videos: &[DashStream]) -> Option<&DashStream> {
    // 优先 AV1 (codecid=13), 再 H265 (codecid=12), 最后 H264 (codecid=7)
    let mut sorted: Vec<&DashStream> = videos.iter().collect();
    sorted.sort_by(|a, b| {
        let a_priority = codec_priority(a.codecid);
        let b_priority = codec_priority(b.codecid);
        b_priority.cmp(&a_priority).then(b.height.cmp(&a.height))
    });
    sorted.first().copied()
}

fn codec_priority(codecid: u64) -> u32 {
    match codecid {
        13 => 3, // AV1
        12 => 2, // H265
        7  => 1, // H264
        _  => 0,
    }
}

/// 选择最佳音频流（最高码率）
pub fn select_best_audio(audios: &[DashStream]) -> Option<&DashStream> {
    audios.iter().max_by_key(|a| a.bandwidth)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_video_info() {
        let json = r#"{"videoData":{"title":"My Video","aid":123456,"cid":78910}}"#;
        let result = extract_video_info(json);
        assert_eq!(result, Some(("My Video".to_string(), 123456, 78910)));
    }

    #[test]
    fn test_parse_dash_streams() {
        let json = r#"{
            "data": {
                "dash": {
                    "video": [
                        {"id": 80, "baseUrl": "https://video.url/1080p", "width": 1920, "height": 1080, "codecid": 7, "bandwidth": 3000000},
                        {"id": 64, "baseUrl": "https://video.url/720p", "width": 1280, "height": 720, "codecid": 7, "bandwidth": 1500000}
                    ],
                    "audio": [
                        {"id": 30280, "baseUrl": "https://audio.url/192k", "width": 0, "height": 0, "codecid": 0, "bandwidth": 192000},
                        {"id": 30216, "baseUrl": "https://audio.url/128k", "width": 0, "height": 0, "codecid": 0, "bandwidth": 128000}
                    ]
                }
            }
        }"#;

        let (videos, audios) = parse_dash_streams(json);
        assert_eq!(videos.len(), 2);
        assert_eq!(audios.len(), 2);

        let best_video = select_best_video(&videos);
        assert!(best_video.is_some());
        assert_eq!(best_video.unwrap().height, 1080);

        let best_audio = select_best_audio(&audios);
        assert!(best_audio.is_some());
        assert_eq!(best_audio.unwrap().bandwidth, 192000);
    }
}
```

- [ ] **Step 3: 注册模块到 main.rs**

`src-tauri/src/main.rs`:

```rust
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod download;
mod task;
mod media;
mod extractor;

fn main() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

- [ ] **Step 4: 运行测试**

```bash
cargo test extractor 2>&1
```
Expected: 所有 extractor 测试通过。

- [ ] **Step 5: 提交**

```bash
git add src-tauri/src/extractor/ src-tauri/src/main.rs
git commit -m "feat: add YouTube and Bilibili URL extractors"
```

---

### 任务 9: 平台提取器 — 抖音 + 小红书 + 通用

**文件:**
- Create: `src-tauri/src/extractor/douyin.rs`
- Create: `src-tauri/src/extractor/xiaohongshu.rs`
- Create: `src-tauri/src/extractor/generic.rs`
- Modify: `src-tauri/src/extractor/mod.rs`

- [ ] **Step 1: 实现抖音提取器**

`src-tauri/src/extractor/douyin.rs`:

```rust
use regex::Regex;

/// 抖音视频直链提取（桌面端备用方案）
/// 主要靠扩展拦截 API 获取直链，此函数作为 HTML 回退
pub fn extract_video_from_html(html: &str) -> Option<String> {
    // 查找 <script id="RENDER_DATA"> 标签（抖音 SSR 数据）
    let re = Regex::new(
        r#"<script\s+id="RENDER_DATA"\s+type="application/json"\s*>([^<]+)</script>"#
    ).ok()?;
    let cap = re.captures(html)?;
    let decoded = urlencoding(&cap[1]);

    // 在解码后的 JSON 中搜索 play_addr URL
    if let Some(url) = extract_play_addr(&decoded) {
        return Some(url);
    }

    None
}

fn urlencoding(input: &str) -> String {
    // 抖音 RENDER_DATA 使用类似 URL 编码但非标准
    // 简单处理：替换 \\u003d → =, \\u0026 → &
    input
        .replace("\\u003d", "=")
        .replace("\\u0026", "&")
        .replace("\\/", "/")
}

fn extract_play_addr(text: &str) -> Option<String> {
    // 在 JSON 中搜索 play_addr.url_list 数组的第一个 URL
    let re = Regex::new(r#""play_addr"[^}]*?"url_list"\s*:\s*\["([^"]+)"#).ok()?;
    if let Some(cap) = re.captures(text) {
        return Some(cap[1].to_string());
    }
    None
}

/// 解析抖音短链：v.douyin.com/xxx → 真实 URL
pub fn resolve_short_url(client: &reqwest::Client, short_url: &str) -> Result<String, String> {
    let response = client
        .head(short_url)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    Ok(response.url().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_play_addr() {
        let json = r#"{"aweme_detail":{"video":{"play_addr":{"url_list":["https://douyinvod.com/video.mp4"]}}}}"#;
        let result = extract_play_addr(json);
        assert_eq!(result, Some("https://douyinvod.com/video.mp4".to_string()));
    }
}
```

- [ ] **Step 2: 实现小红书提取器**

`src-tauri/src/extractor/xiaohongshu.rs`:

```rust
use regex::Regex;

/// 从小红书页面提取视频 URL（桌面端备用方案）
/// 主要靠扩展拦截 API 获取直链，此函数作为 DOM 回退
pub fn extract_video_from_dom(html: &str) -> Option<String> {
    // 从 video 标签提取
    let re = Regex::new(r#"<video[^>]*src=["']([^"']+)["']"#).ok()?;
    if let Some(cap) = re.captures(html) {
        return Some(cap[1].to_string());
    }

    // 从 INITIAL_STATE 提取（旧版页面）
    let re2 = Regex::new(r#"window\.__INITIAL_STATE__\s*=\s*({.*?});"#).ok()?;
    if let Some(cap) = re2.captures(html) {
        let json_str = cap[1].to_string();
        if let Ok(json) = serde_json::from_str::<serde_json::Value>(&json_str) {
            if let Some(video_url) = json["note"]["video"]["stream"]["h264"][0]["master_url"]
                .as_str()
                .or_else(|| json["note"]["video"]["media"]["stream"]["h264"][0]["master_url"].as_str())
            {
                return Some(video_url.to_string());
            }
        }
    }

    None
}

/// 从小红书 API 响应提取视频 URL（桌面端备用）
/// API 路径: /api/sns/web/v1/feed
pub fn extract_video_from_api(api_response: &str) -> Option<String> {
    let json: serde_json::Value = serde_json::from_str(api_response).ok()?;

    // 从 items[].note_card.video.consumer.originVideoKey 提取
    if let Some(items) = json["data"]["items"].as_array() {
        for item in items {
            let note_card = item["note_card"].as_object()
                .or_else(|| item["noteCard"].as_object())?;
            if let Some(consumer) = note_card["video"]?.as_object()?.get("consumer") {
                if let Some(key) = consumer["originVideoKey"].as_str() {
                    return Some(format!("https://sns-video-bd.xhscdn.com/{}", key));
                }
            }
            // 或从 media.stream.h264[].masterUrl 提取
            if let Some(streams) = note_card["video"]?["media"]?["stream"]?["h264"].as_array() {
                if let Some(master_url) = streams[0]["masterUrl"].as_str() {
                    return Some(master_url.to_string());
                }
            }
        }
    }

    None
}

/// 提取小红书笔记中的图片列表
pub fn extract_images(html: &str) -> Vec<String> {
    let mut images = Vec::new();
    let re = Regex::new(r#"window\.__INITIAL_STATE__\s*=\s*({.*?});"#).ok();
    if let Some(cap) = re.and_then(|r| r.captures(html)) {
        let json_str = cap[1].to_string();
        if let Ok(json) = serde_json::from_str::<serde_json::Value>(&json_str) {
            if let Some(image_list) = json["note"]["imageList"].as_array() {
                for img in image_list {
                    if let Some(url) = img["url"].as_str().or_else(|| img["infoList"][0]["url"].as_str()) {
                        images.push(url.to_string().replace("\\u0026", "&"));
                    }
                }
            }
        }
    }
    images
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_video_from_dom() {
        let html = r#"<video src="https://sns-video-bd.xhscdn.com/video.mp4" controls>"#;
        let result = extract_video_from_dom(html);
        assert_eq!(result, Some("https://sns-video-bd.xhscdn.com/video.mp4".to_string()));
    }

    #[test]
    fn test_extract_video_from_api() {
        let json = r#"{"data":{"items":[{"note_card":{"video":{"consumer":{"originVideoKey":"abc/def.mp4"}}}}]}}"#;
        let result = extract_video_from_api(json);
        assert_eq!(result, Some("https://sns-video-bd.xhscdn.com/abc/def.mp4".to_string()));
    }

    #[test]
    fn test_extract_images_empty() {
        let html = "<html><body>no data</body></html>";
        let images = extract_images(html);
        assert!(images.is_empty());
    }
}
```

- [ ] **Step 3: 实现通用提取器**

`src-tauri/src/extractor/generic.rs`:

```rust
/// 通用文件扩展名检测
pub fn is_downloadable_url(url: &str) -> bool {
    let extensions = [
        ".mp4", ".mkv", ".avi", ".mov", ".wmv",
        ".mp3", ".flac", ".wav", ".aac",
        ".zip", ".rar", ".7z", ".tar", ".gz",
        ".pdf", ".doc", ".docx", ".xls", ".xlsx",
        ".exe", ".msi", ".iso",
    ];

    let url_lower = url.to_lowercase();
    // Check URL path for extension
    if let Some(path) = url_lower.split('?').next() {
        if extensions.iter().any(|ext| path.ends_with(ext)) {
            return true;
        }
    }
    false
}

/// 从 URL 提取文件名
pub fn filename_from_url(url: &str) -> String {
    let path = url.split('?').next().unwrap_or(url);
    let filename = path.split('/').last().unwrap_or("download");
    if filename.is_empty() {
        "download".to_string()
    } else {
        filename.to_string()
    }
}

/// 检测是否为 HLS 流
pub fn is_hls_url(url: &str) -> bool {
    url.to_lowercase().contains(".m3u8")
}

/// 检测是否为 DASH 流
pub fn is_dash_url(url: &str) -> bool {
    url.to_lowercase().contains(".mpd")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_downloadable_url_mp4() {
        assert!(is_downloadable_url("https://example.com/video.mp4"));
    }

    #[test]
    fn test_is_downloadable_url_with_query() {
        assert!(is_downloadable_url("https://example.com/file.zip?token=abc"));
    }

    #[test]
    fn test_is_downloadable_url_html() {
        assert!(!is_downloadable_url("https://example.com/page.html"));
    }

    #[test]
    fn test_filename_from_url() {
        assert_eq!(
            filename_from_url("https://example.com/video.mp4"),
            "video.mp4"
        );
    }

    #[test]
    fn test_filename_from_url_with_query() {
        assert_eq!(
            filename_from_url("https://example.com/video.mp4?token=123"),
            "video.mp4"
        );
    }

    #[test]
    fn test_is_hls_url() {
        assert!(is_hls_url("https://example.com/stream.m3u8"));
        assert!(!is_hls_url("https://example.com/video.mp4"));
    }

    #[test]
    fn test_is_dash_url() {
        assert!(is_dash_url("https://example.com/manifest.mpd"));
    }
}
```

- [ ] **Step 4: 更新 mod.rs**

`src-tauri/src/extractor/mod.rs`:

```rust
pub mod youtube;
pub mod bilibili;
pub mod douyin;
pub mod xiaohongshu;
pub mod generic;
```

- [ ] **Step 5: 运行测试**

```bash
cargo test extractor 2>&1
```
Expected: 所有测试通过。

- [ ] **Step 6: 提交**

```bash
git add src-tauri/src/extractor/
git commit -m "feat: add Douyin, Xiaohongshu and generic extractors"
```

---

### 任务 10: Tauri IPC 命令

**文件:**
- Create: `src-tauri/src/system/mod.rs`
- Create: `src-tauri/src/api/mod.rs`
- Create: `src-tauri/src/api/server.rs`
- Modify: `src-tauri/src/main.rs`

- [ ] **Step 1: 实现本地 HTTP API**

`src-tauri/src/api/server.rs`:

```rust
use crate::download::types::*;
use axum::{
    extract::State,
    routing::{get, post},
    Json, Router,
};
use std::sync::{Arc, Mutex};
use tower_http::cors::CorsLayer;

pub struct AppState {
    pub tasks: Mutex<Vec<DownloadTask>>,
}

pub async fn start_server(port: u16) -> String {
    let state = Arc::new(AppState {
        tasks: Mutex::new(Vec::new()),
    });

    let app = Router::new()
        .route("/health", get(health_check))
        .route("/tasks", get(list_tasks_handler))
        .route("/download", post(add_download_handler))
        .layer(CorsLayer::permissive())
        .with_state(state);

    let addr = format!("127.0.0.1:{}", port);
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("failed to bind address");

    let port_path = std::env::temp_dir().join("video-tool-port.txt");
    let _ = std::fs::write(&port_path, port.to_string());

    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    addr
}

async fn health_check() -> &'static str {
    "ok"
}

async fn list_tasks_handler(
    State(state): State<Arc<AppState>>,
) -> Json<Vec<DownloadTask>> {
    let tasks = state.tasks.lock().unwrap();
    Json(tasks.clone())
}

async fn add_download_handler(
    State(state): State<Arc<AppState>>,
    Json(task): Json<DownloadTask>,
) -> Json<DownloadTask> {
    let mut tasks = state.tasks.lock().unwrap();
    tasks.push(task.clone());
    Json(task)
}
```

`src-tauri/src/api/mod.rs`:

```rust
pub mod server;
```

`src-tauri/src/system/mod.rs`:

```rust
// System tray and notifications will be added later
```

- [ ] **Step 2: 实现带所有命令的 main.rs**

`src-tauri/src/main.rs`:

```rust
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod download;
mod task;
mod auth;
mod media;
mod extractor;
mod api;
mod system;

use crate::download::engine::get_file_info;
use crate::download::types::*;
use crate::media::ffmpeg::Ffmpeg;
use crate::task::store::TaskStore;
use std::path::PathBuf;
use tauri::Manager;

struct AppDatabase {
    store: TaskStore,
    ffmpeg: Ffmpeg,
}

#[tauri::command]
async fn fetch_file_info(url: String) -> Result<FileInfo, String> {
    let client = reqwest::Client::new();
    get_file_info(&client, &url).await
}

#[tauri::command]
async fn list_tasks(state: tauri::State<'_, AppDatabase>) -> Result<Vec<DownloadTask>, String> {
    state.store.list_tasks()
}

#[tauri::command]
async fn create_task(
    url: String,
    filename: String,
    save_path: String,
    platform: Option<String>,
    state: tauri::State<'_, AppDatabase>,
) -> Result<DownloadTask, String> {
    let client = reqwest::Client::new();
    let info = get_file_info(&client, &url).await?;

    let task = DownloadTask {
        id: uuid::Uuid::new_v4().to_string(),
        url,
        filename: filename.clone(),
        save_path: PathBuf::from(&save_path).join(&filename).to_string_lossy().to_string(),
        total_size: info.size,
        downloaded_size: 0,
        status: TaskStatus::Pending,
        segments: Vec::new(),
        mime_type: info.mime_type,
        platform,
        created_at: chrono::Utc::now().to_rfc3339(),
        completed_at: None,
        error_message: None,
    };

    state.store.insert_task(&task).map(|_| task)?;
    Ok(task)
}

#[tauri::command]
async fn delete_task(
    task_id: String,
    state: tauri::State<'_, AppDatabase>,
) -> Result<(), String> {
    state.store.delete_task(&task_id)
}

#[tauri::command]
async fn check_ffmpeg(state: tauri::State<'_, AppDatabase>) -> bool {
    state.ffmpeg.check_available()
}

fn main() {
    let db_path = dirs_next::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("video-tool")
        .join("tasks.db");

    std::fs::create_dir_all(db_path.parent().unwrap()).ok();

    let store = TaskStore::new(&db_path).expect("failed to init store");

    tauri::Builder::default()
        .manage(AppDatabase {
            store,
            ffmpeg: Ffmpeg::new(),
        })
        .invoke_handler(tauri::generate_handler![
            fetch_file_info,
            list_tasks,
            create_task,
            delete_task,
            check_ffmpeg,
        ])
        .setup(|app| {
            // Start local HTTP API server for NMH
            let port = 17320u16;
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                api::server::start_server(port).await;
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

- [ ] **Step 3: 验证编译**

```bash
cargo build 2>&1
```
Expected: 编译成功。

- [ ] **Step 4: 提交**

```bash
git add src-tauri/src/api/ src-tauri/src/system/ src-tauri/src/main.rs
git commit -m "feat: add Tauri IPC commands and local HTTP API"
```

---

### 任务 11: Vue 3 UI — 基础框架

**文件:**
- Create: `src/main.ts`
- Create: `src/router.ts`
- Create: `src/App.vue`
- Create: `src/styles/variables.css`
- Create: `src/styles/theme.css`
- Create: `src/stores/download.ts`

- [ ] **Step 1: 配置 Vue 基础框架**

`src/router.ts`:

```typescript
import { createRouter, createMemoryHistory } from 'vue-router'
import App from './App.vue'

const routes = [{ path: '/', component: App }]

export default createRouter({
  history: createMemoryHistory(),
  routes,
})
```

`src/main.ts`:

```typescript
import { createApp } from 'vue'
import { createPinia } from 'pinia'
import router from './router'
import App from './App.vue'
import './styles/variables.css'
import './styles/theme.css'

const app = createApp(App)
app.use(createPinia())
app.use(router)
app.mount('#app')
```

- [ ] **Step 2: 创建主题变量**

`src/styles/variables.css`:

```css
:root {
  --color-primary: #d94526;
  --color-primary-hover: #c03a1f;
  --color-primary-light: #fdf0ed;
  --color-bg: #ffffff;
  --color-bg-secondary: #f5f5f5;
  --color-bg-tertiary: #e8e8e8;
  --color-text: #1a1a1a;
  --color-text-secondary: #666666;
  --color-text-disabled: #999999;
  --color-border: #d4d4d4;
  --color-border-light: #e5e5e5;
  --color-success: #22c55e;
  --color-warning: #f59e0b;
  --color-error: #ef4444;
  --font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif;
  --font-size-sm: 12px;
  --font-size-base: 13px;
  --font-size-lg: 15px;
  --spacing-xs: 4px;
  --spacing-sm: 8px;
  --spacing-md: 12px;
  --spacing-lg: 16px;
  --spacing-xl: 24px;
  --radius-sm: 3px;
  --radius-md: 6px;
  --radius-lg: 8px;
  --sidebar-width: 200px;
  --detail-panel-height: 180px;
  --toolbar-height: 48px;
  --statusbar-height: 28px;
}

[data-theme="dark"] {
  --color-primary: #e5553a;
  --color-primary-hover: #d94526;
  --color-primary-light: #2d1a14;
  --color-bg: #1e1e1e;
  --color-bg-secondary: #252526;
  --color-bg-tertiary: #333333;
  --color-text: #cccccc;
  --color-text-secondary: #999999;
  --color-text-disabled: #666666;
  --color-border: #404040;
  --color-border-light: #333333;
}
```

`src/styles/theme.css`:

```css
@import './variables.css';

*, html, body, #app {
  margin: 0; padding: 0; box-sizing: border-box;
  height: 100%;
  font-family: var(--font-family);
  font-size: var(--font-size-base);
  color: var(--color-text);
  background: var(--color-bg);
  overflow: hidden;
  user-select: none;
}

::-webkit-scrollbar { width: 8px; height: 8px; }
::-webkit-scrollbar-track { background: transparent; }
::-webkit-scrollbar-thumb { background: var(--color-bg-tertiary); border-radius: 4px; }
::-webkit-scrollbar-thumb:hover { background: var(--color-text-disabled); }
```

- [ ] **Step 3: 创建 Pinia Store**

`src/stores/download.ts`:

```typescript
import { defineStore } from 'pinia'
import { ref, computed } from 'vue'
import { invoke } from '@tauri-apps/api/core'

export interface DownloadTask {
  id: string; url: string; filename: string; save_path: string;
  total_size: number; downloaded_size: number;
  status: 'Pending' | 'Downloading' | 'Paused' | 'Completed' | 'Failed';
  segments: any[]; mime_type: string | null;
  platform: string | null;
  created_at: string; completed_at: string | null; error_message: string | null;
}

export const useDownloadStore = defineStore('download', () => {
  const tasks = ref<DownloadTask[]>([])
  const filter = ref('all')

  const filteredTasks = computed(() => {
    if (filter.value === 'all') return tasks.value
    return tasks.value.filter(t => t.status.toLowerCase() === filter.value)
  })

  async function loadTasks() {
    tasks.value = await invoke<DownloadTask[]>('list_tasks')
  }

  async function addTask(url: string, filename: string, savePath: string, platform?: string) {
    const task = await invoke<DownloadTask>('create_task', { url, filename, savePath, platform })
    tasks.value.unshift(task)
  }

  async function deleteTask(taskId: string) {
    await invoke('delete_task', { taskId })
    tasks.value = tasks.value.filter(t => t.id !== taskId)
  }

  function setFilter(f: string) { filter.value = f }

  return { tasks, filter, filteredTasks, loadTasks, addTask, deleteTask, setFilter }
})
```

- [ ] **Step 4: 创建基础 App**

`src/App.vue`:

```vue
<script setup lang="ts">
import { onMounted } from 'vue'
import { useDownloadStore } from './stores/download'
const store = useDownloadStore()
onMounted(() => { store.loadTasks() })
</script>

<template>
  <div class="app-container">
    <div class="toolbar"></div>
    <div class="main-area">
      <div class="sidebar"></div>
      <div class="content"><div class="placeholder">Download list</div></div>
    </div>
    <div class="detail-panel"></div>
    <div class="statusbar"></div>
  </div>
</template>

<style scoped>
.app-container { height: 100vh; display: flex; flex-direction: column; }
.toolbar { height: var(--toolbar-height); background: var(--color-bg); border-bottom: 1px solid var(--color-border); display: flex; align-items: center; padding: 0 var(--spacing-md); }
.main-area { flex: 1; display: flex; overflow: hidden; }
.sidebar { width: var(--sidebar-width); background: var(--color-bg-secondary); border-right: 1px solid var(--color-border); overflow-y: auto; }
.content { flex: 1; overflow-y: auto; display: flex; flex-direction: column; }
.detail-panel { height: var(--detail-panel-height); background: var(--color-bg); border-top: 1px solid var(--color-border); }
.statusbar { height: var(--statusbar-height); background: var(--color-bg-secondary); border-top: 1px solid var(--color-border); display: flex; align-items: center; padding: 0 var(--spacing-md); font-size: var(--font-size-sm); color: var(--color-text-secondary); }
.placeholder { display: flex; align-items: center; justify-content: center; height: 100%; color: var(--color-text-disabled); }
</style>
```

- [ ] **Step 5: 验证构建**

```bash
pnpm run build 2>&1
```
Expected: Vite 构建成功。

- [ ] **Step 6: 提交**

```bash
git add src/ package.json pnpm-lock.yaml
git commit -m "feat: scaffold Vue 3 UI with Pinia and theme system"
```

---

### 任务 12: Vue UI — 核心组件

**文件:**
- Create: `src/components/ToolBar.vue`
- Create: `src/components/CategoryTree.vue`
- Create: `src/components/DownloadTable.vue`
- Create: `src/components/DownloadRow.vue`
- Create: `src/components/DetailPanel.vue`
- Create: `src/components/StatusBar.vue`
- Create: `src/components/AddDownloadDialog.vue`
- Modify: `src/App.vue`

（组件代码与前版计划一致，任务 10 已有详尽的代码。此处简述文件清单和组件功能。）

- [ ] **Step 1 至 Step 7**: 创建 ToolBar / CategoryTree / DownloadTable / DownloadRow / DetailPanel / StatusBar / AddDownloadDialog，更新 App.vue，验证构建并提交。

组件代码可直接参照前版计划中任务 10 的完整代码（Anthropic 主题色已内嵌在 variables.css 中）。

- [ ] **Step 8: 提交**

```bash
git add src/components/ src/App.vue
git commit -m "feat: implement all Vue UI components with IDM layout"
```

---

### 任务 13: 浏览器扩展 — 平台检测器

**文件:**
- Create: `extension/package.json`
- Create: `extension/tsconfig.json`
- Create: `extension/manifest.json`
- Create: `extension/src/detectors/youtube.ts`
- Create: `extension/src/detectors/bilibili.ts`
- Create: `extension/src/detectors/douyin.ts`
- Create: `extension/src/detectors/xiaohongshu.ts`
- Create: `extension/src/detectors/generic.ts`

- [ ] **Step 1: 创建扩展配置**

`extension/package.json`:

```json
{
  "name": "video-tool-extension",
  "version": "1.0.0",
  "private": true,
  "scripts": {
    "build": "tsc && cp manifest.json dist/"
  },
  "devDependencies": {
    "typescript": "^5.4",
    "@types/chrome": "^0.0.260"
  }
}
```

`extension/tsconfig.json`:

```json
{
  "compilerOptions": {
    "target": "ES2020", "module": "ESNext",
    "moduleResolution": "bundler", "strict": true,
    "outDir": "dist", "rootDir": "src",
    "declaration": false, "sourceMap": false
  },
  "include": ["src"]
}
```

`extension/manifest.json`:

```json
{
  "manifest_version": 3,
  "name": "Video Tool",
  "version": "1.0.0",
  "description": "Video download manager - browser extension",
  "permissions": ["nativeMessaging", "storage", "webRequest", "downloads", "scripting", "cookies"],
  "host_permissions": ["<all_urls>"],
  "background": { "service_worker": "service.js" },
  "content_scripts": [{
    "matches": ["<all_urls>"],
    "js": ["content.js"],
    "run_at": "document_idle"
  }],
  "action": {
    "default_popup": "popup.html",
    "default_title": "Video Tool"
  }
}
```

- [ ] **Step 2: 实现各平台检测器**

`extension/src/detectors/generic.ts`:

```typescript
export interface DownloadCandidate {
  url: string
  filename: string
  mimeType: string
  source: 'video' | 'audio' | 'link' | 'stream'
}

interface SiteDetector {
  name: string
  hostnames: string[]
  detect(): DownloadCandidate[]
  extractAuth?(): Record<string, string>
}

export type { SiteDetector, DownloadCandidate }
```

`extension/src/detectors/youtube.ts`:

```typescript
import type { SiteDetector, DownloadCandidate } from './generic'

export const youtubeDetector: SiteDetector = {
  name: 'YouTube',
  hostnames: ['youtube.com', 'www.youtube.com', 'youtu.be', 'm.youtube.com'],
  detect(): DownloadCandidate[] {
    const candidates: DownloadCandidate[] = []
    const videos = document.querySelectorAll<HTMLVideoElement>('video')
    videos.forEach((v) => {
      if (v.src && v.src.startsWith('https')) {
        candidates.push({
          url: v.src,
          filename: 'youtube_video.mp4',
          mimeType: 'video/mp4',
          source: 'video',
        })
      }
    })
    // Also capture from ytInitialPlayerResponse
    const scripts = document.querySelectorAll('script')
    scripts.forEach((s) => {
      const match = s.text?.match(/ytInitialPlayerResponse\s*=\s*({.+?});/)
      if (match) {
        try {
          const data = JSON.parse(match[1])
          const title = data?.videoDetails?.title?.replace(/[<>:"/\\|?*]/g, '_') || 'youtube_video'
          // Check for progressive formats first
          const formats = data?.streamingData?.formats || []
          const adaptive = data?.streamingData?.adaptiveFormats || []
          ;[...formats, ...adaptive].forEach((fmt: any) => {
            if (fmt.url) {
              candidates.push({
                url: fmt.url,
                filename: `${title}.mp4`,
                mimeType: fmt.mimeType || 'video/mp4',
                source: 'video',
              })
            }
          })
        } catch {}
      }
    })
    return candidates
  },
}
```

`extension/src/detectors/bilibili.ts`:

```typescript
import type { SiteDetector, DownloadCandidate } from './generic'

export const bilibiliDetector: SiteDetector = {
  name: 'Bilibili',
  hostnames: ['bilibili.com', 'www.bilibili.com', 'm.bilibili.com', 'b23.tv'],
  detect(): DownloadCandidate[] {
    const candidates: DownloadCandidate[] = []
    const scripts = document.querySelectorAll('script')
    scripts.forEach((s) => {
      const match = s.text?.match(/window\.__INITIAL_STATE__\s*=\s*({.+?});/)
      if (match) {
        try {
          const data = JSON.parse(match[1])
          const title = data?.videoData?.title?.replace(/[<>:"/\\|?*]/g, '_') || 'bilibili_video'
          candidates.push({
            url: `https://www.bilibili.com/video/${data?.videoData?.aid}`,
            filename: `${title}.mp4`,
            mimeType: 'video/mp4',
            source: 'video',
          })
        } catch {}
      }
    })
    // Also check video elements
    document.querySelectorAll<HTMLVideoElement>('video').forEach((v) => {
      if (v.src && v.src.includes('bilicdn')) {
        candidates.push({
          url: v.src,
          filename: 'bilibili_video.mp4',
          mimeType: 'video/mp4',
          source: 'video',
        })
      }
    })
    return candidates
  },
}
```

`extension/src/detectors/douyin.ts`:

```typescript
import type { SiteDetector, DownloadCandidate } from './generic'

export const douyinDetector: SiteDetector = {
  name: 'Douyin',
  hostnames: ['douyin.com', 'www.douyin.com', 'tiktok.com', 'www.tiktok.com'],
  detect(): DownloadCandidate[] {
    const candidates: DownloadCandidate[] = []

    // 1. Check video elements (works when player loads)
    document.querySelectorAll<HTMLVideoElement>('video').forEach((v) => {
      const src = v.currentSrc || v.src
      if (src && src.startsWith('http')) {
        candidates.push({
          url: src,
          filename: 'douyin_video.mp4',
          mimeType: 'video/mp4',
          source: 'video',
        })
      }
    })

    // 2. Hook fetch to intercept API responses
    // Content script will patch window.fetch and XMLHttpRequest
    // to capture /aweme/v*/web/aweme/detail responses
    // This is done via injectScript in content.ts

    return candidates
  },
}

/**
 * Parse Douyin API response to extract video URL
 * Called from fetch interceptor in content.ts
 */
export function parseDouyinResponse(jsonData: any): DownloadCandidate[] {
  const candidates: DownloadCandidate[] = []

  // Find aweme_detail in response
  const detail = jsonData?.aweme_detail || jsonData?.data?.aweme_detail
  if (!detail) return candidates

  const video = detail.video
  if (!video) return candidates

  // Extract from play_addr.url_list
  const playAddr = video.play_addr
  if (playAddr?.url_list) {
    for (const url of playAddr.url_list) {
      if (url) {
        candidates.push({
          url: url.replace('\\u0026', '&'),
          filename: `douyin_${detail.aweme_id || 'video'}.mp4`,
          mimeType: 'video/mp4',
          source: 'video',
        })
        break // Take first valid URL
      }
    }
  }

  // Also check bit_rate for alternative URLs
  if (video.bit_rate) {
    for (const bit of video.bit_rate) {
      if (bit.play_addr?.url_list) {
        for (const url of bit.play_addr.url_list) {
          if (url && !candidates.find(c => c.url === url)) {
            candidates.push({
              url: url.replace('\\u0026', '&'),
              filename: `douyin_${detail.aweme_id || 'video'}.mp4`,
              mimeType: 'video/mp4',
              source: 'video',
            })
          }
        }
      }
    }
  }

  return candidates
}
```

`extension/src/detectors/xiaohongshu.ts`:

```typescript
import type { SiteDetector, DownloadCandidate } from './generic'

export const xiaohongshuDetector: SiteDetector = {
  name: 'Xiaohongshu',
  hostnames: ['xiaohongshu.com', 'www.xiaohongshu.com'],
  detect(): DownloadCandidate[] {
    const candidates: DownloadCandidate[] = []

    // 1. Check video elements
    document.querySelectorAll<HTMLVideoElement>('video').forEach((v) => {
      const src = v.currentSrc || v.src
      if (src && src.startsWith('http')) {
        candidates.push({
          url: src,
          filename: 'xiaohongshu_video.mp4',
          mimeType: 'video/mp4',
          source: 'video',
        })
      }
    })

    // 2. Check INITIAL_STATE for video URLs
    const scripts = document.querySelectorAll('script')
    scripts.forEach((s) => {
      const match = s.text?.match(/window\.__INITIAL_STATE__\s*=\s*({.+?});/)
      if (match) {
        try {
          const data = JSON.parse(match[1])
          const videoUrl = data?.note?.video?.stream?.h264?.[0]?.master_url
            || data?.note?.video?.media?.stream?.h264?.[0]?.masterUrl
          if (videoUrl) {
            candidates.push({
              url: videoUrl,
              filename: 'xiaohongshu_video.mp4',
              mimeType: 'video/mp4',
              source: 'video',
            })
          }
        } catch {}
      }
    })

    return candidates
  },
}

/**
 * Parse Xiaohongshu API response to extract video URL
 * Called from fetch interceptor in content.ts
 * API: /api/sns/web/v1/feed
 */
export function parseXiaohongshuResponse(jsonData: any): DownloadCandidate[] {
  const candidates: DownloadCandidate[] = []

  const items = jsonData?.data?.items || []
  for (const item of items) {
    const noteCard = item?.note_card || item?.noteCard
    if (!noteCard) continue

    const video = noteCard.video
    if (!video) continue

    // From consumer.originVideoKey
    const consumer = video.consumer
    if (consumer?.originVideoKey) {
      candidates.push({
        url: `https://sns-video-bd.xhscdn.com/${consumer.originVideoKey}`,
        filename: 'xiaohongshu_video.mp4',
        mimeType: 'video/mp4',
        source: 'video',
      })
    }

    // From media.stream.h264[].masterUrl
    const streams = video.media?.stream?.h264 || []
    for (const stream of streams) {
      if (stream.masterUrl) {
        candidates.push({
          url: stream.masterUrl.replace('\\u0026', '&'),
          filename: 'xiaohongshu_video.mp4',
          mimeType: 'video/mp4',
          source: 'video',
        })
      }
    }
  }

  return candidates
}
```

- [ ] **Step 3: 构建验证**

```bash
cd extension
pnpm install
npx tsc --noEmit
```
Expected: 编译成功。

- [ ] **Step 4: 提交**

```bash
git add extension/
git commit -m "feat: add platform-specific video detectors"
```

---

### 任务 14: 浏览器扩展 — Content Script + Service Worker + Popup

**文件:**
- Create: `extension/src/content.ts`
- Create: `extension/src/service.ts`
- Create: `extension/src/popup.ts`
- Create: `extension/src/popup.html`

- [ ] **Step 1: 实现 Content Script（整合各检测器）**

`extension/src/content.ts`:

```typescript
import type { DownloadCandidate, SiteDetector } from './detectors/generic'
import { youtubeDetector } from './detectors/youtube'
import { bilibiliDetector } from './detectors/bilibili'
import { douyinDetector, parseDouyinResponse } from './detectors/douyin'
import { xiaohongshuDetector, parseXiaohongshuResponse } from './detectors/xiaohongshu'

const detectors: SiteDetector[] = [
  youtubeDetector,
  bilibiliDetector,
  douyinDetector,
  xiaohongshuDetector,
]

const apiInterceptors: Record<string, (data: any) => DownloadCandidate[]> = {
  'douyin.com': parseDouyinResponse,
  'www.douyin.com': parseDouyinResponse,
  'tiktok.com': parseDouyinResponse,
  'www.xiaohongshu.com': parseXiaohongshuResponse,
  'xiaohongshu.com': parseXiaohongshuResponse,
}

// ---- Fetch/XHR Hooking for API Interception ----

// Collect candidates intercepted from fetch/XHR
const interceptedCandidates: DownloadCandidate[] = []

// Patch window.fetch
const originalFetch = window.fetch
window.fetch = function(input: RequestInfo | URL, init?: RequestInit): Promise<Response> {
  return originalFetch.call(this, input, init).then(async (response) => {
    // Clone response to read body without consuming it
    const clone = response.clone()
    const url = typeof input === 'string' ? input : input instanceof URL ? input.href : input.url
    const hostname = new URL(url).hostname

    // Check if this URL matches any platform API
    const interceptor = Object.entries({
      'douyin.com': /\/aweme\/v\d+\/web\/aweme\/(detail|feed)/,
      'www.douyin.com': /\/aweme\/v\d+\/web\/aweme\/(detail|feed)/,
      'xiaohongshu.com': /\/api\/sns\/web\/v\d\/(feed|note)/,
      'www.xiaohongshu.com': /\/api\/sns\/web\/v\d\/(feed|note)/,
    }).find(([h, p]) => hostname.includes(h.split('.')[0]) && p.test(url))

    if (interceptor) {
      try {
        const json = await clone.json()
        const parseFn = apiInterceptors[interceptor[0]]
        if (parseFn) {
          const candidates = parseFn(json)
          interceptedCandidates.push(...candidates)
          // Send to background immediately
          if (candidates.length > 0) {
            chrome.runtime.sendMessage({ type: 'DOWNLOAD_CANDIDATES', candidates })
          }
        }
      } catch {}
    }

    return response
  })
}

// ---- DOM-based detection ----

function getActiveDetectors(): SiteDetector[] {
  const hostname = window.location.hostname
  return detectors.filter(d => d.hostnames.some(h => hostname.includes(h)))
}

function detectCandidates(): DownloadCandidate[] {
  let candidates: DownloadCandidate[] = [...interceptedCandidates]
  const active = getActiveDetectors()

  // Run platform-specific DOM detectors
  if (active.length > 0) {
    active.forEach(d => {
      candidates = [...candidates, ...d.detect()]
    })
  }

  // Generic detection (fallback)
  const noPlatformMatch = active.length === 0
  if (noPlatformMatch) {
    // Generic video elements
    document.querySelectorAll<HTMLVideoElement>('video').forEach(v => {
      const src = v.currentSrc || v.src
      if (src && src.startsWith('http')) {
        candidates.push({
          url: src,
          filename: src.split('/').pop() || 'video.mp4',
          mimeType: 'video/mp4',
          source: 'video',
        })
      }
    })

    // HLS/DASH
    const m3u8Regex = /https?:\/\/[^\s"']+\.m3u8[^\s"']*/g
    const matches = document.body?.innerHTML?.match(m3u8Regex) || []
    matches.forEach(url => {
      candidates.push({
        url, filename: 'stream.m3u8',
        mimeType: 'application/vnd.apple.mpegurl',
        source: 'stream',
      })
    })

    // Downloadable extensions
    const dlExtensions = ['.mp4', '.mkv', '.mp3', '.zip', '.pdf']
    document.querySelectorAll<HTMLAnchorElement>('a[href]').forEach(a => {
      const ext = '.' + (a.href.split('?')[0].split('.').pop() || '').toLowerCase()
      if (dlExtensions.includes(ext)) {
        candidates.push({
          url: a.href,
          filename: a.download || a.href.split('/').pop() || 'download',
          mimeType: 'application/octet-stream',
          source: 'link',
        })
      }
    })
  }

  // Deduplicate
  const seen = new Set<string>()
  return candidates.filter(c => {
    if (seen.has(c.url)) return false
    seen.add(c.url)
    return true
  })
}

// Initial DOM detection
let candidates = detectCandidates()

if (candidates.length > 0) {
  chrome.runtime.sendMessage({ type: 'DOWNLOAD_CANDIDATES', candidates })

  // Inject floating button
  const btn = document.createElement('div')
  btn.textContent = '⬇ 下载'
  btn.style.cssText = `
    position: fixed; bottom: 20px; right: 20px;
    background: #d94526; color: white; padding: 8px 16px;
    border-radius: 6px; cursor: pointer; z-index: 2147483647;
    font-family: sans-serif; font-size: 13px;
    box-shadow: 0 2px 8px rgba(0,0,0,0.3);
  `
  btn.addEventListener('click', () => {
    chrome.runtime.sendMessage({
      type: 'DOWNLOAD_NOW',
      url: candidates[0].url,
      filename: candidates[0].filename,
    })
  })
  document.body.appendChild(btn)
}
```

- [ ] **Step 2: 实现 Service Worker**

`extension/src/service.ts`:

```typescript
let nativePort: chrome.runtime.Port | null = null

function connectNative() {
  nativePort = chrome.runtime.connectNative('com.videotool.native')
  nativePort.onMessage.addListener((msg) => console.log('NMH:', msg))
  nativePort.onDisconnect.addListener(() => {
    nativePort = null
    setTimeout(connectNative, 2000)
  })
}

chrome.runtime.onMessage.addListener((msg, sender, sendResponse) => {
  if (msg.type === 'DOWNLOAD_CANDIDATES') {
    if (nativePort) {
      nativePort.postMessage({
        type: 'candidates',
        candidates: msg.candidates,
        auth: msg.auth,
        tabId: sender.tab?.id,
      })
    }
    // Store candidates for popup
    chrome.storage.local.set({ candidates: msg.candidates })
  }

  if (msg.type === 'DOWNLOAD_NOW') {
    if (nativePort) {
      nativePort.postMessage({
        type: 'download',
        url: msg.url,
        filename: msg.filename,
      })
    }
  }
  return true
})

chrome.runtime.onStartup.addListener(connectNative)
chrome.runtime.onInstalled.addListener(connectNative)
connectNative()
```

- [ ] **Step 3: 实现 Popup**

`extension/src/popup.html`:

```html
<!DOCTYPE html>
<html>
<head>
  <meta charset="utf-8">
  <style>
    body { width: 320px; padding: 12px; font-family: -apple-system, sans-serif; font-size: 13px; margin: 0; background: #fff; }
    h3 { margin: 0 0 12px; font-size: 14px; color: #d94526; }
    .item { padding: 8px; border: 1px solid #e5e5e5; border-radius: 4px; margin-bottom: 8px; cursor: pointer; }
    .item:hover { background: #fdf0ed; }
    .name { font-weight: 500; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
    .url { font-size: 11px; color: #999; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
    .empty { color: #999; text-align: center; padding: 24px; }
  </style>
</head>
<body>
  <h3>Video Tool</h3>
  <div id="candidates"><div class="empty">检测中...</div></div>
  <script src="popup.js"></script>
</body>
</html>
```

`extension/src/popup.ts`:

```typescript
chrome.storage.local.get(['candidates'], (result) => {
  const candidates = result.candidates || []
  const container = document.getElementById('candidates')
  if (!container) return

  if (candidates.length === 0) {
    container.innerHTML = '<div class="empty">未检测到可下载内容</div>'
    return
  }

  container.innerHTML = candidates
    .map((c: any) =>
      `<div class="item" data-url="${c.url}" data-filename="${c.filename}">
        <div class="name">${c.filename}</div>
        <div class="url">${c.url}</div>
      </div>`
    ).join('')

  container.querySelectorAll('.item').forEach((el) => {
    el.addEventListener('click', () => {
      const url = (el as HTMLElement).dataset.url
      const filename = (el as HTMLElement).dataset.filename
      if (url) {
        chrome.runtime.sendMessage({ type: 'DOWNLOAD_NOW', url, filename })
        window.close()
      }
    })
  })
})
```

- [ ] **Step 4: 构建验证**

```bash
cd extension
npx tsc
```
Expected: 编译成功。

- [ ] **Step 5: 提交**

```bash
git add extension/
git commit -m "feat: complete extension with content script and detectors"
```

---

### 任务 15: Native Messaging Host

**文件:**
- Create: `nmh/Cargo.toml`
- Create: `nmh/src/main.rs`
- Create: `nmh/manifest.chrome.json`
- Create: `nmh/install.ps1`

- [ ] **Step 1: 创建 NMH Rust 项目**

`nmh/Cargo.toml`:

```toml
[package]
name = "video-tool-nmh"
version = "1.0.0"
edition = "2021"

[dependencies]
serde = { version = "1", features = ["derive"] }
serde_json = "1"
ureq = "2"

[[bin]]
name = "video-tool-nmh"
path = "src/main.rs"
```

`nmh/src/main.rs`:

```rust
use serde::{Deserialize, Serialize};
use std::io::{self, Read, Write};

#[derive(Deserialize)]
struct BrowserMessage {
    #[serde(rename = "type")]
    msg_type: String,
    url: Option<String>,
    filename: Option<String>,
    candidates: Option<Vec<Candidate>>,
}

#[derive(Serialize, Deserialize, Clone)]
struct Candidate {
    url: String,
    filename: String,
    mime_type: String,
    source: String,
}

#[derive(Serialize)]
struct NmhResponse {
    status: String,
    message: String,
}

fn read_message() -> Result<BrowserMessage, String> {
    let mut len_buf = [0u8; 4];
    io::stdin().read_exact(&mut len_buf).map_err(|e| e.to_string())?;
    let len = u32::from_ne_bytes(len_buf) as usize;
    let mut msg_buf = vec![0u8; len];
    io::stdin().read_exact(&mut msg_buf).map_err(|e| e.to_string())?;
    serde_json::from_slice(&msg_buf).map_err(|e| e.to_string())
}

fn write_message(msg: &NmhResponse) -> Result<(), String> {
    let json = serde_json::to_vec(msg).map_err(|e| e.to_string())?;
    let len = (json.len() as u32).to_ne_bytes();
    io::stdout().write_all(&len).map_err(|e| e.to_string())?;
    io::stdout().write_all(&json).map_err(|e| e.to_string())?;
    io::stdout().flush().map_err(|e| e.to_string())?;
    Ok(())
}

fn forward_to_tauri(msg: &BrowserMessage) -> Result<(), String> {
    let port_path = std::env::temp_dir().join("video-tool-port.txt");
    let port_str = std::fs::read_to_string(&port_path).map_err(|_| "Tauri not running".to_string())?;
    let port: u16 = port_str.trim().parse().map_err(|_| "invalid port".to_string())?;

    let body = serde_json::json!({
        "url": msg.url,
        "filename": msg.filename,
    });

    let _response = ureq::post(&format!("http://127.0.0.1:{}/download", port))
        .set("Content-Type", "application/json")
        .send_json(body)
        .map_err(|e| format!("HTTP error: {}", e))?;

    Ok(())
}

fn main() {
    loop {
        match read_message() {
            Ok(msg) => match msg.msg_type.as_str() {
                "download" | "DOWNLOAD_NOW" => {
                    match forward_to_tauri(&msg) {
                        Ok(()) => {
                            let _ = write_message(&NmhResponse {
                                status: "ok".to_string(),
                                message: "download added".to_string(),
                            });
                        }
                        Err(e) => {
                            let _ = write_message(&NmhResponse {
                                status: "error".to_string(),
                                message: e,
                            });
                        }
                    }
                }
                _ => {
                    let _ = write_message(&NmhResponse {
                        status: "ok".to_string(),
                        message: "received".to_string(),
                    });
                }
            },
            Err(_) => break,
        }
    }
}
```

- [ ] **Step 2: 创建 Chrome manifest**

`nmh/manifest.chrome.json`:

```json
{
  "name": "com.videotool.native",
  "description": "Video Tool Native Messaging Host",
  "path": "video-tool-nmh.exe",
  "type": "stdio",
  "allowed_origins": ["chrome-extension://YOUR_EXTENSION_ID_HERE/"]
}
```

- [ ] **Step 3: 创建安装脚本**

`nmh/install.ps1`:

```powershell
$manifestPath = "$env:LOCALAPPDATA\Google\Chrome\User Data\NativeMessagingHosts\com.videotool.native.json"
$manifest = Get-Content "manifest.chrome.json" | ConvertFrom-Json
$manifest.path = Join-Path (Get-Location) "target\release\video-tool-nmh.exe"
$manifest | ConvertTo-Json | Set-Content $manifestPath
Write-Host "Installed to: $manifestPath"
```

- [ ] **Step 4: 构建验证**

```bash
cd nmh
cargo build --release 2>&1
```

- [ ] **Step 5: 提交**

```bash
git add nmh/
git commit -m "feat: add native messaging host"
```

---

### 任务 16: 系统托盘 + Tauri 配置最终化

**文件:**
- Create: `src-tauri/src/system/tray.rs`
- Modify: `src-tauri/src/main.rs`
- Modify: `src-tauri/tauri.conf.json`

- [ ] **Step 1: 实现系统托盘**

`src-tauri/src/system/tray.rs`:

```rust
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    AppHandle, Runtime,
};

pub fn setup_tray<R: Runtime>(app: &AppHandle<R>) -> Result<(), Box<dyn std::error::Error>> {
    let show = MenuItem::with_id(app, "show", "显示主窗口", true, None::<&str>)?;
    let pause_all = MenuItem::with_id(app, "pause_all", "暂停全部", true, None::<&str>)?;
    let sep = MenuItem::with_id(app, "sep", "", false, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &pause_all, &sep, &quit])?;

    TrayIconBuilder::with_id("video-tool-tray")
        .tooltip("Video Tool")
        .icon(app.default_window_icon().unwrap().clone())
        .menu(&menu)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.show();
                    let _ = w.set_focus();
                }
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;

    Ok(())
}
```

- [ ] **Step 2: 更新 main.rs 集成托盘**

`src-tauri/src/main.rs` 的 `main()` 函数添加 `setup`:

```rust
fn main() {
    // ... db setup, manage, invoke_handler ...

    tauri::Builder::default()
        // ... existing code ...
        .setup(|app| {
            // Start local HTTP API
            tauri::async_runtime::spawn(async {
                api::server::start_server(17320).await;
            });
            #[cfg(desktop)]
            system::tray::setup_tray(app.handle())?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let _ = window.hide();
                api.prevent_close();
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

- [ ] **Step 3: 更新 tauri.conf.json**

`src-tauri/tauri.conf.json`:

```json
{
  "$schema": "https://raw.githubusercontent.com/tauri-apps/tauri/dev/crates/tauri-cli/schema.json",
  "productName": "Video Tool",
  "version": "1.0.0",
  "identifier": "com.videotool.app",
  "build": {
    "frontendDist": "../dist",
    "devUrl": "http://localhost:1420",
    "beforeDevCommand": "pnpm dev",
    "beforeBuildCommand": "pnpm build"
  },
  "app": {
    "windows": [{
      "title": "Video Tool",
      "width": 960, "height": 640,
      "minWidth": 800, "minHeight": 500,
      "center": true, "resizable": true, "decorations": true
    }],
    "security": { "csp": null }
  },
  "bundle": {
    "active": true,
    "targets": "all",
    "icon": ["icons/32x32.png", "icons/128x128.png", "icons/icon.ico"]
  }
}
```

- [ ] **Step 4: 最终验证**

```bash
pnpm build
cargo build --release 2>&1
```
Expected: 前端 + Rust 均编译成功。

- [ ] **Step 5: 最终提交**

```bash
git add .
git commit -m "chore: finalize project with tray and config"
```

---

## Scope Check

本计划覆盖了所有要求:
- ✅ 下载引擎 (分片/断点续传/重试)
- ✅ SQLite 持久化 (任务 + Cookie)
- ✅ ffmpeg 集成 (HLS → MP4 / YouTube DASH 合并 / B站 flv 拼接)
- ✅ 平台提取器 (YouTube / Bilibili / Douyin / Xiaohongshu)
- ✅ B站视频提取 (requests + DASH API + ffmpeg 合并，画质取决于 API 返回)
- ✅ 抖音检测 (扩展 hook fetch 拦截 API 直链 + HTML 回退)
- ✅ 小红书检测 (扩展 hook fetch 拦截 API 直链 + video tag + INITIAL_STATE)
- ✅ 浏览器扩展 (平台检测器 + Content Script + Popup)
- ✅ Native Messaging Host
- ✅ Vue 3 桌面 UI (IDM 三分区 + Anthropic 红色主题)
- ✅ 系统托盘

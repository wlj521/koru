use std::path::Path;

use rusqlite::{params, Connection};
use serde::Serialize;

use crate::download::types::TaskStatus;

pub struct TaskStore {
    conn: Connection,
}

#[allow(clippy::too_many_arguments)]
impl TaskStore {
    pub fn open(db_path: &Path) -> Result<Self, String> {
        let conn = Connection::open(db_path).map_err(|e| format!("open db: {e}"))?;
        let store = Self { conn };
        store.migrate()?;
        Ok(store)
    }

    pub fn migrate(&self) -> Result<(), String> {
        self.conn
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS tasks (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    url TEXT NOT NULL,
                    filename TEXT NOT NULL,
                    save_path TEXT NOT NULL,
                    total_size INTEGER DEFAULT 0,
                    downloaded_size INTEGER DEFAULT 0,
                    status TEXT NOT NULL DEFAULT 'pending',
                    segments INTEGER DEFAULT 8,
                    mime_type TEXT,
                    platform TEXT,
                    created_at TEXT NOT NULL DEFAULT (datetime('now')),
                    completed_at TEXT,
                    error_message TEXT
                );
                CREATE TABLE IF NOT EXISTS segments (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    task_id INTEGER NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
                    idx INTEGER NOT NULL,
                    start_offset INTEGER NOT NULL,
                    end_offset INTEGER NOT NULL,
                    downloaded INTEGER DEFAULT 0,
                    status TEXT NOT NULL DEFAULT 'pending',
                    retry_count INTEGER DEFAULT 0
                );
                CREATE TABLE IF NOT EXISTS settings (
                    key TEXT PRIMARY KEY,
                    value TEXT NOT NULL
                );",
            )
            .map_err(|e| format!("migrate: {e}"))?;
        self.ensure_column("tasks", "audio_url", "TEXT")?;
        self.ensure_column("tasks", "referer", "TEXT")?;
        self.ensure_column("tasks", "request_headers", "TEXT")?;
        self.ensure_column("tasks", "audio_request_headers", "TEXT")?;
        self.ensure_column("tasks", "format_selector", "TEXT")?;
        Ok(())
    }

    fn ensure_column(&self, table: &str, column: &str, definition: &str) -> Result<(), String> {
        let mut stmt = self
            .conn
            .prepare(&format!("PRAGMA table_info({table})"))
            .map_err(|e| format!("prepare table info: {e}"))?;
        let exists = stmt
            .query_map([], |row| row.get::<_, String>(1))
            .map_err(|e| format!("query table info: {e}"))?
            .filter_map(Result::ok)
            .any(|name| name == column);

        if !exists {
            self.conn
                .execute_batch(&format!(
                    "ALTER TABLE {table} ADD COLUMN {column} {definition};"
                ))
                .map_err(|e| format!("add column {column}: {e}"))?;
        }

        Ok(())
    }

    pub fn insert_task(
        &self,
        url: &str,
        filename: &str,
        save_path: &str,
        total_size: u64,
        segments: u32,
        mime_type: Option<&str>,
        platform: Option<&str>,
        audio_url: Option<&str>,
        referer: Option<&str>,
        request_headers: Option<&str>,
        audio_request_headers: Option<&str>,
        format_selector: Option<&str>,
    ) -> Result<i64, String> {
        self.conn
            .execute(
                "INSERT INTO tasks (url, filename, save_path, total_size, segments, mime_type, platform, audio_url, referer, request_headers, audio_request_headers, format_selector)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![url, filename, save_path, total_size as i64, segments as i32, mime_type, platform, audio_url, referer, request_headers, audio_request_headers, format_selector],
            )
            .map_err(|e| format!("insert task: {e}"))?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn list_tasks(&self) -> Result<Vec<TaskRow>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, url, filename, save_path, total_size, downloaded_size, status, segments, mime_type, platform, created_at, completed_at, error_message, audio_url, referer, request_headers, audio_request_headers, format_selector FROM tasks ORDER BY created_at DESC")
            .map_err(|e| format!("prepare: {e}"))?;

        let rows = stmt
            .query_map([], |row| {
                let status_str: String = row.get(6)?;
                Ok(TaskRow {
                    id: row.get(0)?,
                    url: row.get(1)?,
                    filename: row.get(2)?,
                    save_path: row.get(3)?,
                    total_size: row.get::<_, i64>(4)? as u64,
                    downloaded_size: row.get::<_, i64>(5)? as u64,
                    status: status_str.parse().unwrap_or(TaskStatus::Pending),
                    segments: row.get(7)?,
                    mime_type: row.get(8)?,
                    platform: row.get(9)?,
                    created_at: row.get::<_, String>(10)?.replace(' ', "T") + "Z",
                    completed_at: row.get::<_, Option<String>>(11)?
                        .map(|v| v.replace(' ', "T") + "Z"),
                    error_message: row.get(12)?,
                    audio_url: row.get(13)?,
                    referer: row.get(14)?,
                    request_headers: row.get(15)?,
                    audio_request_headers: row.get(16)?,
                    format_selector: row.get(17)?,
                    video_total: None,
                    video_downloaded: None,
                    audio_total: None,
                    audio_downloaded: None,
                    merge_phase: None,
                })
            })
            .map_err(|e| format!("query: {e}"))?;

        let mut result = Vec::new();
        for row in rows {
            result.push(row.map_err(|e| format!("read row: {e}"))?);
        }
        Ok(result)
    }

    pub fn get_task(&self, task_id: i64) -> Result<Option<TaskRow>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, url, filename, save_path, total_size, downloaded_size, status, segments, mime_type, platform, created_at, completed_at, error_message, audio_url, referer, request_headers, audio_request_headers, format_selector FROM tasks WHERE id = ?1")
            .map_err(|e| format!("prepare get task: {e}"))?;

        let mut rows = stmt
            .query_map(params![task_id], |row| {
                let status_str: String = row.get(6)?;
                Ok(TaskRow {
                    id: row.get(0)?,
                    url: row.get(1)?,
                    filename: row.get(2)?,
                    save_path: row.get(3)?,
                    total_size: row.get::<_, i64>(4)? as u64,
                    downloaded_size: row.get::<_, i64>(5)? as u64,
                    status: status_str.parse().unwrap_or(TaskStatus::Pending),
                    segments: row.get(7)?,
                    mime_type: row.get(8)?,
                    platform: row.get(9)?,
                    created_at: row.get::<_, String>(10)?.replace(' ', "T") + "Z",
                    completed_at: row.get::<_, Option<String>>(11)?
                        .map(|v| v.replace(' ', "T") + "Z"),
                    error_message: row.get(12)?,
                    audio_url: row.get(13)?,
                    referer: row.get(14)?,
                    request_headers: row.get(15)?,
                    audio_request_headers: row.get(16)?,
                    format_selector: row.get(17)?,
                    video_total: None,
                    video_downloaded: None,
                    audio_total: None,
                    audio_downloaded: None,
                    merge_phase: None,
                })
            })
            .map_err(|e| format!("query get task: {e}"))?;

        match rows.next() {
            Some(row) => Ok(Some(row.map_err(|e| format!("read task: {e}"))?)),
            None => Ok(None),
        }
    }

    #[allow(dead_code)]
    pub fn update_status(&self, task_id: i64, status: &TaskStatus) -> Result<(), String> {
        let status_str = format!("{:?}", status).to_lowercase();
        self.conn
            .execute(
                "UPDATE tasks SET status = ?1 WHERE id = ?2",
                params![status_str, task_id],
            )
            .map_err(|e| format!("update status: {e}"))?;
        Ok(())
    }

    pub fn mark_downloading(&self, task_id: i64) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE tasks SET status = 'downloading', completed_at = NULL, error_message = NULL WHERE id = ?1",
                params![task_id],
            )
            .map_err(|e| format!("mark downloading: {e}"))?;
        Ok(())
    }

    pub fn reset_for_restart(&self, task_id: i64) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE tasks SET status = 'downloading', downloaded_size = 0, completed_at = NULL, error_message = NULL, created_at = datetime('now') WHERE id = ?1",
                params![task_id],
            )
            .map_err(|e| format!("reset for restart: {e}"))?;
        Ok(())
    }

    pub fn mark_paused(&self, task_id: i64) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE tasks SET status = 'paused' WHERE id = ?1",
                params![task_id],
            )
            .map_err(|e| format!("mark paused: {e}"))?;
        Ok(())
    }

    pub fn mark_completed(&self, task_id: i64, downloaded_size: u64) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE tasks SET status = 'completed', downloaded_size = ?1, completed_at = datetime('now'), error_message = NULL WHERE id = ?2",
                params![downloaded_size as i64, task_id],
            )
            .map_err(|e| format!("mark completed: {e}"))?;
        Ok(())
    }

    pub fn mark_failed(&self, task_id: i64, error_message: &str) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE tasks SET status = 'failed', error_message = ?1 WHERE id = ?2",
                params![error_message, task_id],
            )
            .map_err(|e| format!("mark failed: {e}"))?;
        Ok(())
    }

    pub fn update_progress(&self, task_id: i64, downloaded_size: u64) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE tasks SET downloaded_size = ?1 WHERE id = ?2",
                params![downloaded_size as i64, task_id],
            )
            .map_err(|e| format!("update progress: {e}"))?;
        Ok(())
    }

    pub fn update_filename(&self, task_id: i64, filename: &str) -> Result<(), String> {
        // 同时更新 save_path 中的文件名（如果 save_path 看起来像文件路径）
        let row = self.conn.query_row(
            "SELECT save_path FROM tasks WHERE id = ?1",
            params![task_id],
            |row| row.get::<_, String>(0),
        );
        if let Ok(save_path) = row {
            let path = std::path::Path::new(&save_path);
            if path.extension().is_some() {
                if let Some(parent) = path.parent() {
                    let new_path = parent.join(filename).to_string_lossy().to_string();
                    self.conn.execute(
                        "UPDATE tasks SET filename = ?1, save_path = ?2 WHERE id = ?3",
                        params![filename, new_path, task_id],
                    ).map_err(|e| format!("update filename: {e}"))?;
                    return Ok(());
                }
            }
        }
        self.conn
            .execute(
                "UPDATE tasks SET filename = ?1 WHERE id = ?2",
                params![filename, task_id],
            )
            .map_err(|e| format!("update filename: {e}"))?;
        Ok(())
    }

    pub fn update_total_size(&self, task_id: i64, total_size: u64) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE tasks SET total_size = ?1 WHERE id = ?2",
                params![total_size as i64, task_id],
            )
            .map_err(|e| format!("update total size: {e}"))?;
        Ok(())
    }

    pub fn update_segments(&self, task_id: i64, segments: u32) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE tasks SET segments = ?1 WHERE id = ?2",
                params![segments as i32, task_id],
            )
            .map_err(|e| format!("update segments: {e}"))?;
        Ok(())
    }

    pub fn delete_task(&self, task_id: i64) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM tasks WHERE id = ?1", params![task_id])
            .map_err(|e| format!("delete: {e}"))?;
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct TaskRow {
    pub id: i64,
    pub url: String,
    pub filename: String,
    pub save_path: String,
    pub total_size: u64,
    pub downloaded_size: u64,
    pub status: TaskStatus,
    pub segments: u32,
    pub mime_type: Option<String>,
    pub platform: Option<String>,
    pub created_at: String,
    pub completed_at: Option<String>,
    pub error_message: Option<String>,
    pub audio_url: Option<String>,
    pub referer: Option<String>,
    #[serde(skip_serializing)]
    pub request_headers: Option<String>,
    #[serde(skip_serializing)]
    pub audio_request_headers: Option<String>,
    #[serde(skip_serializing)]
    pub format_selector: Option<String>,
    /// YouTube: 视频流总字节（实时更新，不持久化）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub video_total: Option<u64>,
    /// YouTube: 视频流已下载字节
    #[serde(skip_serializing_if = "Option::is_none")]
    pub video_downloaded: Option<u64>,
    /// YouTube: 音频流总字节
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audio_total: Option<u64>,
    /// YouTube: 音频流已下载字节
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audio_downloaded: Option<u64>,
    /// YouTube: 合并阶段 ("waiting" / "merging" / "done")
    #[serde(skip_serializing_if = "Option::is_none")]
    pub merge_phase: Option<String>,
}

impl std::str::FromStr for TaskStatus {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "pending" => Ok(TaskStatus::Pending),
            "downloading" => Ok(TaskStatus::Downloading),
            "paused" => Ok(TaskStatus::Paused),
            "completed" => Ok(TaskStatus::Completed),
            "failed" => Ok(TaskStatus::Failed),
            _ => Err(format!("unknown status: {s}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_task_store() {
        let tmp = std::env::temp_dir().join("test_task_store.db");
        let _ = std::fs::remove_file(&tmp);

        let store = TaskStore::open(&tmp).unwrap();
        let id = store
            .insert_task(
                "https://example.com/video.mp4",
                "video.mp4",
                "/downloads",
                1000,
                4,
                Some("video/mp4"),
                Some("generic"),
                None,
                None,
                None,
                None,
                None,
            )
            .unwrap();
        assert!(id > 0);

        let tasks = store.list_tasks().unwrap();
        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks[0].url, "https://example.com/video.mp4");

        store.update_status(id, &TaskStatus::Completed).unwrap();
        let tasks = store.list_tasks().unwrap();
        assert_eq!(tasks[0].status, TaskStatus::Completed);

        store.delete_task(id).unwrap();
        let tasks = store.list_tasks().unwrap();
        assert_eq!(tasks.len(), 0);

        let _ = std::fs::remove_file(&tmp);
    }
}

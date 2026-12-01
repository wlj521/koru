use std::path::Path;

use rusqlite::{params, Connection, Row};
use serde::Serialize;

use crate::download::types::TaskStatus;

pub struct TaskStore {
    conn: Connection,
}

pub struct NewTask<'a> {
    pub url: &'a str,
    pub filename: &'a str,
    pub save_path: &'a str,
    pub total_size: u64,
    pub segments: u32,
    pub mime_type: Option<&'a str>,
    pub platform: Option<&'a str>,
    pub audio_url: Option<&'a str>,
    pub referer: Option<&'a str>,
    pub request_headers: Option<&'a str>,
    pub audio_request_headers: Option<&'a str>,
    pub format_selector: Option<&'a str>,
    pub subtitle_urls: Option<&'a str>,
    pub subtitle_langs: Option<&'a str>,
}

impl TaskStore {
    pub fn open(db_path: &Path) -> Result<Self, String> {
        let conn = Connection::open(db_path).map_err(|e| format!("open db: {e}"))?;
        // WAL + synchronous=NORMAL: progress rows are written on a tight cadence from
        // async download tasks; the default rollback journal fsyncs on every UPDATE,
        // blocking the tokio worker. WAL makes these writes non-blocking and safe.
        // busy_timeout: 外部工具（备份、DB 浏览器）短暂持有写锁时不要立刻报 busy。
        conn.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA busy_timeout=5000;",
        )
        .map_err(|e| format!("set db pragmas: {e}"))?;
        let store = Self { conn };
        store.migrate()?;
        Ok(store)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self, String> {
        let conn =
            Connection::open_in_memory().map_err(|error| format!("open memory db: {error}"))?;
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
                -- 列表与分类计数都按创建时间倒序全表读，没有索引时每次轮询都要临时排序
                CREATE INDEX IF NOT EXISTS idx_tasks_created_at ON tasks(created_at DESC, id DESC);",
            )
            .map_err(|e| format!("migrate: {e}"))?;
        self.ensure_column("tasks", "audio_url", "TEXT")?;
        self.ensure_column("tasks", "referer", "TEXT")?;
        self.ensure_column("tasks", "request_headers", "TEXT")?;
        self.ensure_column("tasks", "audio_request_headers", "TEXT")?;
        self.ensure_column("tasks", "format_selector", "TEXT")?;
        self.ensure_column("tasks", "subtitle_urls", "TEXT")?;
        self.ensure_column("tasks", "subtitle_mode", "TEXT")?;
        self.ensure_column("tasks", "subtitle_langs", "TEXT")?;
        self.ensure_column("tasks", "source", "TEXT NOT NULL DEFAULT 'download'")?;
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

    pub fn insert_task(&self, t: &NewTask) -> Result<i64, String> {
        self.conn
            .execute(
                "INSERT INTO tasks (url, filename, save_path, total_size, segments, mime_type, platform, audio_url, referer, request_headers, audio_request_headers, format_selector, subtitle_urls, subtitle_langs)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
                params![
                    t.url, t.filename, t.save_path, t.total_size as i64,
                    t.segments as i32, t.mime_type, t.platform, t.audio_url,
                    t.referer, t.request_headers, t.audio_request_headers,
                    t.format_selector, t.subtitle_urls,
                    t.subtitle_langs,
                ],
            )
            .map_err(|e| format!("insert task: {e}"))?;
        Ok(self.conn.last_insert_rowid())
    }

    /// 导入本地视频：直接作为一条已完成的本地记录写入。
    /// `url` 存原文件路径，`save_path` 存所在目录，删除记录时复用下载任务的
    /// 文件清理路径。
    pub fn insert_imported_task(
        &self,
        path: &str,
        filename: &str,
        save_path: &str,
        size: u64,
        mime_type: Option<&str>,
    ) -> Result<i64, String> {
        self.insert_completed_task(path, filename, save_path, size, mime_type, "local", "local")
    }

    /// 剪辑导出产物：作为一条已完成的生成记录写入。
    pub fn insert_generated_task(
        &self,
        path: &str,
        filename: &str,
        save_path: &str,
        size: u64,
        mime_type: Option<&str>,
        platform: &str,
    ) -> Result<i64, String> {
        self.insert_completed_task(
            path,
            filename,
            save_path,
            size,
            mime_type,
            platform,
            "generated",
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn insert_completed_task(
        &self,
        path: &str,
        filename: &str,
        save_path: &str,
        size: u64,
        mime_type: Option<&str>,
        platform: &str,
        source: &str,
    ) -> Result<i64, String> {
        self.conn
            .execute(
                "INSERT INTO tasks (url, filename, save_path, total_size, downloaded_size, status, segments, mime_type, platform, source, created_at, completed_at)
                 VALUES (?1, ?2, ?3, ?4, ?4, 'completed', 1, ?5, ?6, ?7, datetime('now'), datetime('now'))",
                params![
                    path,
                    filename,
                    save_path,
                    size as i64,
                    mime_type,
                    platform,
                    source
                ],
            )
            .map_err(|e| format!("insert completed task: {e}"))?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn list_tasks(&self) -> Result<Vec<TaskRow>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, url, filename, save_path, total_size, downloaded_size, status, segments, mime_type, platform, created_at, completed_at, error_message, audio_url, referer, request_headers, audio_request_headers, format_selector, subtitle_urls, subtitle_langs, source FROM tasks ORDER BY created_at DESC")
            .map_err(|e| format!("prepare: {e}"))?;

        let rows = stmt
            .query_map([], row_to_task)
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
            .prepare("SELECT id, url, filename, save_path, total_size, downloaded_size, status, segments, mime_type, platform, created_at, completed_at, error_message, audio_url, referer, request_headers, audio_request_headers, format_selector, subtitle_urls, subtitle_langs, source FROM tasks WHERE id = ?1")
            .map_err(|e| format!("prepare get task: {e}"))?;

        let mut rows = stmt
            .query_map(params![task_id], row_to_task)
            .map_err(|e| format!("query get task: {e}"))?;

        match rows.next() {
            Some(row) => Ok(Some(row.map_err(|e| format!("read task: {e}"))?)),
            None => Ok(None),
        }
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
        // CAS 到「还能暂停」的状态：下载可能在同一刻已经跑完，无条件 UPDATE 会把
        // completed 改回 paused（文件完整但界面显示已暂停）。已失败的任务同理不该
        // 被暂停掩盖成可恢复状态。
        self.conn
            .execute(
                "UPDATE tasks SET status = 'paused' WHERE id = ?1 AND status IN ('downloading', 'pending')",
                params![task_id],
            )
            .map_err(|e| format!("mark paused: {e}"))?;
        Ok(())
    }

    pub fn mark_completed(&self, task_id: i64, downloaded_size: u64) -> Result<(), String> {
        // CAS 到 downloading：完成回调可能晚于用户暂停到达，不能把 paused 覆盖成 completed。
        // 0 行受影响说明状态已被改掉，属正常竞态，不算错误。
        self.conn
            .execute(
                "UPDATE tasks SET status = 'completed', downloaded_size = ?1, completed_at = datetime('now'), error_message = NULL, total_size = MAX(total_size, ?1) WHERE id = ?2 AND status = 'downloading'",
                params![downloaded_size as i64, task_id],
            )
            .map_err(|e| format!("mark completed: {e}"))?;
        Ok(())
    }

    /// 启动时把上次进程残留的 downloading 归为 paused：下载线程已随进程消失，不会再有回调。
    /// 返回受影响行数，供启动日志说明恢复了多少条。
    pub fn recover_interrupted(&self) -> Result<usize, String> {
        self.conn
            .execute(
                "UPDATE tasks SET status = 'paused', error_message = NULL WHERE status = 'downloading'",
                [],
            )
            .map_err(|e| format!("recover interrupted: {e}"))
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
                    self.conn
                        .execute(
                            "UPDATE tasks SET filename = ?1, save_path = ?2 WHERE id = ?3",
                            params![filename, new_path, task_id],
                        )
                        .map_err(|e| format!("update filename: {e}"))?;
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
    pub source: String,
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
    pub subtitle_urls: Option<String>,
    pub subtitle_langs: Option<String>,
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
    /// HLS VOD 总分片数（实时更新，不持久化）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hls_total_segments: Option<u32>,
    /// HLS 已完成分片数
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hls_completed_segments: Option<u32>,
    /// HLS VOD 总时长（秒）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hls_total_duration: Option<f64>,
    /// HLS 已完成时长（秒）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hls_finished_duration: Option<f64>,
}

/// Shared row mapper for both `list_tasks` and `get_task`.
fn row_to_task(row: &Row) -> rusqlite::Result<TaskRow> {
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
        completed_at: row
            .get::<_, Option<String>>(11)?
            .map(|v| v.replace(' ', "T") + "Z"),
        error_message: row.get(12)?,
        audio_url: row.get(13)?,
        referer: row.get(14)?,
        request_headers: row.get(15)?,
        audio_request_headers: row.get(16)?,
        format_selector: row.get(17)?,
        subtitle_urls: row.get(18)?,
        subtitle_langs: row.get(19)?,
        source: row.get(20)?,
        video_total: None,
        video_downloaded: None,
        audio_total: None,
        audio_downloaded: None,
        merge_phase: None,
        hls_total_segments: None,
        hls_completed_segments: None,
        hls_total_duration: None,
        hls_finished_duration: None,
    })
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
    use super::{NewTask, TaskStore};
    use crate::download::types::TaskStatus;

    fn insert_task(store: &TaskStore, url: &str) -> i64 {
        store
            .insert_task(&NewTask {
                url,
                filename: "video.mp4",
                save_path: "C:/tmp/video.mp4",
                total_size: 0,
                segments: 1,
                mime_type: Some("video/mp4"),
                platform: Some("generic"),
                audio_url: None,
                referer: None,
                request_headers: None,
                audio_request_headers: None,
                format_selector: None,
                subtitle_urls: None,
                subtitle_langs: None,
            })
            .expect("insert task")
    }

    fn status_of(store: &TaskStore, task_id: i64) -> TaskStatus {
        store
            .get_task(task_id)
            .expect("get task")
            .expect("task exists")
            .status
    }

    #[test]
    fn open_in_memory_creates_schema() {
        let store = TaskStore::open_in_memory().expect("open test store");

        let count: i64 = store
            .conn
            .query_row("SELECT COUNT(*) FROM tasks", [], |row| row.get(0))
            .expect("query tasks");

        assert_eq!(count, 0);
    }

    #[test]
    fn mark_completed_does_not_override_paused() {
        let store = TaskStore::open_in_memory().expect("open test store");
        let task_id = insert_task(&store, "https://example.com/paused.mp4");

        store.mark_paused(task_id).expect("mark paused");
        // 迟到的完成回调不能把用户暂停覆盖掉
        store.mark_completed(task_id, 1024).expect("mark completed");

        assert_eq!(status_of(&store, task_id), TaskStatus::Paused);
    }

    /// 反方向竞态：下载已经跑完（completed），用户此刻点暂停。
    /// `mark_paused` 若无条件 UPDATE，会把已完成的文件改回 paused，
    /// 用户看到「已暂停」但文件其实是完整的，进度条卡在 99%。
    #[test]
    fn mark_paused_does_not_override_completed() {
        let store = TaskStore::open_in_memory().expect("open test store");
        let task_id = insert_task(&store, "https://example.com/finished.mp4");

        store.mark_downloading(task_id).expect("mark downloading");
        store.mark_completed(task_id, 2048).expect("mark completed");
        // 迟到的暂停请求不能把完成态覆盖掉
        store.mark_paused(task_id).expect("mark paused");

        assert_eq!(status_of(&store, task_id), TaskStatus::Completed);
        // 完成时间与大小也必须保留
        let task = store
            .get_task(task_id)
            .expect("get task")
            .expect("task exists");
        assert_eq!(task.downloaded_size, 2048);
    }

    #[test]
    fn recover_interrupted_pauses_only_downloading() {
        let store = TaskStore::open_in_memory().expect("open test store");
        let interrupted = insert_task(&store, "https://example.com/interrupted.mp4");
        let finished = insert_task(&store, "https://example.com/finished.mp4");

        store
            .mark_downloading(interrupted)
            .expect("mark interrupted downloading");
        // 完成态必须从 downloading 迁入，pending 直接 mark_completed 会被 CAS 拒绝
        store
            .mark_downloading(finished)
            .expect("mark finished downloading");
        store
            .mark_completed(finished, 2048)
            .expect("mark completed");

        let recovered = store.recover_interrupted().expect("recover interrupted");

        assert_eq!(recovered, 1);
        assert_eq!(status_of(&store, interrupted), TaskStatus::Paused);
        assert_eq!(status_of(&store, finished), TaskStatus::Completed);
    }

    #[test]
    fn insert_imported_task_marks_local_and_completed() {
        let store = TaskStore::open_in_memory().expect("open test store");

        let id = store
            .insert_imported_task(
                "C:/tmp/imported.mp4",
                "imported.mp4",
                "C:/tmp",
                2048,
                Some("video/mp4"),
            )
            .expect("insert imported task");

        let task = store.get_task(id).expect("get task").expect("task exists");
        assert_eq!(task.source, "local");
        assert_eq!(task.status, TaskStatus::Completed);
        assert_eq!(task.total_size, 2048);
        assert_eq!(task.downloaded_size, 2048);
        assert_eq!(task.platform.as_deref(), Some("local"));
    }

    #[test]
    fn insert_task_defaults_source_to_download() {
        let store = TaskStore::open_in_memory().expect("open test store");
        let id = insert_task(&store, "https://example.com/source.mp4");
        let task = store.get_task(id).expect("get task").expect("task exists");
        assert_eq!(task.source, "download");
    }

    #[test]
    fn insert_generated_task_marks_generated() {
        let store = TaskStore::open_in_memory().expect("open test store");
        let id = store
            .insert_generated_task(
                "C:/tmp/edited.mp4",
                "edited.mp4",
                "C:/tmp",
                4096,
                Some("video/mp4"),
                "editor",
            )
            .expect("insert generated task");
        let task = store.get_task(id).expect("get task").expect("task exists");
        assert_eq!(task.source, "generated");
        assert_eq!(task.platform.as_deref(), Some("editor"));
        assert_eq!(task.status, TaskStatus::Completed);
    }
}

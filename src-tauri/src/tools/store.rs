use std::path::Path;

use rusqlite::{params, Connection, Row};
use serde::{Deserialize, Serialize};

#[allow(dead_code)]
pub(crate) struct ToolStore {
    conn: Connection,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct ToolParams {
    pub mode: String, // "convert" | "extract_audio"
    pub audio_codec: Option<String>, // extract_audio: aac/libmp3lame/libopus/flac/copy
    pub audio_bitrate: Option<String>, // extract_audio: 128k/192k/256k/320k
    pub audio_sample_rate: Option<u32>, // extract_audio: 44100/48000
    pub audio_channels: Option<String>, // extract_audio: 原始/立体声/单声道
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct ToolTaskRow {
    pub id: i64,
    pub input_path: String,
    pub output_path: String,
    pub filename: String,
    pub preset: Option<String>,
    pub params: Option<ToolParams>,
    pub status: String,
    pub file_size: u64,
    pub progress: f64,
    pub error_message: Option<String>,
    pub created_at: String,
}

#[allow(dead_code)]
impl ToolStore {
    pub fn open(db_path: &Path) -> Result<Self, String> {
        let conn = Connection::open(db_path).map_err(|e| format!("open compress db: {e}"))?;
        let store = Self { conn };
        store.migrate()?;
        Ok(store)
    }

    fn migrate(&self) -> Result<(), String> {
        self.conn
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS tool_tasks (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    input_path TEXT NOT NULL,
                    output_path TEXT NOT NULL,
                    filename TEXT NOT NULL,
                    preset TEXT,
                    params TEXT,
                    status TEXT NOT NULL DEFAULT 'pending',
                    file_size INTEGER DEFAULT 0,
                    progress REAL DEFAULT 0,
                    error_message TEXT,
                    created_at TEXT DEFAULT (datetime('now'))
                );",
            )
            .map_err(|e| format!("migrate compress: {e}"))?;
        Ok(())
    }

    pub fn insert_task(
        &self,
        input_path: &str,
        output_path: &str,
        filename: &str,
        preset: Option<&str>,
        params: Option<&ToolParams>,
        file_size: u64,
    ) -> Result<i64, String> {
        let params_json = params
            .map(|p| serde_json::to_string(p).unwrap_or_default());
        self.conn
            .execute(
                "INSERT INTO tool_tasks (input_path, output_path, filename, preset, params, file_size)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    input_path,
                    output_path,
                    filename,
                    preset,
                    params_json.as_deref(),
                    file_size as i64,
                ],
            )
            .map_err(|e| format!("insert compress task: {e}"))?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn list_tasks(&self) -> Result<Vec<ToolTaskRow>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, input_path, output_path, filename, preset, params, status, file_size, progress, error_message, created_at
                 FROM tool_tasks ORDER BY created_at DESC",
            )
            .map_err(|e| format!("prepare list: {e}"))?;

        let rows = stmt
            .query_map([], row_to_tool_task)
            .map_err(|e| format!("query list: {e}"))?;

        let mut result = Vec::new();
        for row in rows {
            result.push(row.map_err(|e| format!("read row: {e}"))?);
        }
        Ok(result)
    }

    pub fn get_task(&self, task_id: i64) -> Result<Option<ToolTaskRow>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, input_path, output_path, filename, preset, params, status, file_size, progress, error_message, created_at
                 FROM tool_tasks WHERE id = ?1",
            )
            .map_err(|e| format!("prepare get: {e}"))?;

        let mut rows = stmt
            .query_map(params![task_id], row_to_tool_task)
            .map_err(|e| format!("query get: {e}"))?;

        match rows.next() {
            Some(row) => Ok(Some(row.map_err(|e| format!("read task: {e}"))?)),
            None => Ok(None),
        }
    }

    pub fn update_status(&self, task_id: i64, status: &str) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE tool_tasks SET status = ?1 WHERE id = ?2",
                params![status, task_id],
            )
            .map_err(|e| format!("update status: {e}"))?;
        Ok(())
    }

    pub fn update_progress(&self, task_id: i64, progress: f64) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE tool_tasks SET progress = ?1 WHERE id = ?2",
                params![progress, task_id],
            )
            .map_err(|e| format!("update progress: {e}"))?;
        Ok(())
    }

    pub fn update_file_size(&self, task_id: i64, file_size: u64) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE tool_tasks SET file_size = ?1 WHERE id = ?2",
                params![file_size as i64, task_id],
            )
            .map_err(|e| format!("update file size: {e}"))?;
        Ok(())
    }

    pub fn mark_failed(&self, task_id: i64, error_message: &str) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE tool_tasks SET status = 'failed', error_message = ?1 WHERE id = ?2",
                params![error_message, task_id],
            )
            .map_err(|e| format!("mark failed: {e}"))?;
        Ok(())
    }

    pub fn mark_completed(&self, task_id: i64) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE tool_tasks SET status = 'completed', progress = 100 WHERE id = ?1",
                params![task_id],
            )
            .map_err(|e| format!("mark completed: {e}"))?;
        Ok(())
    }

    pub fn delete_task(&self, task_id: i64) -> Result<(), String> {
        self.conn
            .execute(
                "DELETE FROM tool_tasks WHERE id = ?1",
                params![task_id],
            )
            .map_err(|e| format!("delete: {e}"))?;
        Ok(())
    }

    pub fn update_params(&self, task_ids: &[i64], params: &ToolParams) -> Result<(), String> {
        let json = serde_json::to_string(params).map_err(|e| format!("serialize params: {e}"))?;
        let mut stmt = self.conn
            .prepare("UPDATE tool_tasks SET params = ?1, preset = ?2 WHERE id = ?3 AND status = 'pending'")
            .map_err(|e| format!("prepare update params: {e}"))?;
        for &id in task_ids {
            stmt.execute(params![json, params.mode, id])
                .map_err(|e| format!("update params: {e}"))?;
        }
        Ok(())
    }

    pub fn update_output_path(&self, task_id: i64, output_path: &str) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE tool_tasks SET output_path = ?1 WHERE id = ?2 AND status = 'pending'",
                params![output_path, task_id],
            )
            .map_err(|e| format!("update output path: {e}"))?;
        Ok(())
    }

    pub fn delete_done_tasks(&self) -> Result<u64, String> {
        let affected = self
            .conn
            .execute(
                "DELETE FROM tool_tasks WHERE status IN ('completed', 'failed')",
                [],
            )
            .map_err(|e| format!("delete done: {e}"))?;
        Ok(affected as u64)
    }
}

fn row_to_tool_task(row: &Row) -> rusqlite::Result<ToolTaskRow> {
    let params_json: Option<String> = row.get(5)?;
    let params: Option<ToolParams> = params_json.and_then(|json| {
        serde_json::from_str(&json).map_err(|e| {
            eprintln!("[compress] corrupted params json: {e}");
        }).ok()
    });

    Ok(ToolTaskRow {
        id: row.get(0)?,
        input_path: row.get(1)?,
        output_path: row.get(2)?,
        filename: row.get(3)?,
        preset: row.get(4)?,
        params,
        status: row.get(6)?,
        file_size: row.get::<_, i64>(7)? as u64,
        progress: row.get(8)?,
        error_message: row.get(9)?,
        created_at: row.get::<_, String>(10)?.replace(' ', "T") + "Z",
    })
}

# 视频压缩功能实现计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 为 Koru 添加独立的视频压缩功能，支持本地文件压缩、格式转换和音频提取。

**Architecture:** 完全独立的子系统，Rust 后端管理压缩任务和 ffmpeg 执行，前端通过独立窗口展示队列和进度。使用独立 SQLite 数据库，任务完成后自动清理。

**Tech Stack:** Rust + Tauri 2.x + Vue 3 + Pinia + ffmpeg

---

### Task 1: 创建 Rust 压缩模块结构

**Files:**
- Create: `src-tauri/src/compress/mod.rs`
- Create: `src-tauri/src/compress/store.rs`
- Create: `src-tauri/src/compress/engine.rs`
- Create: `src-tauri/src/compress/commands.rs`
- Modify: `src-tauri/src/lib.rs:1-9` (添加 `mod compress;`)

- [ ] **Step 1: 创建 compress 模块目录和入口文件**

创建 `src-tauri/src/compress/mod.rs`：

```rust
pub mod store;
pub mod engine;
pub mod commands;
```

- [ ] **Step 2: 在 lib.rs 中注册模块**

在 `src-tauri/src/lib.rs` 第 8 行后添加：

```rust
mod compress;
```

- [ ] **Step 3: 创建空的 store.rs 骨架**

创建 `src-tauri/src/compress/store.rs`：

```rust
use std::path::Path;
use rusqlite::{params, Connection, Row};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct CompressTaskRow {
    pub id: i64,
    pub input_path: String,
    pub output_path: String,
    pub filename: String,
    pub preset: Option<String>,
    pub params: Option<String>,
    pub status: String,
    pub file_size: u64,
    pub progress: f64,
    pub error_message: Option<String>,
    pub created_at: String,
}

pub struct CompressStore {
    conn: Connection,
}

impl CompressStore {
    pub fn open(db_path: &Path) -> Result<Self, String> {
        let conn = Connection::open(db_path).map_err(|e| format!("open compress db: {e}"))?;
        let store = Self { conn };
        store.migrate()?;
        Ok(store)
    }

    fn migrate(&self) -> Result<(), String> {
        self.conn
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS compress_tasks (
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
            .map_err(|e| format!("migrate compress db: {e}"))?;
        Ok(())
    }

    pub fn insert_task(&self, input_path: &str, output_path: &str, filename: &str, preset: Option<&str>, params: Option<&str>, file_size: u64) -> Result<i64, String> {
        self.conn
            .execute(
                "INSERT INTO compress_tasks (input_path, output_path, filename, preset, params, file_size) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![input_path, output_path, filename, preset, params, file_size as i64],
            )
            .map_err(|e| format!("insert compress task: {e}"))?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn list_tasks(&self) -> Result<Vec<CompressTaskRow>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, input_path, output_path, filename, preset, params, status, file_size, progress, error_message, created_at FROM compress_tasks ORDER BY created_at DESC")
            .map_err(|e| format!("prepare list: {e}"))?;
        let rows = stmt.query_map([], row_to_compress_task).map_err(|e| format!("query list: {e}"))?;
        let mut result = Vec::new();
        for row in rows {
            result.push(row.map_err(|e| format!("read row: {e}"))?);
        }
        Ok(result)
    }

    pub fn update_progress(&self, task_id: i64, progress: f64) -> Result<(), String> {
        self.conn
            .execute("UPDATE compress_tasks SET progress = ?1 WHERE id = ?2", params![progress, task_id])
            .map_err(|e| format!("update progress: {e}"))?;
        Ok(())
    }

    pub fn update_status(&self, task_id: i64, status: &str, error_message: Option<&str>) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE compress_tasks SET status = ?1, error_message = ?2 WHERE id = ?3",
                params![status, error_message, task_id],
            )
            .map_err(|e| format!("update status: {e}"))?;
        Ok(())
    }

    pub fn delete_task(&self, task_id: i64) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM compress_tasks WHERE id = ?1", params![task_id])
            .map_err(|e| format!("delete: {e}"))?;
        Ok(())
    }

    pub fn cleanup_all(&self) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM compress_tasks WHERE status IN ('done', 'failed')", [])
            .map_err(|e| format!("cleanup: {e}"))?;
        Ok(())
    }
}

fn row_to_compress_task(row: &Row) -> rusqlite::Result<CompressTaskRow> {
    Ok(CompressTaskRow {
        id: row.get(0)?,
        input_path: row.get(1)?,
        output_path: row.get(2)?,
        filename: row.get(3)?,
        preset: row.get(4)?,
        params: row.get(5)?,
        status: row.get(6)?,
        file_size: row.get::<_, i64>(7)? as u64,
        progress: row.get(8)?,
        error_message: row.get(9)?,
        created_at: row.get::<_, String>(10)?.replace(' ', "T") + "Z",
    })
}
```

- [ ] **Step 4: 创建空的 engine.rs 骨架**

创建 `src-tauri/src/compress/engine.rs`：

```rust
use std::path::Path;
use tokio::process::Command;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[derive(Clone)]
pub struct CompressEngine {
    ffmpeg_bin: String,
}

impl CompressEngine {
    pub fn new() -> Self {
        let ffmpeg_bin = crate::media::ffmpeg::Ffmpeg::find_binary()
            .unwrap_or_else(|| "ffmpeg".into());
        Self { ffmpeg_bin }
    }

    pub fn is_available(&self) -> bool {
        let mut cmd = std::process::Command::new(&self.ffmpeg_bin);
        cmd.arg("-version");
        #[cfg(target_os = "windows")]
        cmd.creation_flags(0x08000000);
        cmd.output().is_ok()
    }

    pub async fn compress(
        &self,
        input: &Path,
        output: &Path,
        args: &[String],
    ) -> Result<(), String> {
        let mut cmd = Command::new(&self.ffmpeg_bin);
        #[cfg(target_os = "windows")]
        cmd.creation_flags(0x08000000);
        cmd.args(["-y", "-hide_banner"])
            .arg("-i").arg(input)
            .args(args)
            .arg(output);

        let output = cmd.output().await.map_err(|e| format!("ffmpeg exec: {e}"))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!(
                "ffmpeg failed (exit {:?}): {}",
                output.status.code(),
                stderr.lines().last().unwrap_or("").trim()
            ));
        }
        Ok(())
    }

    pub fn build_compress_args(params: &CompressParams) -> Vec<String> {
        let mut args = Vec::new();
        match params.mode.as_str() {
            "compress" => {
                let encoder = params.encoder.as_deref().unwrap_or("libx264");
                let crf = params.crf.unwrap_or(23);
                let preset = params.preset.as_deref().unwrap_or("medium");
                args.extend(["-c:v".into(), encoder.into()]);
                args.extend(["-crf".into(), crf.to_string()]);
                args.extend(["-preset".into(), preset.into()]);
                if let Some(ref res) = params.resolution {
                    match res.as_str() {
                        "720p" => args.extend(["-vf".into(), "scale=-2:720".into()]),
                        "480p" => args.extend(["-vf".into(), "scale=-2:480".into()]),
                        _ => {}
                    }
                }
                if let Some(fps) = params.fps {
                    args.extend(["-r".into(), fps.to_string()]);
                }
                args.extend(["-c:a".into(), "aac".into(), "-b:a".into(), "128k".into()]);
            }
            "convert" => {
                let encoder = params.encoder.as_deref().unwrap_or("copy");
                args.extend(["-c:v".into(), encoder.into()]);
                args.extend(["-c:a".into(), "copy".into()]);
            }
            "extract_audio" => {
                args.extend(["-vn".into()]);
                let codec = params.audio_codec.as_deref().unwrap_or("libmp3lame");
                args.extend(["-c:a".into(), codec.into()]);
                if let Some(ref bitrate) = params.audio_bitrate {
                    args.extend(["-b:a".into(), bitrate.into()]);
                }
                if let Some(sr) = params.audio_sample_rate {
                    args.extend(["-ar".into(), sr.to_string()]);
                }
            }
            _ => {}
        }
        args
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CompressParams {
    pub mode: String,
    pub encoder: Option<String>,
    pub crf: Option<u32>,
    pub preset: Option<String>,
    pub resolution: Option<String>,
    pub fps: Option<u32>,
    pub audio_codec: Option<String>,
    pub audio_bitrate: Option<String>,
    pub audio_sample_rate: Option<u32>,
}
```

- [ ] **Step 5: 创建空的 commands.rs 骨架**

创建 `src-tauri/src/compress/commands.rs`：

```rust
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager};
use crate::utils::mutex::SafeLock;
use super::engine::{CompressEngine, CompressParams};
use super::store::{CompressStore, CompressTaskRow};

#[derive(Clone)]
pub(crate) struct CompressState {
    pub store: Arc<Mutex<CompressStore>>,
    pub engine: CompressEngine,
    pub running: Arc<Mutex<Vec<i64>>>,
}

impl CompressState {
    pub fn new(store: CompressStore, engine: CompressEngine) -> Self {
        Self {
            store: Arc::new(Mutex::new(store)),
            engine,
            running: Arc::new(Mutex::new(Vec::new())),
        }
    }
}

#[tauri::command]
pub fn open_compress_window(app: AppHandle) -> Result<(), String> {
    use tauri::Manager;
    if let Some(window) = app.get_webview_window("compress") {
        let _ = window.show();
        let _ = window.set_focus();
        return Ok(());
    }

    let _window = tauri::WebviewWindowBuilder::new(
        &app,
        "compress",
        tauri::WebviewUrl::App("index.html".into()),
    )
    .title("Koru 压缩")
    .inner_size(900.0, 600.0)
    .min_inner_size(700.0, 400.0)
    .resizable(true)
    .center()
    .build()
    .map_err(|e| format!("open compress window: {e}"))?;

    Ok(())
}

#[tauri::command]
pub fn add_compress_tasks(
    app: AppHandle,
    files: Vec<String>,
    preset: String,
    params: CompressParams,
) -> Result<Vec<i64>, String> {
    let state = app.state::<CompressState>();
    let store = state.store.safe_lock();
    let mut ids = Vec::new();

    for file in files {
        let input = PathBuf::from(&file);
        if !input.exists() {
            continue;
        }
        let file_name = input.file_name().unwrap_or_default().to_string_lossy().to_string();
        let stem = input.file_stem().unwrap_or_default().to_string_lossy();
        let ext = match params.mode.as_str() {
            "extract_audio" => match params.audio_codec.as_deref() {
                Some("libmp3lame") => "mp3",
                Some("aac") => "aac",
                Some("flac") => "flac",
                _ => "mp3",
            },
            _ => input.extension().unwrap_or_default().to_string_lossy().to_string(),
        };
        let output_dir = input.parent().unwrap_or(&input).join("Compressed");
        std::fs::create_dir_all(&output_dir).ok();
        let output_path = output_dir.join(format!("{stem}_compressed.{ext}"));
        let file_size = std::fs::metadata(&input).map(|m| m.len()).unwrap_or(0);

        let params_json = serde_json::to_string(&params).ok();
        let id = store.insert_task(
            &input.to_string_lossy(),
            &output_path.to_string_lossy(),
            &file_name,
            Some(&preset),
            params_json.as_deref(),
            file_size,
        )?;
        ids.push(id);
    }

    Ok(ids)
}

#[tauri::command]
pub async fn start_compress(app: AppHandle, task_ids: Vec<i64>) -> Result<(), String> {
    let state = app.state::<CompressState>();
    {
        let mut running = state.running.safe_lock();
        for id in &task_ids {
            if !running.contains(id) {
                running.push(*id);
            }
        }
    }

    for task_id in task_ids {
        let app = app.clone();
        let state_inner = app.state::<CompressState>().inner().clone();
        tauri::async_runtime::spawn(async move {
            process_task(app, state_inner, task_id).await;
        });
    }
    Ok(())
}

async fn process_task(app: AppHandle, state: CompressState, task_id: i64) {
    let (input_path, output_path, params_json) = {
        let store = state.store.safe_lock();
        let tasks = store.list_tasks().unwrap_or_default();
        match tasks.iter().find(|t| t.id == task_id) {
            Some(task) => (task.input_path.clone(), task.output_path.clone(), task.params.clone()),
            None => return,
        }
    };

    {
        let store = state.store.safe_lock();
        let _ = store.update_status(task_id, "processing", None);
    }

    let _ = app.emit("compress-progress", serde_json::json!({
        "task_id": task_id,
        "status": "processing",
        "progress": 0.0,
    }));

    let params: CompressParams = params_json
        .and_then(|j| serde_json::from_str(&j).ok())
        .unwrap_or(CompressParams {
            mode: "compress".into(),
            encoder: Some("libx264".into()),
            crf: Some(23),
            preset: Some("medium".into()),
            resolution: None,
            fps: None,
            audio_codec: None,
            audio_bitrate: None,
            audio_sample_rate: None,
        });

    let args = CompressEngine::build_compress_args(&params);
    let result = state.engine.compress(
        Path::new(&input_path),
        Path::new(&output_path),
        &args,
    ).await;

    {
        let store = state.store.safe_lock();
        match result {
            Ok(()) => {
                let _ = store.update_status(task_id, "done", None);
                let _ = app.emit("compress-progress", serde_json::json!({
                    "task_id": task_id,
                    "status": "done",
                    "progress": 1.0,
                }));
                // Auto-cleanup: delete completed task
                let _ = store.delete_task(task_id);
            }
            Err(e) => {
                let _ = store.update_status(task_id, "failed", Some(&e));
                let _ = app.emit("compress-progress", serde_json::json!({
                    "task_id": task_id,
                    "status": "failed",
                    "error": e,
                }));
                // Auto-cleanup: delete failed task
                let _ = store.delete_task(task_id);
            }
        }
    }

    {
        let mut running = state.running.safe_lock();
        running.retain(|id| *id != task_id);
    }
}

use std::path::Path;

#[tauri::command]
pub fn cancel_compress(app: AppHandle, task_id: i64) -> Result<(), String> {
    let state = app.state::<CompressState>();
    let store = state.store.safe_lock();
    store.delete_task(task_id)?;
    let mut running = state.running.safe_lock();
    running.retain(|id| *id != task_id);
    Ok(())
}

#[tauri::command]
pub fn list_compress_tasks(app: AppHandle) -> Result<Vec<CompressTaskRow>, String> {
    let state = app.state::<CompressState>();
    let store = state.store.safe_lock();
    store.list_tasks()
}

#[tauri::command]
pub fn cleanup_compress_tasks(app: AppHandle) -> Result<(), String> {
    let state = app.state::<CompressState>();
    let store = state.store.safe_lock();
    store.cleanup_all()
}
```

- [ ] **Step 6: 验证 Rust 编译通过**

```bash
cd src-tauri && cargo check
```

Expected: 编译通过，可能有 dead_code 警告（正常）

- [ ] **Step 7: Commit**

```bash
git add src-tauri/src/compress/
git commit -m "feat: add compress module structure (store, engine, commands)"
```

---

### Task 2: 注册 Tauri Commands 和 CompressState

**Files:**
- Modify: `src-tauri/src/lib.rs:660-699` (注册 commands + manage state)
- Modify: `src-tauri/src/lib.rs:700-738` (setup 中初始化 CompressState)

- [ ] **Step 1: 在 lib.rs 中添加 imports**

在 `src-tauri/src/lib.rs` 顶部（`mod compress;` 之后）添加：

```rust
use crate::compress::commands::{CompressState, open_compress_window, add_compress_tasks, start_compress, cancel_compress, list_compress_tasks, cleanup_compress_tasks};
use crate::compress::engine::CompressEngine;
use crate::compress::store::CompressStore;
```

- [ ] **Step 2: 在 AppState::new 之后初始化 CompressState**

在 `lib.rs` 第 658 行（`let window_event_state = app_state.clone();` 之后）添加：

```rust
    let compress_db_path = dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Koru")
        .join("compress.db");
    std::fs::create_dir_all(compress_db_path.parent().unwrap()).ok();
    let compress_store = CompressStore::open(&compress_db_path).expect("failed to init compress store");
    let compress_engine = CompressEngine::new();
    let compress_state = CompressState::new(compress_store, compress_engine);
```

- [ ] **Step 3: 注册到 invoke_handler**

在 `lib.rs` 第 669-699 行的 `generate_handler!` 宏中添加：

```rust
            open_compress_window,
            add_compress_tasks,
            start_compress,
            cancel_compress,
            list_compress_tasks,
            cleanup_compress_tasks,
```

- [ ] **Step 4: 注册 CompressState**

在 `lib.rs` 第 668 行 `.manage(app_state)` 之后添加：

```rust
        .manage(compress_state)
```

- [ ] **Step 5: 在 setup 中检查 ffmpeg 可用性**

在 `lib.rs` setup 闭包中（`tauri::async_runtime::spawn` 之前）添加：

```rust
            // Check ffmpeg availability for compress feature
            let cs = app.handle().state::<CompressState>();
            if !cs.engine.is_available() {
                eprintln!("[Koru] ffmpeg not found, compress feature will be disabled");
            }
```

- [ ] **Step 6: 在 on_window_event 中处理 compress 窗口关闭**

在 `lib.rs` 的 `on_window_event` 闭包中，`CloseRequested` 分支添加 compress 窗口处理：

```rust
                    } else if label == "compress" {
                        // Cleanup compress tasks on window close
                        if let Some(state) = window_event_state.app_handle.safe_lock().as_ref() {
                            // tasks auto-cleanup on done/failed, no extra action needed
                        }
```

注意：实际上不需要特殊处理，因为任务完成/失败后已经自动清理了。

- [ ] **Step 7: 添加 dirs 依赖（如果尚未添加）**

检查 `src-tauri/Cargo.toml` 中是否已有 `dirs` 依赖。如果没有：

```toml
dirs = "5"
```

- [ ] **Step 8: 验证编译**

```bash
cd src-tauri && cargo check
```

- [ ] **Step 9: Commit**

```bash
git add src-tauri/src/lib.rs src-tauri/Cargo.toml src-tauri/Cargo.lock
git commit -m "feat: register compress commands and state in Tauri"
```

---

### Task 3: 添加压缩窗口路由和 App.vue 处理

**Files:**
- Modify: `src/App.vue:15-24` (添加 compress 窗口模式判断)

- [ ] **Step 1: 在 App.vue 中添加 compress 窗口模式**

在 `src/App.vue` 的 `windowMode` computed 中添加 compress 判断：

```typescript
const windowMode = computed(() => {
  const label = currentLabel
  if (label.startsWith('download-request-')) return 'request'
  if (label.startsWith('download-progress-')) return 'progress'
  if (label.startsWith('download-complete-')) return 'complete'
  if (label === 'compress') return 'compress'
  return 'main'
})
```

- [ ] **Step 2: 导入 CompressWindow 组件**

在 `src/App.vue` 的 script 中添加：

```typescript
import CompressWindow from './components/CompressWindow.vue'
```

- [ ] **Step 3: 在 template 中添加 compress 窗口渲染**

在 `src/App.vue` 的 template 中，在 `<DownloadCompleteWindow>` 之后、`<template v-else>` 之前添加：

```html
  <CompressWindow v-else-if="windowMode === 'compress'" />
```

- [ ] **Step 4: 验证前端编译**

```bash
npx vue-tsc --noEmit
```

- [ ] **Step 5: Commit**

```bash
git add src/App.vue
git commit -m "feat: add compress window route in App.vue"
```

---

### Task 4: 创建 CompressWindow 主组件

**Files:**
- Create: `src/components/CompressWindow.vue`

- [ ] **Step 1: 创建 CompressWindow.vue**

创建 `src/components/CompressWindow.vue`：

```vue
<script setup lang="ts">
import { ref, onMounted, onBeforeUnmount } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { open } from '@tauri-apps/plugin-dialog'
import CompressParams from './CompressParams.vue'
import CompressFileList from './CompressFileList.vue'

interface CompressTask {
  id: number
  input_path: string
  output_path: string
  filename: string
  preset: string | null
  params: string | null
  status: string
  file_size: number
  progress: number
  error_message: string | null
  created_at: string
}

interface CompressParamsData {
  mode: string
  encoder: string | null
  crf: number | null
  preset: string | null
  resolution: string | null
  fps: number | null
  audio_codec: string | null
  audio_bitrate: string | null
  audio_sample_rate: number | null
}

const tasks = ref<CompressTask[]>([])
const selectedPreset = ref('balanced')
const showAdvanced = ref(false)
const params = ref<CompressParamsData>({
  mode: 'compress',
  encoder: 'libx264',
  crf: 23,
  preset: 'medium',
  resolution: null,
  fps: null,
  audio_codec: 'libmp3lame',
  audio_bitrate: '192k',
  audio_sample_rate: null,
})
const processing = ref(false)
let unlisten: (() => void) | null = null

onMounted(async () => {
  await loadTasks()
  unlisten = await listen('compress-progress', (event) => {
    const payload = event.payload as { task_id: number; status: string; progress?: number; error?: string }
    const task = tasks.value.find(t => t.id === payload.task_id)
    if (task) {
      task.status = payload.status
      if (payload.progress !== undefined) task.progress = payload.progress
      if (payload.error) task.error_message = payload.error
    }
    // Remove completed/failed tasks after a delay
    if (payload.status === 'done' || payload.status === 'failed') {
      setTimeout(() => {
        tasks.value = tasks.value.filter(t => t.id !== payload.task_id)
      }, 1500)
    }
    updateProcessingState()
  })
})

onBeforeUnmount(() => {
  unlisten?.()
  invoke('cleanup_compress_tasks')
})

async function loadTasks() {
  try {
    tasks.value = await invoke<CompressTask[]>('list_compress_tasks')
  } catch {
    tasks.value = []
  }
}

function updateProcessingState() {
  processing.value = tasks.value.some(t => t.status === 'processing')
}

async function selectFiles() {
  const selected = await open({
    multiple: true,
    filters: [{
      name: '视频/音频',
      extensions: ['mp4', 'mkv', 'avi', 'mov', 'webm', 'flv', 'wmv', 'mp3', 'wav', 'flac', 'aac', 'm4a', 'ogg'],
    }],
  })
  if (!selected) return
  const files = Array.isArray(selected) ? selected : [selected]
  await addFiles(files)
}

async function selectFolder() {
  const selected = await open({ directory: true })
  if (!selected) return
  // Scan folder for media files
  const extensions = ['mp4', 'mkv', 'avi', 'mov', 'webm', 'flv', 'wmv', 'mp3', 'wav', 'flac', 'aac', 'm4a', 'ogg']
  const files: string[] = []
  // Note: Tauri dialog doesn't list folder contents, user selects files directly
  // This is a placeholder - in practice, folder selection would need a custom implementation
  // For now, use file selection with multiple: true
  await selectFiles()
}

async function addFiles(files: string[]) {
  if (files.length === 0) return
  try {
    const ids = await invoke<number[]>('add_compress_tasks', {
      files,
      preset: selectedPreset.value,
      params: params.value,
    })
    await loadTasks()
  } catch (e) {
    console.error('Failed to add tasks:', e)
  }
}

async function startAll() {
  const pendingIds = tasks.value.filter(t => t.status === 'pending').map(t => t.id)
  if (pendingIds.length === 0) return
  try {
    await invoke('start_compress', { taskIds: pendingIds })
    await loadTasks()
    updateProcessingState()
  } catch (e) {
    console.error('Failed to start:', e)
  }
}

async function cancelTask(taskId: number) {
  try {
    await invoke('cancel_compress', { taskId })
    tasks.value = tasks.value.filter(t => t.id !== taskId)
  } catch (e) {
    console.error('Failed to cancel:', e)
  }
}

function formatBytes(bytes: number): string {
  if (bytes === 0) return '0 B'
  const k = 1024
  const sizes = ['B', 'KB', 'MB', 'GB']
  const i = Math.floor(Math.log(bytes) / Math.log(k))
  return parseFloat((bytes / Math.pow(k, i)).toFixed(1)) + ' ' + sizes[i]
}

function onParamsChange(newParams: CompressParamsData) {
  params.value = newParams
}
</script>

<template>
  <div class="compress-window">
    <header class="compress-toolbar">
      <button class="btn btn-primary" @click="selectFiles">选择文件</button>
      <div class="toolbar-spacer" />
      <button class="btn btn-success" @click="startAll" :disabled="processing || tasks.filter(t => t.status === 'pending').length === 0">
        开始全部
      </button>
    </header>

    <CompressParams
      :preset="selectedPreset"
      :params="params"
      :show-advanced="showAdvanced"
      @update:preset="selectedPreset = $event"
      @update:params="onParamsChange"
      @update:show-advanced="showAdvanced = $event"
    />

    <CompressFileList
      :tasks="tasks"
      @cancel="cancelTask"
    />

    <footer class="compress-status">
      <span v-if="processing">处理中 {{ tasks.filter(t => t.status === 'processing').length }}/{{ tasks.length }}</span>
      <span v-else>{{ tasks.length }} 个文件</span>
    </footer>
  </div>
</template>

<style scoped>
.compress-window {
  display: flex;
  flex-direction: column;
  height: 100vh;
  background: #1a1a2e;
  color: #e0e0e0;
  font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif;
}

.compress-toolbar {
  display: flex;
  align-items: center;
  padding: 12px 16px;
  gap: 8px;
  border-bottom: 1px solid #2a2a4a;
}

.toolbar-spacer { flex: 1; }

.btn {
  padding: 8px 16px;
  border: none;
  border-radius: 6px;
  cursor: pointer;
  font-size: 13px;
  font-weight: 500;
  transition: all 0.2s;
}

.btn-primary {
  background: #3b82f6;
  color: white;
}
.btn-primary:hover { background: #2563eb; }

.btn-success {
  background: #10b981;
  color: white;
}
.btn-success:hover { background: #059669; }
.btn-success:disabled {
  background: #374151;
  color: #6b7280;
  cursor: not-allowed;
}

.compress-status {
  padding: 8px 16px;
  border-top: 1px solid #2a2a4a;
  font-size: 12px;
  color: #9ca3af;
}
</style>
```

- [ ] **Step 2: 验证编译**

```bash
npx vue-tsc --noEmit
```

- [ ] **Step 3: Commit**

```bash
git add src/components/CompressWindow.vue
git commit -m "feat: add CompressWindow main component"
```

---

### Task 5: 创建 CompressParams 参数面板组件

**Files:**
- Create: `src/components/CompressParams.vue`

- [ ] **Step 1: 创建 CompressParams.vue**

创建 `src/components/CompressParams.vue`：

```vue
<script setup lang="ts">
import { computed } from 'vue'

interface Props {
  preset: string
  params: {
    mode: string
    encoder: string | null
    crf: number | null
    preset: string | null
    resolution: string | null
    fps: number | null
    audio_codec: string | null
    audio_bitrate: string | null
    audio_sample_rate: number | null
  }
  showAdvanced: boolean
}

const props = defineProps<Props>()
const emit = defineEmits<{
  'update:preset': [value: string]
  'update:params': [value: Props['params']]
  'update:showAdvanced': [value: boolean]
}>()

const presets = [
  { value: 'fast', label: '快速压缩', desc: '速度优先' },
  { value: 'balanced', label: '均衡压缩', desc: '质量与速度平衡' },
  { value: 'quality', label: '高质量', desc: '质量优先' },
  { value: 'small', label: '最小体积', desc: '体积最小' },
  { value: 'convert', label: '格式转换', desc: 'MKV→MP4 等' },
  { value: 'audio', label: '提取音频', desc: '从视频提取音频' },
]

function applyPreset(presetName: string) {
  emit('update:preset', presetName)
  const newParams = { ...props.params }

  switch (presetName) {
    case 'fast':
      newParams.mode = 'compress'
      newParams.encoder = 'libx264'
      newParams.crf = 28
      newParams.preset = 'ultrafast'
      break
    case 'balanced':
      newParams.mode = 'compress'
      newParams.encoder = 'libx264'
      newParams.crf = 23
      newParams.preset = 'medium'
      break
    case 'quality':
      newParams.mode = 'compress'
      newParams.encoder = 'libx265'
      newParams.crf = 20
      newParams.preset = 'slow'
      break
    case 'small':
      newParams.mode = 'compress'
      newParams.encoder = 'libx265'
      newParams.crf = 28
      newParams.preset = 'medium'
      break
    case 'convert':
      newParams.mode = 'convert'
      newParams.encoder = 'copy'
      break
    case 'audio':
      newParams.mode = 'extract_audio'
      newParams.audio_codec = 'libmp3lame'
      newParams.audio_bitrate = '192k'
      break
  }
  emit('update:params', newParams)
}

function updateParam(key: string, value: unknown) {
  const newParams = { ...props.params, [key]: value }
  emit('update:params', newParams)
}
</script>

<template>
  <div class="params-panel">
    <div class="params-row">
      <label>预设:</label>
      <select :value="preset" @change="applyPreset(($event.target as HTMLSelectElement).value)">
        <option v-for="p in presets" :key="p.value" :value="p.value">
          {{ p.label }} - {{ p.desc }}
        </option>
      </select>
    </div>

    <div class="params-row" v-if="params.mode === 'compress'">
      <label>编码器:</label>
      <select :value="params.encoder" @change="updateParam('encoder', ($event.target as HTMLSelectElement).value)">
        <option value="libx264">H.264</option>
        <option value="libx265">H.265</option>
      </select>

      <label>CRF:</label>
      <input type="range" :value="params.crf ?? 23" min="0" max="51" @input="updateParam('crf', Number(($event.target as HTMLInputElement).value))" />
      <span class="crf-value">{{ params.crf ?? 23 }}</span>

      <label>分辨率:</label>
      <select :value="params.resolution ?? 'original'" @change="updateParam('resolution', ($event.target as HTMLSelectElement).value === 'original' ? null : ($event.target as HTMLSelectElement).value)">
        <option value="original">原始</option>
        <option value="720p">720p</option>
        <option value="480p">480p</option>
      </select>
    </div>

    <div class="params-row" v-if="params.mode === 'extract_audio'">
      <label>音频格式:</label>
      <select :value="params.audio_codec" @change="updateParam('audio_codec', ($event.target as HTMLSelectElement).value)">
        <option value="libmp3lame">MP3</option>
        <option value="aac">AAC</option>
        <option value="flac">FLAC</option>
      </select>

      <label>码率:</label>
      <select :value="params.audio_bitrate" @change="updateParam('audio_bitrate', ($event.target as HTMLSelectElement).value)">
        <option value="128k">128k</option>
        <option value="192k">192k</option>
        <option value="256k">256k</option>
        <option value="320k">320k</option>
      </select>
    </div>

    <button class="toggle-advanced" @click="emit('update:showAdvanced', !showAdvanced)">
      {{ showAdvanced ? '收起高级选项' : '展开高级选项' }}
    </button>

    <div class="advanced-panel" v-if="showAdvanced">
      <div class="params-row" v-if="params.mode === 'compress'">
        <label>预设档:</label>
        <select :value="params.preset" @change="updateParam('preset', ($event.target as HTMLSelectElement).value)">
          <option value="ultrafast">ultrafast</option>
          <option value="superfast">superfast</option>
          <option value="veryfast">veryfast</option>
          <option value="faster">faster</option>
          <option value="fast">fast</option>
          <option value="medium">medium</option>
          <option value="slow">slow</option>
          <option value="slower">slower</option>
          <option value="veryslow">veryslow</option>
        </select>

        <label>帧率:</label>
        <input type="number" :value="params.fps ?? ''" placeholder="不限" min="1" max="120" @input="updateParam('fps', ($event.target as HTMLInputElement).value ? Number(($event.target as HTMLInputElement).value) : null)" style="width: 80px" />
      </div>

      <div class="params-row" v-if="params.mode === 'extract_audio'">
        <label>采样率:</label>
        <select :value="params.audio_sample_rate ?? 'original'" @change="updateParam('audio_sample_rate', ($event.target as HTMLSelectElement).value === 'original' ? null : Number(($event.target as HTMLSelectElement).value))">
          <option value="original">原始</option>
          <option value="44100">44100 Hz</option>
          <option value="48000">48000 Hz</option>
        </select>
      </div>
    </div>
  </div>
</template>

<style scoped>
.params-panel {
  padding: 12px 16px;
  border-bottom: 1px solid #2a2a4a;
  background: #16162a;
}

.params-row {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 8px;
  flex-wrap: wrap;
}

.params-row label {
  font-size: 12px;
  color: #9ca3af;
  white-space: nowrap;
}

.params-row select,
.params-row input {
  padding: 4px 8px;
  border: 1px solid #374151;
  border-radius: 4px;
  background: #1f1f3a;
  color: #e0e0e0;
  font-size: 12px;
}

.params-row input[type="range"] {
  width: 100px;
  padding: 0;
}

.crf-value {
  font-size: 12px;
  color: #3b82f6;
  min-width: 24px;
}

.toggle-advanced {
  background: none;
  border: none;
  color: #6b7280;
  font-size: 12px;
  cursor: pointer;
  padding: 4px 0;
}
.toggle-advanced:hover { color: #9ca3af; }

.advanced-panel {
  margin-top: 8px;
  padding-top: 8px;
  border-top: 1px solid #2a2a4a;
}
</style>
```

- [ ] **Step 2: 验证编译**

```bash
npx vue-tsc --noEmit
```

- [ ] **Step 3: Commit**

```bash
git add src/components/CompressParams.vue
git commit -m "feat: add CompressParams panel component"
```

---

### Task 6: 创建 CompressFileList 文件列表组件

**Files:**
- Create: `src/components/CompressFileList.vue`

- [ ] **Step 1: 创建 CompressFileList.vue**

创建 `src/components/CompressFileList.vue`：

```vue
<script setup lang="ts">
interface CompressTask {
  id: number
  input_path: string
  output_path: string
  filename: string
  preset: string | null
  params: string | null
  status: string
  file_size: number
  progress: number
  error_message: string | null
  created_at: string
}

defineProps<{ tasks: CompressTask[] }>()
const emit = defineEmits<{ cancel: [id: number] }>()

function formatBytes(bytes: number): string {
  if (bytes === 0) return '0 B'
  const k = 1024
  const sizes = ['B', 'KB', 'MB', 'GB']
  const i = Math.floor(Math.log(bytes) / Math.log(k))
  return parseFloat((bytes / Math.pow(k, i)).toFixed(1)) + ' ' + sizes[i]
}

function statusIcon(status: string): string {
  switch (status) {
    case 'done': return '✓'
    case 'failed': return '✗'
    case 'processing': return '◉'
    default: return '○'
  }
}

function statusClass(status: string): string {
  return `status-${status}`
}
</script>

<template>
  <div class="file-list">
    <div v-if="tasks.length === 0" class="empty-state">
      拖拽文件到此处，或点击"选择文件"
    </div>
    <div v-for="task in tasks" :key="task.id" class="file-row" :class="statusClass(task.status)">
      <span class="status-icon" :class="statusClass(task.status)">{{ statusIcon(task.status) }}</span>
      <div class="file-info">
        <span class="filename">{{ task.filename }}</span>
        <span class="filesize">{{ formatBytes(task.file_size) }}</span>
      </div>
      <div class="progress-bar" v-if="task.status === 'processing'">
        <div class="progress-fill" :style="{ width: (task.progress * 100) + '%' }"></div>
      </div>
      <span class="progress-text" v-if="task.status === 'processing'">{{ Math.round(task.progress * 100) }}%</span>
      <span class="error-text" v-if="task.status === 'failed'">{{ task.error_message }}</span>
      <button class="cancel-btn" v-if="task.status === 'pending' || task.status === 'processing'" @click="emit('cancel', task.id)">✕</button>
    </div>
  </div>
</template>

<style scoped>
.file-list {
  flex: 1;
  overflow-y: auto;
  padding: 8px 16px;
}

.empty-state {
  display: flex;
  align-items: center;
  justify-content: center;
  height: 200px;
  color: #6b7280;
  font-size: 14px;
}

.file-row {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 10px 12px;
  border-radius: 6px;
  margin-bottom: 4px;
  transition: background 0.2s;
}
.file-row:hover { background: #1f1f3a; }

.status-icon {
  font-size: 14px;
  width: 20px;
  text-align: center;
}
.status-icon.status-pending { color: #6b7280; }
.status-icon.status-processing { color: #3b82f6; animation: pulse 1s infinite; }
.status-icon.status-done { color: #10b981; }
.status-icon.status-failed { color: #ef4444; }

@keyframes pulse {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.5; }
}

.file-info {
  flex: 1;
  min-width: 0;
}

.filename {
  display: block;
  font-size: 13px;
  color: #e0e0e0;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.filesize {
  font-size: 11px;
  color: #6b7280;
}

.progress-bar {
  width: 120px;
  height: 4px;
  background: #374151;
  border-radius: 2px;
  overflow: hidden;
}

.progress-fill {
  height: 100%;
  background: #3b82f6;
  transition: width 0.3s;
}

.progress-text {
  font-size: 12px;
  color: #3b82f6;
  min-width: 40px;
  text-align: right;
}

.error-text {
  font-size: 11px;
  color: #ef4444;
  max-width: 200px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.cancel-btn {
  background: none;
  border: none;
  color: #6b7280;
  cursor: pointer;
  font-size: 14px;
  padding: 4px;
  border-radius: 4px;
}
.cancel-btn:hover { color: #ef4444; background: rgba(239, 68, 68, 0.1); }
</style>
```

- [ ] **Step 2: 验证编译**

```bash
npx vue-tsc --noEmit
```

- [ ] **Step 3: Commit**

```bash
git add src/components/CompressFileList.vue
git commit -m "feat: add CompressFileList component"
```

---

### Task 7: 在主界面工具栏添加压缩按钮

**Files:**
- Modify: `src/components/ToolBar.vue` (添加压缩按钮)

- [ ] **Step 1: 在 ToolBar.vue 中添加压缩按钮**

在 `src/components/ToolBar.vue` 的 template 中（工具栏按钮区域），添加：

```typescript
async function openCompress() {
  try {
    await invoke('open_compress_window')
  } catch (e) {
    console.error('Failed to open compress window:', e)
  }
}
```

在 template 中添加按钮（在现有按钮旁边）：

```html
<button class="tool-btn" @click="openCompress" title="视频压缩">
  <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2">
    <rect x="2" y="2" width="20" height="20" rx="2" ry="2"/>
    <path d="M7 2v20M17 2v20M2 12h20M2 7h5M2 17h5M17 7h5M17 17h5"/>
  </svg>
  压缩
</button>
```

- [ ] **Step 2: 验证编译**

```bash
npx vue-tsc --noEmit
```

- [ ] **Step 3: Commit**

```bash
git add src/components/ToolBar.vue
git commit -m "feat: add compress button to toolbar"
```

---

### Task 8: 端到端测试

**Files:**
- Test: 手动测试完整流程

- [ ] **Step 1: 启动开发模式**

```bash
pnpm tauri dev
```

- [ ] **Step 2: 测试流程**

1. 点击工具栏"压缩"按钮 → 压缩窗口应打开
2. 点击"选择文件" → 选择一个视频文件
3. 选择预设（如"快速压缩"）→ 参数应自动更新
4. 点击"开始全部" → 进度条应开始移动
5. 完成后 → 任务应自动从列表消失
6. 关闭窗口 → 重新打开应无残留任务

- [ ] **Step 3: 修复发现的问题**

根据测试结果修复 bug。

- [ ] **Step 4: 最终 Commit**

```bash
git add -A
git commit -m "feat: video compression feature complete"
```

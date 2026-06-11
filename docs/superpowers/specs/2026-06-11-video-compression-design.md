# 视频压缩功能设计

## 概述

为 Koru 添加独立的视频压缩功能，支持本地文件压缩、格式转换和音频提取。作为完全独立的子系统，不与现有下载业务耦合。

## 需求

- **本地文件压缩**：用户导入本地视频/音频文件进行压缩，不绑定下载流程
- **全面能力**：体积压缩（降低码率/分辨率）+ 格式转换（容器/编码器）+ 音频提取
- **混合模式**：提供预设模板（快速/均衡/高质量/最小体积）+ 高级参数展开
- **独立窗口**：从主界面工具栏打开独立 Tauri 窗口
- **批量处理**：支持一次选择多个文件排队处理
- **临时存储**：使用独立 SQLite 数据库，任务完成后自动删除

## 架构

### 独立子系统

压缩模块是完全独立的子系统，只共享：
- `ffmpeg/ffmpeg.exe` 二进制
- Tauri 窗口框架
- 应用数据目录（`%APPDATA%/Koru/`）

不复用现有的 `AppState`、`TaskStore`、下载逻辑或前端组件。

### 数据流

```
用户选择文件 → 设置参数 → 添加到 compress_tasks 表
                              ↓
                    Rust 后端逐个执行 ffmpeg
                              ↓
                    通过 Tauri event 推送进度
                              ↓
                    前端实时更新进度条
                              ↓
                    完成/失败后自动从 DB 删除
```

## 数据层

### 独立 SQLite 数据库

路径：`%APPDATA%/Koru/compress.db`

```sql
CREATE TABLE compress_tasks (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    input_path TEXT NOT NULL,
    output_path TEXT NOT NULL,
    filename TEXT NOT NULL,
    preset TEXT,           -- 预设名称 (fast/balanced/quality/small/custom)
    params TEXT,           -- JSON: 编码参数
    status TEXT NOT NULL DEFAULT 'pending',  -- pending / processing / done / failed
    file_size INTEGER DEFAULT 0,
    progress REAL DEFAULT 0,
    error_message TEXT,
    created_at TEXT DEFAULT (datetime('now'))
);
```

### 清理策略

任务状态变为 `done` 或 `failed` 后立即从 `compress_tasks` 表中删除，不保留历史。关闭压缩窗口时调用 `cleanup_compress_tasks` 清理所有残留任务。

### Rust 模块

```
src-tauri/src/compress/
  mod.rs          # 模块入口
  store.rs        # SQLite CRUD（独立 compress.db）
  engine.rs       # ffmpeg 调用 + 进度解析
  commands.rs     # Tauri command 定义
```

## 压缩引擎

### 操作模式

#### 模式一：体积压缩

| 预设 | 编码器 | CRF | 预设档 | 说明 |
|------|--------|-----|--------|------|
| fast | libx264 | 28 | ultrafast | 最快速度，体积中等 |
| balanced | libx264 | 23 | medium | 均衡质量与速度（默认） |
| quality | libx265 | 20 | slow | 高质量，体积小 |
| small | libx265 | 28 | medium | 最小体积，质量一般 |

高级参数可调整：CRF 值（0-51）、编码器（x264/x265）、预设档（ultrafast~veryslow）、分辨率缩放（原始/720p/480p）、帧率限制。

#### 模式二：格式转换

- 容器转换：mkv → mp4, avi → mp4, webm → mp4 等
- 编码器选择：copy（直接封装，不重编码）或 re-encode
- 字幕处理：嵌入/剥离字幕流

#### 模式三：音频提取

- 输出格式：mp3 (libmp3lame), aac, flac, wav
- 码率选项：128k / 192k / 256k / 320k
- 采样率：原始 / 44100 / 48000

### 进度解析

通过 `tokio::spawn` 异步执行 ffmpeg，解析 stderr 中的 `time=` 字段计算进度百分比：

```rust
// ffmpeg stderr 输出示例：
// frame= 1234 fps= 60 ... time=00:01:23.45 ...
```

通过 `app.emit("compress-progress", payload)` 实时推送到前端。

## Tauri Commands

```rust
#[tauri::command]
fn open_compress_window(app: AppHandle) -> Result<(), String>

#[tauri::command]
fn add_compress_tasks(
    app: AppHandle,
    files: Vec<String>,
    preset: String,
    params: CompressParams
) -> Result<Vec<i64>, String>

#[tauri::command]
fn start_compress(app: AppHandle, task_ids: Vec<i64>) -> Result<(), String>

#[tauri::command]
fn cancel_compress(app: AppHandle, task_id: i64) -> Result<(), String>

#[tauri::command]
fn list_compress_tasks(app: AppHandle) -> Result<Vec<CompressTaskRow>, String>

#[tauri::command]
fn cleanup_compress_tasks(app: AppHandle) -> Result<(), String>
```

### CompressParams 结构

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompressParams {
    pub mode: String,           // "compress" | "convert" | "extract_audio"
    pub encoder: Option<String>, // "libx264" | "libx265" | "copy"
    pub crf: Option<u32>,       // 0-51
    pub preset: Option<String>, // "ultrafast" ~ "veryslow"
    pub resolution: Option<String>, // "original" | "720p" | "480p"
    pub fps: Option<u32>,       // 帧率限制
    pub audio_codec: Option<String>, // "libmp3lame" | "aac" | "flac"
    pub audio_bitrate: Option<String>, // "128k" | "192k" | "256k" | "320k"
    pub audio_sample_rate: Option<u32>, // 44100 | 48000
}
```

## UI 设计

### 打开方式

主界面工具栏新增"压缩"按钮 → 调用 `open_compress_window` → 打开独立 Tauri 窗口（900x600）。

### 窗口布局

```
┌─────────────────────────────────────────────┐
│ [选择文件] [添加文件夹]        [开始全部] [清空] │
├─────────────────────────────────────────────┤
│ 预设: [快速压缩 v]  编码器: [H.264 v]       │
│ 码率: [CRF 23 ▾]   分辨率: [原始 ▾]         │
│ [展开高级选项]                                │
├─────────────────────────────────────────────┤
│ 文件名              大小      进度      操作  │
│ video1.mp4          2.1GB    [=====> ] 70%  ✕ │
│ video2.mkv          850MB    [       ] 0%   ✕ │
│ audio.mp3           12MB     [=======] 100% ✓│
├─────────────────────────────────────────────┤
│ 状态: 处理中 1/2 | 输出: D:\Compressed\      │
└─────────────────────────────────────────────┘
```

### 交互流程

1. **选择文件**：拖拽或点击选择文件（支持多选），或选择整个文件夹
2. **设置参数**：选择预设（快速/均衡/高质量/最小体积）或展开高级选项自定义
3. **选择输出目录**：默认为输入文件同目录下的 `Compressed` 子文件夹，可自定义
4. **开始处理**：点击"开始全部"批量处理，或单个任务的播放按钮单独开始
5. **实时进度**：通过 Tauri event 实时更新进度条和状态
6. **自动清理**：完成后状态变 ✓，任务自动从 DB 删除

### 高级选项

展开后显示：
- 编码器选择（H.264 / H.265 / copy）
- CRF 值滑块（0-51，默认 23）
- 预设档下拉（ultrafast ~ veryslow）
- 分辨率缩放下拉（原始 / 720p / 480p / 自定义）
- 帧率限制输入
- 音频编码器选择（MP3 / AAC / FLAC / WAV）
- 音频码率选择（128k / 192k / 256k / 320k）
- 音频采样率选择（原始 / 44100 / 48000）

## 前端文件结构

```
src/
  windows/
    compress.vue              # 压缩窗口主组件（独立入口）
  components/
    CompressFileList.vue      # 文件列表 + 进度显示
    CompressParams.vue        # 参数面板（预设 + 高级选项）
    CompressToolbar.vue       # 顶部工具栏（选择文件、开始、清空）
```

Vite 配置中添加 `compress.vue` 为独立入口，通过 `window.open()` 打开新窗口。

## Tauri 配置

```rust
// tauri.conf.json 窗口配置
{
  "label": "compress",
  "title": "Koru 压缩",
  "width": 900,
  "height": 600,
  "visible": false,
  "resizable": true,
  "center": true
}
```

## 错误处理

- **ffmpeg 不可用**：启动时检测 ffmpeg 是否存在，不存在则禁用压缩功能并提示用户
- **文件不存在**：添加任务时检查输入文件是否存在
- **编码失败**：捕获 ffmpeg stderr 输出，显示错误信息到任务行
- **磁盘空间不足**：ffmpeg 会自行报错，捕获后显示提示

## 测试策略

- **单元测试**：`store.rs` 的 CRUD 操作
- **集成测试**：完整压缩流程（选文件 → 设置参数 → 执行 → 验证输出）
- **手动测试**：各种视频格式、编码器、预设的组合测试

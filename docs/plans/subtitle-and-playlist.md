# 字幕下载 + 合辑下载实现方案

## 进度追踪

| 阶段 | 状态 | 备注 |
|------|------|------|
| Phase 1A: 数据模型 | ✅ done | SQLite + Rust + TS 类型 |
| Phase 1B: FFmpeg embed_subtitles | ✅ done | embed_subtitles 方法 |
| Phase 1C: subtitles.rs | ✅ done | 字幕下载/转换模块 |
| Phase 1D: yt-dlp 字幕参数 | ✅ done | --write-subs --embed-subs 等 |
| Phase 1E: Bilibili 字幕提取 | ✅ done | 引擎接入 + list_subtitles |
| Phase 1F: list_subtitles IPC | ✅ done | YouTube + Bilibili |
| Phase 1G: 扩展端字幕检测 | ✅ done | 4 个平台 + 数据流 |
| Phase 1H: 前端字幕 UI | ✅ done | DownloadInfoWindow 字幕选择 |
| Phase 2A: 合辑数据模型 | pending | |
| Phase 2B: playlist.rs | pending | 合辑检测/解析 |
| Phase 2C: 合辑 IPC 命令 | pending | |
| Phase 2D: 扩展端合辑检测 | pending | |
| Phase 2E: PlaylistSelectionWindow | pending | |
| Phase 2F: DownloadTable 分组显示 | pending | |

---

## 概述

分两个独立阶段实现：**Phase 1 字幕下载** 和 **Phase 2 合辑下载**。字幕可独立上线，合辑依赖字幕（合辑下载时可选择字幕）。

---

## Phase 1: 字幕下载

### 1.1 数据模型

**SQLite 新增列** (`src-tauri/src/task/store.rs`，使用现有 `ensure_column` 模式):

| 列名 | 类型 | 说明 |
|------|------|------|
| `subtitle_urls` | TEXT | JSON 数组，每项 `{lang, label, url, format}` |
| `subtitle_mode` | TEXT | `"none"` / `"standalone"` / `"embed"` / `"both"` |
| `subtitle_langs` | TEXT | JSON 数组，选中的语言代码 `["zh-Hans","en"]`，null = 全部 |

**Rust 类型** (`src-tauri/src/download/types.rs`):
```rust
pub struct SubtitleTrack {
    pub lang: String,      // "zh-Hans", "en"
    pub label: String,     // "中文（自动生成）"
    pub url: String,       // 下载 URL
    pub format: String,    // "srt" | "vtt" | "ass" | "json3" | "bilibili-json"
}
```

**前端 TaskRow** (`src/stores/download.ts`) 加三个可选字段:
```typescript
subtitle_urls?: string | null
subtitle_mode?: string | null
subtitle_langs?: string | null
```

**扩展 Candidate** (`extension/src/types.ts`) 加:
```typescript
subtitles?: SubtitleInfo[]
```

**PendingDownload / DownloadExtras / DownloadRequest** 均增加 `subtitle_urls`, `subtitle_mode`, `subtitle_langs` 三个字段。

### 1.2 后端：字幕下载引擎

**新模块 `src-tauri/src/download/subtitles.rs`**:
- `download_subtitles()` — 下载字幕文件到视频同目录（`video.en.srt`、`video.zh-Hans.srt`）
- `bilibili_json_to_srt()` — Bilibili JSON 字幕转 SRT（`{from, to, content}` → SRT 格式）
- `youtube_json3_to_srt()` — YouTube json3 转 SRT
- `vtt_to_srt()` — VTT 转 SRT

**FFmpeg 字幕嵌入** (`src-tauri/src/media/ffmpeg.rs`) 新增方法:
```rust
pub async fn embed_subtitles(&self, video: &Path, subtitle_files: &[PathBuf], output: &Path) -> Result<(), String>
```
命令: `ffmpeg -y -i video.mp4 -i sub1.srt -i sub2.srt -map 0:v -map 0:a -map 1 -map 2 -c:v copy -c:a copy -c:s mov_text output.mp4`

**引擎集成** (`src-tauri/src/download/engine.rs`) 在 `run_download_task` 下载完成后:
1. 解析 `subtitle_urls` + `subtitle_mode` + `subtitle_langs`
2. 调用 `download_subtitles()` 下载字幕文件
3. 若 mode 为 `embed` 或 `both`，调用 `ffmpeg.embed_subtitles()` 将字幕嵌入视频

### 1.3 yt-dlp 字幕集成

**`src-tauri/src/download/ytdlp.rs`** 修改 `download_youtube_with_yt_dlp`:

当 `subtitle_mode != "none"` 时追加参数:
```
--write-subs --write-auto-subs --sub-langs zh-Hans,en --sub-format srt/best --convert-subs srt
```
若 mode 为 embed/both，加 `--embed-subs`。

新增函数 `list_youtube_subtitles()`:
- 执行 `yt-dlp --list-subs --skip-download <url>`
- 解析输出表格，提取可用语言列表

### 1.4 Bilibili 字幕提取

**`src-tauri/src/download/platforms.rs`** 在 `download_bilibili_dash` 中:
- 解析 `__playinfo__.data.subtitle.subtitles[]`
- 每项: `{lan, lan_doc, subtitle_url}` → `SubtitleTrack`
- 下载后通过 `bilibili_json_to_srt()` 转为 SRT

### 1.5 扩展端字幕检测

**YouTube** (`extension/src/platforms/youtube-main.ts`):
```typescript
// 从 player.captions.playerCaptionsTracklistRenderer.captionTracks 提取
captions.map(track => ({
  lang: track.languageCode,
  label: track.name?.simpleText,
  url: track.baseUrl + '&fmt=vtt',
  format: 'vtt'
}))
```

**Bilibili** (`extension/src/platforms/bilibili-main.ts`):
```typescript
// 从 __playinfo__.data.subtitle.subtitles 提取
subs.map(s => ({
  lang: s.lan, label: s.lan_doc,
  url: s.subtitle_url, format: 'bilibili-json'
}))
```

**抖音** (`extension/src/platforms/douyin-main.ts`):
```typescript
// 从 aweme.caption_infos 或 video.caption_infos 提取
captions.map(c => ({ lang: c.lan, label: c.lan_doc, url: c.url, format: 'srt' }))
```

**小红书** (`extension/src/platforms/xiaohongshu-main.ts`):
- 检查 `subtitle` / `caption` 字段，若无则返回空数组

**Service Worker** (`extension/src/service.ts`): `DOWNLOAD_NOW` 时将 `subtitles` 序列化为 JSON 发给后端。

### 1.6 前端字幕 UI

**DownloadInfoWindow** 新增字幕选择区域:
- 复选框「下载字幕」
- 模式单选: 独立文件 / 嵌入视频 / 两者都要
- 可用语言列表（带复选框，默认全选）

**新 IPC 命令** `list_subtitles(url, platform)`:
- YouTube → 调用 `yt-dlp --list-subs`
- Bilibili → 获取页面解析 `__playinfo__`
- 其他 → 返回空列表

**DownloadProgressWindow** 新增字幕进度行（语言名 + 状态）。

### 1.7 新增 IPC 命令

| 命令 | 文件 | 用途 |
|------|------|------|
| `list_subtitles` | `lib.rs` | 下载前获取可用字幕列表 |

---

## Phase 2: 合辑下载

### 2.1 数据模型

**SQLite 新增列**:

| 列名 | 类型 | 说明 |
|------|------|------|
| `group_id` | TEXT | UUID，关联同一合辑的所有任务 |
| `group_index` | INTEGER | 在合辑中的位置（0-based） |

**新表 `playlist_groups`**:
```sql
CREATE TABLE IF NOT EXISTS playlist_groups (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    platform TEXT,
    source_url TEXT NOT NULL,
    total_count INTEGER DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);
```

**TaskRow / NewTask / TypeScript TaskRow** 均加 `group_id`, `group_index`。

### 2.2 后端：合辑引擎

**新模块 `src-tauri/src/download/playlist.rs`**:

```rust
pub struct PlaylistEntry {
    pub url: String,
    pub title: String,
    pub index: usize,
    pub platform: String,
}

pub struct PlaylistInfo {
    pub id: String,
    pub name: String,
    pub platform: String,
    pub source_url: String,
    pub entries: Vec<PlaylistEntry>,
}
```

核心函数:
- `is_playlist_url(url)` — 检测 URL 是否为合辑/播放列表
- `fetch_playlist_entries(url, platform, headers)` — 解析合辑获取视频列表

**各平台解析策略**:

| 平台 | URL 模式 | 解析方式 |
|------|----------|----------|
| YouTube | `youtube.com/playlist?list=` 或 watch URL 含 `&list=` | `yt-dlp --flat-playlist --dump-json` |
| Bilibili | `bilibili.com/medialist/`, `favlist/`, `space.*favlist` | Bilibili API: `/x/v3/fav/resource/list` |
| 抖音 | `douyin.com/user/` | API: `/aweme/v1/web/aweme/post/` |
| 小红书 | `xiaohongshu.com/collection/` | 页面解析 |

### 2.3 后端：合辑任务创建

**新 IPC 命令**:

| 命令 | 用途 |
|------|------|
| `is_playlist_url(url)` | 检测 URL 是否为合辑 |
| `fetch_playlist_info(url, platform)` | 获取合辑视频列表（不创建任务） |
| `create_playlist_tasks(playlist_info, save_path, selected_indices, start_immediately, subtitle_mode)` | 批量创建任务 |

`create_playlist_tasks` 流程:
1. 插入 `playlist_groups` 记录
2. 遍历 `selected_indices`，对每个视频调用 `create_download_task`，设置 `group_id` 和 `group_index`
3. 返回所有 task ID

### 2.4 扩展端合辑检测

**新文件 `extension/src/platforms/playlist-detection.ts`**:
- 检测 YouTube playlist URL（`/playlist`, `&list=`）
- 检测 Bilibili 收藏夹/合集（`/medialist/`, `/favlist/`, `/channel/collectiondetail`）
- 检测抖音用户主页（`/user/`）
- 检测小红书合集（`/collection/`）

**Service Worker** `DOWNLOAD_NOW` 处理: 若检测到合辑 URL，发送 `isPlaylist: true` 标记。

**API Server** `DownloadRequest` 增加 `is_playlist` 字段。当 `is_playlist == true` 时，打开合辑选择窗口而非普通下载窗口。

### 2.5 前端：合辑 UI

**新组件 `PlaylistSelectionWindow.vue`** (新 Tauri 窗口，标签前缀 `playlist-selection-`):
1. 加载时调用 `fetch_playlist_info` 获取视频列表
2. 可滚动列表：序号 + 标题 + 复选框（默认全选）
3. 「全选 / 全不选」切换
4. 统一的保存路径选择器
5. 统一的字幕选项（复用 Phase 1 字幕 UI）
6. 「开始下载」按钮 → `create_playlist_tasks`

**App.vue** 新增窗口模式 `playlist`，渲染 `PlaylistSelectionWindow`。

**AddDownloadDialog** 增强: URL 确认后先调用 `is_playlist_url` 检测，若是合辑则跳转到合辑选择窗口。

**DownloadTable** 分组显示:
- 按 `group_id` 分组，合辑任务显示为可折叠组
- 组头显示：合辑名称、整体进度（已完成/总数）、批量操作（暂停全部/恢复全部/删除全部）

**Download Store** 新增:
```typescript
const groupedTasks = computed(() => {
  // 按 group_id 分组，ungrouped 单独显示
})
```

### 2.6 新增 IPC 命令

| 命令 | 文件 | 用途 |
|------|------|------|
| `is_playlist_url` | `lib.rs` | 检测 URL 是否为合辑 |
| `fetch_playlist_info` | `lib.rs` | 获取合辑视频列表 |
| `create_playlist_tasks` | `lib.rs` | 批量创建合辑任务 |
| `get_playlist_group` | `lib.rs` | 获取合辑元数据 |

---

## 实现顺序

```
Phase 1A: 数据模型 (SQLite + Rust + TS 类型)  ← ✅ done
  ↓
Phase 1B: FFmpeg embed_subtitles  ← ✅ done
  ↓
Phase 1C: subtitles.rs (下载/转换)  ← ✅ done
  ├── Phase 1D: yt-dlp 字幕参数  ← ✅ done
  ├── Phase 1E: Bilibili 字幕提取  ← pending
  └── Phase 1F: list_subtitles IPC  ← ✅ done
  ↓
Phase 1G: 扩展端字幕检测 (4 个平台)  ← pending
  ↓
Phase 1H: 前端字幕 UI  ← pending
  ↓
Phase 2A: 合辑数据模型  ← pending
  ↓
Phase 2B: playlist.rs (检测/解析/创建)  ← pending
  ↓
Phase 2C: 合辑 IPC 命令  ← pending
  ↓
Phase 2D: 扩展端合辑检测  ← pending
  ↓
Phase 2E: PlaylistSelectionWindow  ← pending
  ↓
Phase 2F: DownloadTable 分组显示  ← pending
```

Phase 1 可独立上线，Phase 2 增量追加。

---

## 关键设计决策

1. **字幕信息存 JSON 列而非独立表** — 字幕元数据总是按任务整体读写，不单独查询，与 `request_headers` 模式一致
2. **合辑任务 = 独立任务 + group_id** — 每个视频独立下载/暂停/重试，合辑只是视觉分组，避免"任务套任务"复杂度
3. **YouTube 字幕/合辑复用 yt-dlp** — 不重新实现 YouTube 字幕获取和合辑枚举
4. **Bilibili/抖音/小红书字幕在扩展和后端双重提取** — 扩展端用于预览选择，后端用于下载时获取最新 URL
5. **无新提取器抽象** — 合辑解析沿用 `run_download_task` 的 if/else 分发模式

## 涉及的关键文件

| 文件 | 改动 |
|------|------|
| `src-tauri/src/task/store.rs` | 5 个新列 + 1 个新表 |
| `src-tauri/src/download/types.rs` | SubtitleTrack 结构体 |
| `src-tauri/src/download/engine.rs` | 下载后字幕处理步骤 |
| `src-tauri/src/download/subtitles.rs` | **新文件** — 字幕下载/转换 |
| `src-tauri/src/download/playlist.rs` | **新文件** — 合辑检测/解析 |
| `src-tauri/src/download/ytdlp.rs` | 字幕参数 + list-subs + 去掉 --no-playlist |
| `src-tauri/src/download/platforms.rs` | Bilibili 字幕提取 |
| `src-tauri/src/media/ffmpeg.rs` | embed_subtitles 方法 |
| `src-tauri/src/lib.rs` | 5 个新 IPC + 类型扩展 |
| `src-tauri/src/api/server.rs` | DownloadRequest 扩展 |
| `extension/src/types.ts` | SubtitleInfo 接口 |
| `extension/src/platforms/youtube-main.ts` | 字幕提取 |
| `extension/src/platforms/bilibili-main.ts` | 字幕提取 |
| `extension/src/platforms/douyin-main.ts` | 字幕提取 |
| `extension/src/platforms/xiaohongshu-main.ts` | 字幕提取 |
| `extension/src/service.ts` | 字幕/合辑数据传递 |
| `src/stores/download.ts` | TaskRow 扩展 + groupedTasks |
| `src/components/DownloadInfoWindow.vue` | 字幕选择 UI |
| `src/components/DownloadProgressWindow.vue` | 字幕进度 |
| `src/components/PlaylistSelectionWindow.vue` | **新组件** — 合辑选择 |
| `src/components/DownloadTable.vue` | 分组显示 |
| `src/App.vue` | 合辑窗口模式 |

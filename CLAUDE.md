# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

IDM 风格视频下载管理器，支持 YouTube / Bilibili / 抖音 / 小红书。技术栈：**Rust + Tauri 2.x + Vue 3 + Vite + Pinia + Chrome Extension MV3**。

- 包管理器：**pnpm**（不要使用 npm）
- ffmpeg 已捆绑在 `ffmpeg/ffmpeg.exe` + `ffmpeg/ffprobe.exe`

## Development Commands

| Task | Command |
|------|---------|
| Dev mode | `pnpm tauri dev` (from root) |
| Frontend only | `pnpm dev` |
| Production build | `cd src-tauri && cargo tauri build` |
| Rust tests | `cd src-tauri && cargo test` (23 tests) |
| Clippy | `cd src-tauri && cargo clippy` |
| Frontend typecheck | `npx vue-tsc --noEmit` |
| Extension build | `cd extension && pnpm build` |
| NMH build | `cd nmh && cargo build --release` |

## Project Structure

```
src-tauri/          # Rust 后端 (Tauri lib + main)
  src/
    download/       # 下载引擎 (engine/segment/merge/manager/types)
    extractor/      # 平台提取器 (youtube/bilibili/douyin/xiaohongshu/generic)
    task/           # SQLite 持久化 (store.rs)
    media/          # ffmpeg 封装 (HLS→MP4, 音视频合并, 分片拼接)
    api/            # 本地 HTTP API (axum)
    system/         # 系统托盘
    lib.rs          # Tauri 入口 + IPC 命令注册
    main.rs         # 启动入口 + 托盘 + HTTP 服务
src/                # Vue 3 前端
  components/       # ToolBar, CategoryTree, DownloadTable, DownloadRow, DetailPanel, StatusBar, AddDownloadDialog, OptionsDialog
  stores/           # Pinia download store
  App.vue           # 三分区布局: 分类树 / 下载列表 / 详情面板
  router.ts         # Vue Router (createMemoryHistory)
extension/          # Chrome 扩展 MV3
  src/
    detectors/      # 平台 URL/内容检测
    content.ts      # Content Script: 浮动下载按钮
    service.ts      # Service Worker: Native Messaging + HTTP API
    popup.ts/html   # 扩展弹出面板
nmh/                # Native Messaging Host (Rust 二进制)
ffmpeg/             # 捆绑的 ffmpeg.exe + ffprobe.exe
```

## Architecture — Communication Flow

```
Chrome Extension → Native Messaging Host (nmh) → HTTP API (axum) → Tauri Rust backend → SQLite
                    ↓
              Direct HTTP API call (fallback)
```

### IPC Commands (Tauri → Rust)

`fetch_file_info`, `list_tasks`, `create_task`, `delete_task`, `check_ffmpeg`

### Runtime Paths

- SQLite DB: `%APPDATA%/com.videotool.app/video-tool.db`
- HTTP API port: `%TEMP%/video-tool-port.txt` (written at startup)
- Tauri dev server: `http://localhost:1420`
- Close-to-tray: enabled (窗口关闭时隐藏，通过托盘菜单恢复)

## Extension Sync

Chrome 扩展修改后，需要同步到本地安装目录：
`C:\Users\51237\AppData\Local\VideoTool\Extension`

## Rust Gotchas

- **rusqlite 0.39**: `u64` has no `ToSql`/`FromSql`. Cast to `i64` for DB ops: `total_size as i64`, `row.get::<_, i64>(4)? as u64`
- **reqwest 0.13**: TLS feature is `"rustls"` (not `"rustls-tls"`)
- **ureq 3**: Use `.header()` not `.set()` for request headers
- **axum 0.8**: `Router::new().route()` API unchanged, but `into_make_service()` signature differs
- Public API modules (extractors, download engine, ffmpeg) use `#![allow(dead_code)]` — they're wired up later

## Frontend Gotchas

- **vue-router 5**: Uses `createMemoryHistory()` (not `createWebHistory`) — Tauri doesn't need browser history
- CSS variables in scoped `<style>` blocks may not resolve after Vue 3.5 upgrade. `AddDownloadDialog.vue` uses hardcoded values as workaround
- `@tauri-apps/api` v2 imports from `@tauri-apps/api/core` (not `@tauri-apps/api`)

## No CI / No Linter

No ESLint, Prettier, or GitHub Actions. VSCode settings in `.vscode/` configure Rust Analyzer + Volar.

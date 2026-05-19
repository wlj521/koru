# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

IDM 风格视频下载管理器，支持 YouTube / Bilibili / 抖音 / 小红书。技术栈：**Rust + Tauri 2.x + Vue 3 + Vite + Pinia + Chrome Extension MV3**。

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

## Architecture

### Three-Tier Structure

1. **Rust Backend (src-tauri/src/)** — Tauri desktop app + HTTP API server
2. **Vue 3 Frontend (src/)** — 7 UI components, Pinia store, Vue Router
3. **Chrome Extension (extension/)** — MV3 with content script, service worker, popup

### Rust Backend Modules

- **`download/`** — Download engine: `engine.rs` (HEAD + file info), `segment.rs` (range requests + retry), `merge.rs` (segment concatenation), `manager.rs` (scheduling), `types.rs` (data structures)
- **`extractor/`** — Platform extractors: `youtube.rs`, `bilibili.rs`, `douyin.rs`, `xiaohongshu.rs`, `generic.rs` — parse platform-specific HTML/API to extract video URLs
- **`task/`** — SQLite persistence via `store.rs` (CRUD for tasks, segments, settings)
- **`media/ffmpeg.rs`** — ffmpeg wrapper: HLS→MP4, audio/video merge, segment concat
- **`api/server.rs`** — Local HTTP API (axum): `/health`, `/tasks`, `/download`
- **`system/tray.rs`** — System tray: minimize-to-tray, context menu
- **`lib.rs`** — Tauri entry + IPC command registration
- **`main.rs`** — App entry + tray + HTTP server bootstrap

### Frontend Structure

- **`stores/download.ts`** — Pinia store for download state management
- **`router.ts`** — Vue Router (uses `createMemoryHistory` for Tauri)
- **`components/`** — `ToolBar`, `CategoryTree`, `DownloadTable`, `DownloadRow`, `DetailPanel`, `StatusBar`, `AddDownloadDialog`, `OptionsDialog`
- **`App.vue`** — Three-zone layout: category tree / download list / detail panel

### Browser Extension

- **`detectors/`** — Platform-specific URL/content detection (`youtube.ts`, `bilibili.ts`, `douyin.ts`, `xiaohongshu.ts`, `generic.ts`)
- **`content.ts`** — Content script: floating download button, DOM detection
- **`service.ts`** — Service Worker: Native Messaging + HTTP API communication
- **`popup.ts` / `popup.html`** — Extension popup panel

### Native Messaging Host

- **`nmh/src/main.rs`** — Rust binary: stdin/stdout → HTTP forwarder to Tauri
- **`nmh/manifest.chrome.json`** — Chrome extension registration

### IPC Commands (Tauri → Rust)

`fetch_file_info`, `list_tasks`, `create_task`, `delete_task`, `check_ffmpeg`

### Runtime Paths

- SQLite DB: `%APPDATA%/com.videotool.app/video-tool.db`
- HTTP API port: `%TEMP%/video-tool-port.txt` (written at startup)
- Tauri dev server: `http://localhost:1420`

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

## Communication Flow

```
Chrome Extension → Native Messaging Host (nmh) → HTTP API (axum) → Tauri Rust backend → SQLite
                    ↓
              Direct HTTP API call (fallback)
```

## No CI / No Linter

No ESLint, Prettier, or GitHub Actions. VSCode settings in `.vscode/` configure Rust Analyzer + Volar.

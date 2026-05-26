# Video Tool - Agent Guide

## Tech Stack
- **Rust** + **Tauri 2.x** (desktop) / **Vue 3** + **Vite 8** + **Pinia** (frontend) / **Chrome Extension MV3** (browser)
- Package manager: **pnpm** (never npm)
- ffmpeg bundled at `ffmpeg/ffmpeg.exe`

## Project Structure
```
src-tauri/     # Rust backend (Tauri lib + main)
src/           # Vue 3 frontend (7 components + Pinia store)
extension/     # Chrome extension (TypeScript, compiled to dist/)
nmh/           # Native Messaging Host (Rust binary)
ffmpeg/        # Bundled ffmpeg.exe + ffprobe.exe
```

## Commands

| Task | Command |
|------|---------|
| Dev mode | `pnpm tauri dev` (from root) |
| Frontend only | `pnpm dev` |
| Production build | `cd src-tauri && cargo tauri build` |
| Rust tests | `cd src-tauri && cargo test` (23 tests) |
| Clippy | `cd src-tauri && cargo clippy` |
| Frontend typecheck | `npx vue-tsc --noEmit` |
| Extension build | `cd extension && pnpm build` |

## Extension Sync

- After any Chrome extension change, sync the unpacked extension files to `C:\Users\51237\AppData\Local\VideoTool\Extension`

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

## Runtime

- SQLite DB: `%APPDATA%/com.videotool.app/video-tool.db`
- HTTP API port: written to `%TEMP%/video-tool-port.txt` on startup
- Tauri dev server: `http://localhost:1420`
- Close-to-tray: enabled (window hides on close, tray menu to restore)

## IPC Commands (5 total)

`fetch_file_info`, `list_tasks`, `create_task`, `delete_task`, `check_ffmpeg`

## No CI / No Linter

No ESLint, Prettier, or GitHub Actions. VSCode settings in `.vscode/` configure Rust Analyzer + Volar.

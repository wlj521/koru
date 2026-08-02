# AGENTS.md

This file provides guidance to AI coding agents when working with code in this repository.

## Coding Guidelines (Karpathy)

1. **先思考再编码** — 不要假设，不要隐藏困惑。不确定就问，存在多种方案时列出来不要擅自选择。
2. **简洁优先** — 最少代码解决问题。不要加没要求的功能、抽象或"灵活性"。如果 200 行能 50 行搞定，重写。
3. **外科手术式改动** — 只改必须改的，不顺手"改进"旁边代码。匹配现有风格，每行改动都应直接追溯到用户需求。
4. **目标驱动执行** — 定义可验证的成功标准（写测试 → 通过），循环验证直到确认。
5. **禁止未经允许提交和推送** — 未经用户明确允许，不可以 `git commit` 或 `git push`。修改代码后等用户确认再提交。

## Code Style

- **Rust**: `snake_case`（clippy 默认），遵循 `rustfmt` 格式
- **Vue/TypeScript**: 组件用 PascalCase，变量/函数用 camelCase，保持与现有代码风格一致
- 所有代码修改后，应确保 `cargo clippy` 和 `npx vue-tsc --noEmit` 无新增 warning

## Project Overview

技术栈：**Rust + Tauri 2.x + Vue 3 + Vite + Pinia + Chrome Extension MV3**。

- 包管理器：**pnpm**（不要使用 npm）
- ffmpeg 已捆绑在 `ffmpeg/ffmpeg.exe` + `ffmpeg/ffprobe.exe`

## Development Commands

| Task | Command |
|------|---------|
| Dev mode | `pnpm tauri dev` (from root) |
| Frontend only | `pnpm dev` |
| Production build | `pnpm build:release`（输出到 `release/`） |
| Rust tests | `cd src-tauri && cargo test` |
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
    lib.rs          # Tauri 入口 + IPC 命令注册 + bilibili DASH 解析
    main.rs         # 启动入口 + 托盘 + HTTP 服务
src/                # Vue 3 前端
  components/       # UI 组件
  stores/           # Pinia download store
  App.vue           # 三分区布局: 分类树 / 下载列表 / 详情面板
  router.ts         # Vue Router (createMemoryHistory)
extension/          # Chrome 扩展 MV3
  src/
    platforms/      # 平台检测器 (bilibili/douyin/xiaohongshu/youtube)
    content.ts      # Content Script: 浮动下载按钮
    service.ts      # Service Worker: Native Messaging + HTTP API
    popup.ts/html   # 扩展弹出面板
nmh/                # Native Messaging Host (Rust 二进制)
ffmpeg/             # 捆绑的 ffmpeg.exe + ffprobe.exe + yt-dlp.exe
scripts/            # 构建脚本 (build-release.ps1, prepare-browser-assets.ps1)
release/            # 打包输出目录 (pnpm build:release)
```

## Architecture — Communication Flow

```
Chrome Extension → Native Messaging Host (nmh) → HTTP API (axum) → Tauri Rust backend → SQLite
                    ↓
              Direct HTTP API call (fallback)
```

### IPC Commands (Tauri → Rust)

所有 IPC 命令定义在 `src-tauri/src/lib.rs` 中，通过 `#[tauri::command]` 注册。具体参数和返回类型参见源码。

### Runtime Paths

- SQLite DB: `%APPDATA%\Koru\tasks.db`
- 浏览器扩展: `%LOCALAPPDATA%\Koru\Extension\`
- Native Messaging Host: 安装目录 `NativeMessagingHosts\`（与 Koru.exe 同目录）
- HTTP API port: `%TEMP%\koru-port.txt` (written at startup)
- Tauri dev server: `http://localhost:1420`
- Close-to-tray: enabled (窗口关闭时隐藏，通过托盘菜单恢复)

## Extension Workflow

- **同步**：Chrome 扩展修改后，需同步到 `%LOCALAPPDATA%\Koru\Extension\`
- **自动更新**：启动时检测 `resources/extension/manifest.json` 版本号与 `%LOCALAPPDATA%\Koru\Extension\version.txt` 是否一致。不同则自动覆盖扩展文件，前端在「浏览器集成」对话框中显示更新提示

## Build & Release

- `pnpm build:release` 会先清空 `release/` 目录，再构建并复制安装包和扩展
- 安装包支持中文：NSIS（`SimpChinese` + `English`）、MSI（`zh-CN`）
- 产品名 `Koru`（无空格），安装目录为 `%LOCALAPPDATA%\Koru`

## Known Issues

- CSS variables in scoped `<style>` blocks may not resolve after Vue 3.5 upgrade. Use hardcoded values as workaround

## No CI / No Linter

No ESLint, Prettier, or GitHub Actions. VSCode settings in `.vscode/` configure Rust Analyzer + Volar. Agent 改代码时应自行确保 `cargo clippy` 和 `npx vue-tsc --noEmit` 无新增 warning。

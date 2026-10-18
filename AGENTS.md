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
- 所有代码修改后，应确保 `cargo clippy`（`src-tauri` 与 `nmh`）、`npx vue-tsc --noEmit`、`cd extension && npx tsc --noEmit` 均无新增 warning / 错误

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
| Clippy | `cd src-tauri && cargo clippy --all-targets -- -D warnings` |
| Clippy (nmh) | `cd nmh && cargo clippy --all-targets -- -D warnings` |
| Frontend typecheck | `npx vue-tsc --noEmit` |
| Extension typecheck | `cd extension && npx tsc --noEmit` |
| Extension build | `cd extension && pnpm build` |
| Extension 同步到运行时目录 | `powershell -File scripts/sync-extension.ps1` |
| NMH build | `cd nmh && cargo build --release` |
| **全部检查（一条命令）** | `pnpm verify`（vue-tsc + 扩展构建 + 两个 clippy + 两个 crate 的测试 + 版本号一致性） |

## Project Structure

```
src-tauri/          # Rust 后端 (Tauri lib + main)
  src/
    download/       # 下载引擎 (engine/http/hls/ytdlp/platforms/cntv/types)
    media/          # ffmpeg 封装 (ffmpeg.rs 进程管理 + transcode.rs 转码)
    api/            # 本地 HTTP API (axum)，含令牌鉴权 (token.rs)
    task/           # SQLite 持久化 (store.rs)
    player/         # 播放器命令 (音频/视频窗口)
    system/         # 系统托盘
    utils/          # 路径 / 代理 / URL / 文件名 / 内网目标提示 / 浏览器集成
    lib.rs          # Tauri 入口 + IPC 命令注册
    main.rs         # 启动入口
src/                # Vue 3 前端
  components/       # UI 组件（非主窗口组件按需异步加载）
  composables/      # 组合式函数 (凭证、媒体工具、分类)
  stores/           # Pinia stores (download / player / theme)
  utils/            # 纯函数 (format.ts / fileKind.ts)
  App.vue           # 按窗口 label 分发渲染（主窗口 = 分类树 / 下载列表 / 详情面板）
extension/          # Chrome 扩展 MV3
  src/
    platforms/      # 平台检测器 (bilibili/douyin/xiaohongshu/kuaishou/tiktok/youtube/generic)
    content.ts      # Content Script: 浮动下载按钮
    service.ts      # Service Worker: Native Messaging + HTTP API
    content-candidates.ts / candidates.ts  # DOM/网络候选提取（共用 shared-candidate-utils）
nmh/                # Native Messaging Host (Rust 二进制)
ffmpeg/             # 捆绑的 ffmpeg.exe + ffprobe.exe + yt-dlp.exe
scripts/            # 构建与安装脚本（build-release / prepare-browser-assets / install-hooks 等）
release/            # 打包输出目录 (pnpm build:release)
```

## Architecture — Communication Flow

```
Chrome Extension → Native Messaging Host (nmh) → HTTP API (axum) → Tauri Rust backend → SQLite
                    ↓
              Direct HTTP API call (fallback)
```

本地 HTTP API 监听 loopback，除 `/health` 外**所有端点都要求令牌**：请求头
`X-Koru-Token`，或 SSE / `<video src>` 这类无法自定义请求头的场景改用 `?token=`
查询参数。令牌由后端生成并持久化，扩展经 nmh 的 `handshake` 消息取得，前端经
`api_credentials` IPC 命令取得（前端没有文件系统权限，不能自己读令牌文件）。

`/serve` 另有一层可服务路径白名单，只暴露下载完成的文件与用户在对话框里显式
选中的视频，避免变成任意文件读取接口。

### IPC Commands (Tauri → Rust)

所有 IPC 命令定义在 `src-tauri/src/lib.rs` 中，通过 `#[tauri::command]` 注册。具体参数和返回类型参见源码。

### Runtime Paths

- SQLite DB: `%APPDATA%\Koru\tasks.db`
- 浏览器扩展: `%LOCALAPPDATA%\Koru\Extension\`
- Native Messaging Host: 安装目录 `NativeMessagingHosts\`（与 Koru.exe 同目录）
- HTTP API 端口与令牌: `%TEMP%\koru-port.txt`（启动时写入，两行：端口、令牌）
- API 令牌持久化: `%LOCALAPPDATA%\Koru\api-token.txt`（64 位 hex，跨重启复用）
- Tauri dev server: `http://localhost:1420`
- Close-to-tray: enabled (窗口关闭时隐藏，通过托盘菜单恢复)

## Extension Workflow

- **同步**：Chrome 扩展修改后，需同步到 `%LOCALAPPDATA%\Koru\Extension\`（`scripts/sync-extension.ps1` 会先构建再复制，只复制运行时会用到的文件）
- **自动更新**：启动时检测 `resources/extension/manifest.json` 版本号与 `%LOCALAPPDATA%\Koru\Extension\version.txt` 是否一致。不同则自动覆盖扩展文件，前端在「浏览器集成」对话框中显示更新提示
- **扩展有独立依赖**：根 `pnpm-workspace.yaml` 只声明了 `.`，`extension/` 使用自己的 `pnpm-lock.yaml`。改动 `extension/package.json` 后必须在 `extension/` 目录单独 `pnpm install`
- **nmh 需单独部署**：注册表指向的是**安装目录**下的 `NativeMessagingHosts\koru-nmh.exe`，而不是 `nmh/target/`。开发时如果改了 nmh 的协议（例如握手的 `handshake` 消息），必须重新编译并替换安装目录里那个文件；否则扩展连不上宿主、拿不到 API 令牌，表现为所有请求静默 401

## Build & Release

- `pnpm build:release` 会先清空 `release/` 目录，再构建并复制安装包和扩展
- 版本号有 **6 处**（根 `package.json`、`extension/package.json`、`extension/manifest.json`、`src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml`、`nmh/Cargo.toml`）。用 `pnpm version:sync [x.y.z]`（不带参数则以根 `package.json` 为准）同步，`build:release` 会先跑 `--check` 断言一致
- 安装包支持中文：NSIS（`SimpChinese` + `English`）；`tauri.conf.json` 的 `bundle.targets` 目前只构建 NSIS
- 产品名 `Koru`（无空格），安装目录为 `%LOCALAPPDATA%\Koru`

## Known Issues

- CSS variables in scoped `<style>` blocks may not resolve after Vue 3.5 upgrade. Use hardcoded values as workaround

## 无 CI / 无 Linter

仓库托管在 Gitee，**没有配置任何 CI**：Gitee 不执行 GitHub Actions，所以不放 `.github/workflows/`。也没有 ESLint / Prettier。

因此所有检查都必须在本地手动执行——开发命令表里的 `cargo clippy`（`src-tauri` 与 `nmh` 两个 crate）、`npx vue-tsc --noEmit`、`cd extension && npx tsc --noEmit` 改动后至少各跑一遍。

要清楚这些检查的边界：它们只覆盖编译期与类型问题，**抓不到行为回归**。本项目刚出现过的两个真实缺陷——`/serve` 加入鉴权后自带播放器全程 401、分类树由 `div` 改为 `button` 后出现横向滚动条且计数错位——发生时 clippy 与 vue-tsc 全是绿的。涉及下载、IPC、鉴权或布局的改动，必须实际启动应用验证。

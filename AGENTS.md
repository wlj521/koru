# AGENTS.md

本文件约束在此仓库工作的 AI agent。用户当前指令和更深层目录中的 `AGENTS.md`
优先于本文。

## 基本原则

1. **先思考再编码** — 不猜测需求；有歧义或多种方案时先说明取舍，不要擅自选择。
2. **简洁优先** — 用最少代码解决问题，不加未被要求的功能、抽象或“扩展性”。
3. **外科手术式改动** — 只改与需求直接相关的代码，匹配现有风格，不顺手重构。
4. **目标驱动执行** — 先定义可验证结果，再实现并循环检查直到通过。
5. **禁止未经允许提交** — 未经用户明确允许，不执行 `git commit` 或 `git push`。

## 项目概览

- 技术栈：Rust + Tauri 2.x + Vue 3 + Vite + Pinia + Chrome Extension MV3。
- 包管理器：**pnpm**。根目录和 `extension/` 都不要使用 npm。
- Rust 工程：`src-tauri/`（桌面端）和 `nmh/`（Native Messaging Host）。
- 媒体工具不提交 Git：构建时由 `pnpm prepare:tools` 下载到 `ffmpeg/`（已忽略）。
- 产品名固定为 `Koru`，默认安装目录为 `%LOCALAPPDATA%\Koru`。

## 常用命令

| 任务 | 命令 |
|---|---|
| 开发模式 | `pnpm tauri dev` |
| 仅前端开发 | `pnpm dev` |
| 完整本地检查 | `pnpm verify` |
| 前端类型检查 | `pnpm verify:web` |
| 扩展构建 + 测试 | `pnpm verify:extension` |
| 两个 Rust 工程 fmt/clippy | `pnpm verify:rust` |
| 全部测试 | `pnpm verify:test` |
| 生产构建 | `pnpm build:release`，输出到 `release/` |
| 跨平台构建 | `pnpm tauri build`，使用 `tauri.<os>.conf.json` |
| 准备媒体工具 | `pnpm prepare:tools`；强制刷新加 `-- --force` |
| 准备完整构建资源 | `pnpm prepare:build` |
| 同步扩展到运行时目录 | `powershell -File scripts/sync-extension.ps1` |
| 同步版本号 | `pnpm version:sync [x.y.z]` |
| 检查版本号一致 | `pnpm verify:version` |

前后端或扩展的改动至少运行对应检查；提交前优先运行完整的 `pnpm verify`。

## 目录地图

```text
src-tauri/                 Rust 桌面后端
  src/download/            下载引擎：HTTP、HLS、yt-dlp、各平台、CNTV
  src/media/               FFmpeg 进程封装、媒体探测与转码
  src/api/                 本地 HTTP API、令牌鉴权、SSE
  src/task/                SQLite 持久化
  src/player/              音频/视频播放器命令
  src/system/              托盘等系统集成
  src/utils/               路径、代理、URL、浏览器集成等
  src/lib.rs               Tauri 入口与 IPC 命令注册
src/                       Vue 3 前端
  components/              主窗口及按需异步加载的弹窗
  composables/             凭证、媒体工具、分类等组合式逻辑
  stores/                  Pinia：download、player、theme
  utils/                   无副作用工具函数
extension/                 Chrome 扩展 MV3，依赖独立
  src/platforms/           各站点检测与候选提取
  src/content.ts           页面浮动下载按钮
  src/service.ts           Native Messaging + HTTP API
nmh/                       Native Messaging Host
ffmpeg/                    构建时下载的 FFmpeg、ffprobe、yt-dlp（不提交）
scripts/                   构建、同步、版本与安装脚本
release/                   build:release 输出目录
```

## 关键架构

```text
Chrome Extension → Native Messaging Host (nmh) → 本地 HTTP API → Tauri → SQLite
                    ↘ 直接 HTTP API（Native Messaging 不可用时）
```

### 鉴权

- API 只监听 loopback；除 `/health` 外所有端点必须携带令牌。
- 普通请求使用 `X-Koru-Token`；SSE 和 `<video src>` 等无法自定义请求头的场景使用
  `?token=`。
- 令牌由后端持久化。扩展通过 nmh 的 `handshake` 获取；前端通过 `api_credentials`
  IPC 获取。前端没有文件系统权限，不能自行读取令牌文件。
- `/serve` 还有路径白名单，只暴露已完成下载和用户在对话框中选择的文件。不要把它
  扩展成任意文件读取接口。

### IPC

所有 Tauri IPC 命令在 `src-tauri/src/lib.rs` 中定义并注册；参数和返回类型以源码为准。

### 运行时路径

- SQLite：`%APPDATA%\Koru\tasks.db`
- 浏览器扩展：平台数据目录下的 `Koru/Extension/`
- Native Messaging Host：Windows 在安装目录；macOS/Linux 在数据目录
- API 端口和令牌：`%TEMP%\koru-port.txt`
- 持久化令牌：`%LOCALAPPDATA%\Koru\api-token.txt`
- Tauri 开发服务器：`http://localhost:1420`
- 关闭窗口默认隐藏到托盘。

## 扩展与 Native Host

- 修改扩展后运行 `scripts/sync-extension.ps1`，它会先构建再复制运行时文件。
- `extension/` 有自己的 `pnpm-lock.yaml`。修改其 `package.json` 后，必须在
  `extension/` 内单独执行 `pnpm install`。
- `src-tauri/resources/nmh/` 和 `src-tauri/resources/extension/` 是构建生成的运行时
  副本。修改源文件后重新运行 `pnpm prepare:browser`，不要手工维护副本。
- Windows 安装器注册安装目录中的 `NativeMessagingHosts\koru-nmh.exe`；macOS/Linux
  在应用启动时复制 host 并写入 Chrome/Edge/Chromium 的 NativeMessagingHosts 目录。
- 改动 nmh 协议后必须重新构建并替换已安装文件；否则扩展可能拿不到令牌，表现为
  请求静默 401。

## 依赖升级

- 根前端：在仓库根目录执行 `pnpm up --latest`，随后 `pnpm install`。
- 扩展：在 `extension/` 内执行 `pnpm up --latest` 和 `pnpm install`。
- Rust：先按需修改 `Cargo.toml` 中的主版本范围，再分别执行
  `cargo update --manifest-path src-tauri/Cargo.toml` 和
  `cargo update --manifest-path nmh/Cargo.toml`。
- 依赖升级后必须运行 `pnpm verify`。涉及 Tauri 插件时，前端 JS 包和 Rust crate
  的版本要一起更新。
- 更新 `scripts/prepare-tools.mjs` 中的版本/URL 后，至少验证：媒体探测、HLS 下载/合并、音轨转 MP3、
  YouTube/短视频 yt-dlp 下载与合并。不要只检查 `-version`。

## 构建与发布

- Windows 发布仍用 `pnpm build:release`（NSIS）；macOS/Linux 使用
  `pnpm tauri build`，由平台配置输出 dmg/deb/AppImage。
- `pnpm prepare:build` 会准备工具、前端、扩展和 NMH；Tauri 的
  `beforeBuildCommand` 已接入该脚本。
- GitHub Actions 矩阵见 `.github/workflows/build.yml`。macOS 正式分发仍需开发者证书
  签名与公证，当前 CI 只生成未签名包。
- 版本号共 6 处：根 `package.json`、`extension/package.json`、
  `extension/manifest.json`、`src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml`、
  `nmh/Cargo.toml`。用 `pnpm version:sync` 统一，发布构建会断言一致。

## 验证边界

仓库主仓库在 GitHub，CI 使用 GitHub Actions；仍然没有 ESLint/Prettier。

`pnpm verify` 只覆盖格式、类型、编译、单元测试和版本一致性，**抓不到行为回归**。
涉及下载、IPC、鉴权、扩展通信或布局的改动，必须实际启动应用验证。真实出现过
clippy/vue-tsc 全绿但播放器全程 401、分类树按钮化后横向滚动和计数错位的问题。

## 已知问题

- Vue 3.5 升级后，scoped `<style>` 中的 CSS 变量曾出现无法解析的问题。修改相关样式
  时要实际渲染验证，不要仅依赖类型检查；必要时沿用现有硬编码颜色作为兼容方案。

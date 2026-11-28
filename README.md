# Koru

IDM 风格的多线程视频下载管理器，支持 Windows / macOS / Linux，支持通用文件直链、HLS（m3u8）、央视网、Bilibili、YouTube、TikTok 下载，并通过 Chrome 扩展实现网页视频一键抓取。

技术栈：**Rust + Tauri 2.x + Vue 3 + Vite + Pinia + Chrome Extension MV3 + Rust Native Messaging Host**

## 下载安装

从 [GitHub Releases](https://github.com/wlj521/koru/releases) 下载对应平台的安装包：

| 平台 | 安装包 |
|------|--------|
| Windows x64 | `Koru_<version>_x64-setup.exe` |
| macOS Intel | `Koru_<version>_x64.dmg` |
| macOS Apple Silicon | `Koru_<version>_aarch64.dmg` |
| Linux x64 | `Koru_<version>_amd64.deb` / `.AppImage` |

> macOS 包目前未签名、未公证，首次打开可能被 Gatekeeper 拦截：右键应用选择「打开」，或执行 `xattr -dr com.apple.quarantine /Applications/Koru.app`。

## 功能特性

- **多线程高速下载**：通用 HTTP 直链按文件大小自动分片（最多 4 并发），支持 Range 断点续传、重试与失败自动分类处理
- **HLS 高速下载**：m3u8 流 8~20 自适应并发分片下载，支持 master playlist、AES-128 加密、fMP4 自动回退 ffmpeg，输出 MP4
- **平台下载**：Bilibili（DASH 最佳画质合并 + 字幕）、YouTube（yt-dlp 最高画质 / MP3 提取 / 字幕）、TikTok（yt-dlp）、央视网 CNTV（保护流自动反查）
- **跨平台**：Windows x64（NSIS）、macOS Intel / Apple Silicon（DMG）、Linux x64（DEB / AppImage）
- **浏览器扩展集成**：Chrome/Edge 扩展拦截 YouTube、Bilibili、抖音、小红书、快手、TikTok 及通用站点的媒体直链，一键推送下载
- **智能分类管理**：分类树 + 自定义分类目录，按扩展名自动归档（视频/音乐/压缩包/程序/文档/常规）
- **媒体工具**：已完成任务右键「转换为 MP4」「提取音频（MP3）」，后台转码并回写任务列表
- **内置播放器**：音频播放器 + 视频播放器窗口，支持播放列表
- **多窗口架构**：主窗口 / 下载确认 / 下载进度 / 下载完成 / 播放器独立窗口，主窗口关闭最小化到系统托盘
- **双主题**：浅色/深色主题切换，原生标题栏配色联动

## 下载能力

| 内容 | 说明 |
|------|------|
| 通用文件直链 | 任意 URL 直接下载（视频/音频/压缩包/安装包/文档等），分片并发 + 断点续传 |
| HLS（.m3u8） | 并发分片下载后 ffmpeg 合成 MP4；支持 master playlist、AES-128 加密 |
| 央视网 CNTV | `v.cctv.com` / `tv.cctv.com` / `cntv.cn` 页面及 h5e/enc/enc2 保护流，自动反查 HLS 后下载 |
| Bilibili | 视频页 / 番剧页 URL → DASH 解析（AV1/HEVC/AVC 优先 + 最高清晰度），合并 MP4 并可选字幕；`bilivideo.com` 直链双流合并 |
| YouTube | 页面 URL → yt-dlp（默认最高画质合并；文件名 `.mp3` 时提取音频；可选字幕 SRT）；`googlevideo.com` 直链双流并发合并 |
| TikTok | 页面 URL → yt-dlp |
| 抖音 / 小红书 / 快手 | 需配合浏览器扩展抓取直链（携带 referer/请求头）后下载 |

> 提示：桌面端「新建任务」直接粘贴抖音/小红书/快手等**页面链接**没有专用解析器，会走通用直连下载；请使用浏览器扩展的浮动下载按钮。

## 浏览器扩展

Chrome 扩展（MV3）运行在 MAIN world，通过拦截平台 API 请求提取视频直链，并注入浮动下载按钮：

- 平台检测器：`bilibili` / `douyin` / `xiaohongshu` / `kuaishou` / `tiktok` / `youtube` / `generic`（通用站点媒体检测，默认文件类型可在设置中配置）
- 抓取到的直链通过 **Native Messaging Host** 推送到桌面端弹出「确认下载」窗口，也可直接调用桌面端本地 HTTP API（兜底）

扩展已随安装包分发，不需要单独下载。首次使用：

1. 安装并启动 Koru
2. 打开应用「设置 → 浏览器集成」，点击「打开目录」
3. 浏览器访问 `chrome://extensions`（Edge 为 `edge://extensions`），开启「开发者模式」
4. 点击「加载已解压的扩展程序」，选择上一步打开的目录

扩展目录：

| 平台 | 路径 |
|------|------|
| Windows | `%LOCALAPPDATA%\Koru\Extension\` |
| macOS | `~/Library/Application Support/Koru/Extension/` |
| Linux | `${XDG_DATA_HOME:-~/.local/share}/Koru/Extension/` |

桌面端启动时会对比捆绑扩展版本与已安装版本，不一致时自动覆盖更新。

```bash
# 仅构建扩展（输出到 extension/dist/）
pnpm extension:build

# Windows：构建并同步到本地安装目录（%LOCALAPPDATA%\Koru\Extension\）
pnpm extension:sync
```

## 架构

```
Chrome Extension → Native Messaging Host (nmh) → HTTP API (axum, 127.0.0.1:17320) → Tauri 后端 → SQLite
                    ↓
             直接调用 HTTP API（兜底）
```

- 本地 HTTP API 固定监听 `127.0.0.1:17320`，端口同时写入系统临时目录的 `koru-port.txt`（Windows 为 `%TEMP%`，NMH/扩展读取）；仅允许 loopback Host 与受信 Origin（DNS rebinding 防护）
- 路由：`/health`、`/download`（新建下载）、`/tasks`（任务列表）、`/api/file-types`、`/api/events`（SSE 事件）、`/serve`（文件服务）

## 项目结构

```
src-tauri/          # Rust 后端（Tauri）
  src/
    download/       # 下载引擎（engine/http/hls/cntv/platforms/ytdlp/types）
    api/            # 本地 HTTP API（axum）
    media/          # ffmpeg 封装（ffmpeg.rs / transcode.rs 转码）
    task/           # SQLite 持久化（store.rs）
    player/         # 音频/视频播放器命令
    system/         # 系统托盘
    utils/          # 路径 / 代理 / URL / 浏览器集成 / 文件名
    lib.rs          # Tauri 入口 + IPC 命令注册
    main.rs         # 启动入口
    native_titlebar.rs / window.rs / file_types.rs
  resources/        # 捆绑资源（extension/、nmh/、user-guide.html、koru-bg.mp4）
  nsis/             # NSIS 安装脚本（浏览器集成 hook + 生成的定义）
  tauri.windows.conf.json / tauri.macos.conf.json / tauri.linux.conf.json
                    # 各平台打包目标与工具资源

src/                # Vue 3 前端
  components/       # 工具栏 / 分类树 / 下载列表 / 详情面板 / 弹窗 / 播放器
  composables/      # 共享组合式函数（分类、媒体工具等）
  stores/           # Pinia（download / player / theme）
  styles/           # CSS 主题变量
  App.vue           # 多窗口按 label 分发渲染
  router.ts / main.ts

extension/          # Chrome 扩展 MV3
  src/platforms/    # 平台检测器（MAIN world 注入）
  src/content.ts    # Content Script（浮动下载按钮）
  src/service.ts    # Service Worker（Native Messaging + HTTP API）
  manifest.json / esbuild.mjs

nmh/                # Native Messaging Host（Windows 为 koru-nmh.exe，其他平台为 koru-nmh）
ffmpeg/             # 构建时按平台下载的 ffmpeg / ffprobe / yt-dlp（已 gitignore）
config/             # 浏览器集成配置（nativeHostName / extensionIds）
scripts/            # prepare-tools / prepare-browser-assets / prepare-build / build-release
.github/workflows/  # GitHub Actions 跨平台构建与 Release 发布
release/            # Windows 本地打包输出目录（pnpm build:release）
```

## 开发

| 任务 | 命令 |
|------|------|
| 启动完整应用（前端 + Rust 后端） | `pnpm tauri dev` |
| 仅前端（浏览器预览） | `pnpm dev` |
| 前端类型检查 + 构建 | `pnpm build` |
| 前端类型检查 | `npx vue-tsc --noEmit` |
| Rust 测试 | `cd src-tauri && cargo test` |
| Rust 代码检查 | `cd src-tauri && cargo clippy --all-targets -- -D warnings` |
| 扩展构建 | `pnpm extension:build` |
| 扩展构建并同步到安装目录（Windows） | `pnpm extension:sync` |
| 下载并校验当前平台工具 | `pnpm prepare:tools` |
| 准备浏览器资源（构建 NMH + 扩展 → `src-tauri/resources/`） | `pnpm prepare:browser` |
| 构建前完整准备（工具 + 前端 + 浏览器资源 + NSIS 定义） | `pnpm prepare:build` |
| 当前平台打包 | `pnpm tauri build` |
| NMH 单独构建 | `cd nmh && cargo build --release` |
| **全部检查（前端类型 + 扩展构建 + 两个 clippy + 测试 + 版本一致性）** | `pnpm verify` |

> 包管理器统一使用 **pnpm**（不要用 npm）。

## 构建发布

### 本地打包（当前平台）

```bash
pnpm tauri build
```

`beforeBuildCommand` 会自动执行 `scripts/prepare-build.mjs`：

1. `prepare-tools.mjs` 按当前平台下载并校验 `ffmpeg` / `ffprobe` / `yt-dlp` 到 `ffmpeg/`
2. 构建前端
3. 构建 Native Messaging Host 和浏览器扩展，输出到 `src-tauri/resources/`
4. 生成 NSIS 定义与浏览器集成配置

工具来源：Windows 使用 Gyan FFmpeg + yt-dlp；macOS / Linux 使用 ffmpeg.martin-riedl.de + yt-dlp 官方 release。`ffmpeg/` 不提交 Git，每次新环境构建时自动下载。

输出：

| 平台 | 产物 |
|------|------|
| Windows | `src-tauri/target/release/bundle/nsis/*.exe` |
| macOS | `src-tauri/target/release/bundle/dmg/*.dmg` |
| Linux | `src-tauri/target/release/bundle/deb/*.deb`、`bundle/appimage/*.AppImage` |

Linux 构建依赖：

```bash
sudo apt-get install -y libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev patchelf unzip
```

### Windows 本地发布包

```bash
pnpm build:release
```

`scripts/build-release.ps1` 会先执行 `pnpm tauri build`，再清空并重建 `release/`：

```
release/
  Koru-{version}/          # NSIS 安装包 + Extension/
  Koru-{version}.zip       # 完整压缩包
```

### 版本号

版本号有 6 处需要保持一致，用 `pnpm version:sync [x.y.z]` 同步（不带参数则以根 `package.json` 为准）；`pnpm verify` 与 `build:release` 都会跑 `--check` 断言一致：

- `package.json`、`src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml`、`extension/package.json`、`extension/manifest.json`、`nmh/Cargo.toml`

### GitHub Actions 自动发版

推送 `v*` tag 会触发 `.github/workflows/build.yml`，四平台并行构建：

- Windows x64：NSIS `.exe`
- macOS Intel：`.dmg`
- macOS Apple Silicon：`.dmg`
- Linux x64：`.deb` + `.AppImage`

全部构建成功后，`release` job 会自动创建 GitHub Release 并附加所有安装包。

```bash
pnpm version:sync 2.2.2
git add -A
git commit -m "chore: release v2.2.2"
git tag v2.2.2
git push origin master
git push origin v2.2.2
```

工作流也支持手动触发（`workflow_dispatch`）和 Pull Request 构建；手动 / PR 构建只上传 Actions Artifacts，不会创建 Release。

- Windows 安装包（NSIS）支持简体中文 + English；安装时复制扩展、安装 Native Messaging Host 并注册 Chrome/Edge 注册表（HKCU），卸载时自动清理
- macOS / Linux 启动时自动复制 Native Messaging Host，并写入 Chrome / Edge / Chromium 的 NativeMessagingHosts 目录
- macOS 安装包当前未签名、未公证，正式分发前需配置 Apple Developer ID 与公证

## 运行时路径

| 项目 | Windows | macOS | Linux |
|------|---------|-------|-------|
| SQLite 数据库 | `%APPDATA%\Koru\tasks.db` | `~/Library/Application Support/Koru/tasks.db` | `${XDG_DATA_HOME:-~/.local/share}/Koru/tasks.db` |
| 浏览器扩展 | `%LOCALAPPDATA%\Koru\Extension\` | `~/Library/Application Support/Koru/Extension/` | `${XDG_DATA_HOME:-~/.local/share}/Koru/Extension/` |
| Native Messaging Host | 安装目录 `NativeMessagingHosts\`（与 Koru.exe 同目录） | `~/Library/Application Support/Koru/NativeMessagingHosts/` | `${XDG_DATA_HOME:-~/.local/share}/Koru/NativeMessagingHosts/` |
| HTTP API | `127.0.0.1:17320`，端口写入 `%TEMP%\koru-port.txt` | `127.0.0.1:17320`，端口写入 `$TMPDIR/koru-port.txt` | `127.0.0.1:17320`，端口写入 `$TMPDIR/koru-port.txt` |
| 本地配置 | `%LOCALAPPDATA%\Koru\` | `~/Library/Application Support/Koru/` | `${XDG_DATA_HOME:-~/.local/share}/Koru/` |

- 主窗口关闭时最小化到系统托盘（托盘菜单恢复 / 退出），单实例运行，重复启动会恢复主窗口
- 启动时对比捆绑扩展版本与已安装扩展版本，不一致时在「浏览器集成」对话框提示更新

## 技术说明 / 已知问题

- 无 ESLint / Prettier；CI 使用 GitHub Actions，推送 `v*` tag 时四平台构建并发布 Release，PR / 手动触发只上传 Artifacts
- 改代码后保持 `pnpm verify` 通过（前端类型 + 扩展构建与测试 + clippy + Rust 测试 + 版本一致性）
- Vue 3.5 升级后 scoped `<style>` 中的 CSS 变量可能无法解析，遇到时使用硬编码值代替
- Windows 修改扩展后需 `pnpm extension:sync` 同步到安装目录，或重新构建安装包；macOS / Linux 启动时会自动复制捆绑资源

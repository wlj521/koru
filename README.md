# Koru

IDM 风格的多线程视频下载管理器（Windows 桌面端），支持通用文件直链、HLS（m3u8）、央视网、Bilibili、YouTube、TikTok 下载，并通过 Chrome 扩展实现网页视频一键抓取。

技术栈：**Rust + Tauri 2.x + Vue 3 + Vite + Pinia + Chrome Extension MV3 + Rust Native Messaging Host**

## 功能特性

- **多线程高速下载**：通用 HTTP 直链按文件大小自动分片（最多 4 并发），支持 Range 断点续传、重试与失败自动分类处理
- **HLS 高速下载**：m3u8 流 8~20 自适应并发分片下载，支持 master playlist、AES-128 加密、fMP4 自动回退 ffmpeg，输出 MP4
- **平台下载**：Bilibili（DASH 最佳画质合并 + 字幕）、YouTube（yt-dlp 最高画质 / MP3 提取 / 字幕）、TikTok（yt-dlp）、央视网 CNTV（保护流自动反查）
- **浏览器扩展集成**：Chrome/Edge 扩展拦截 YouTube、Bilibili、抖音、小红书、快手、TikTok 及通用站点的媒体直链，一键推送下载
- **智能分类管理**：分类树 + 自定义分类目录，按扩展名自动归档（视频/音乐/压缩包/程序/文档/常规）
- **媒体工具**：已完成任务右键「转换为 MP4」「提取音频（MP3）」，后台转码并回写任务列表
- **内置播放器**：音频播放器 + 视频播放器窗口，支持播放列表
- **多窗口架构**：主窗口 / 下载确认 / 下载进度 / 下载完成 / 播放器独立窗口，主窗口关闭最小化到系统托盘
- **双主题**：浅色/深色主题切换，原生标题栏配色联动
- **授权系统**：试用（7 天或 50 次成功下载）+ ed25519 签名激活码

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

```bash
# 仅构建扩展（输出到 extension/dist/）
pnpm extension:build

# 构建并同步到本地安装目录（%LOCALAPPDATA%\Koru\Extension\）
pnpm extension:sync
```

## 架构

```
Chrome Extension → Native Messaging Host (nmh) → HTTP API (axum, 127.0.0.1:17320) → Tauri 后端 → SQLite
                    ↓
             直接调用 HTTP API（兜底）
```

- 本地 HTTP API 固定监听 `127.0.0.1:17320`，端口同时写入 `%TEMP%\koru-port.txt`（NMH/扩展读取）；仅允许 loopback Host 与受信 Origin（DNS rebinding 防护）
- 路由：`/health`、`/download`（新建下载）、`/tasks`（任务列表）、`/api/file-types`、`/api/events`（SSE 事件）、`/serve`（文件服务）

## 项目结构

```
src-tauri/          # Rust 后端（Tauri）
  src/
    download/       # 下载引擎（engine/http/hls/cntv/platforms/ytdlp/types）
    api/            # 本地 HTTP API（axum）
    media/          # ffmpeg 封装（ffmpeg.rs / transcode.rs 转码）
    task/           # SQLite 持久化（store.rs）
    license/        # 授权校验（ed25519）
    player/         # 音频/视频播放器命令
    system/         # 系统托盘
    utils/          # 路径 / 代理 / URL / 浏览器集成 / 文件名
    bin/            # license-gen.rs 激活码生成工具
    lib.rs          # Tauri 入口 + IPC 命令注册
    main.rs         # 启动入口
    native_titlebar.rs / window.rs / file_types.rs
  resources/        # 捆绑资源（extension/、nmh/、user-guide.html、koru-bg.mp4）
  nsis/             # NSIS 安装脚本（浏览器集成 hook + 生成的定义）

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

nmh/                # Native Messaging Host（Rust 二进制 koru-nmh.exe）
ffmpeg/             # 捆绑的 ffmpeg.exe / ffprobe.exe / yt-dlp.exe
config/             # 浏览器集成配置（nativeHostName / extensionIds）
scripts/            # 构建与同步脚本
release/            # 打包输出目录（pnpm build:release）
```

## 开发

| 任务 | 命令 |
|------|------|
| 启动完整应用（前端 + Rust 后端） | `pnpm tauri dev` |
| 仅前端（浏览器预览） | `pnpm dev` |
| 前端类型检查 + 构建 | `pnpm build` |
| 前端类型检查 | `npx vue-tsc --noEmit` |
| Rust 测试 | `cd src-tauri && cargo test` |
| Rust 代码检查 | `cd src-tauri && cargo clippy` |
| 扩展构建 | `pnpm extension:build` |
| 扩展构建并同步到安装目录 | `pnpm extension:sync` |
| 准备浏览器资源（构建 NMH + 扩展 → `src-tauri/resources/`） | `pnpm prepare:browser` |
| NMH 单独构建 | `cd nmh && cargo build --release` |

> 包管理器统一使用 **pnpm**（不要用 npm）。

## 构建发布

```bash
pnpm build:release
```

流程（`scripts/build-release.ps1`）：

1. 校验 pnpm / cargo / node 依赖，必要时自动 `pnpm install`
2. 执行 `pnpm tauri build`（`beforeBuildCommand` 自动运行 `pnpm build` + `pnpm prepare:browser` + `pnpm nsis:defines`）
3. 清空并重建 `release/` 目录，拷贝 NSIS 安装包与扩展资源，打包 zip

输出：

```
release/
  Koru-{version}/          # NSIS 安装包 + Extension/
  Koru-{version}.zip       # 完整压缩包
```

- 安装包（NSIS）支持简体中文 + English；安装时通过 NSIS hook 将扩展复制到 `%LOCALAPPDATA%\Koru\Extension\`（版本不一致时整目录替换）、安装 Native Messaging Host 并注册 Chrome/Edge 注册表（HKCU）
- 卸载时自动清理扩展、NMH 与注册表项

## 运行时路径

| 项目 | 路径 |
|------|------|
| SQLite 数据库 | `%APPDATA%\Koru\tasks.db` |
| 浏览器扩展 | `%LOCALAPPDATA%\Koru\Extension\` |
| Native Messaging Host | 安装目录 `NativeMessagingHosts\`（与 Koru.exe 同目录，`koru-nmh.exe` + manifest，Chrome/Edge 注册表） |
| HTTP API | `127.0.0.1:17320`（端口写入 `%TEMP%\koru-port.txt`） |
| 本地配置 | `%LOCALAPPDATA%\Koru\file-types.json` 等 |

- 主窗口关闭时最小化到系统托盘（托盘菜单恢复 / 退出），单实例运行，重复启动会恢复主窗口
- 启动时对比捆绑扩展版本与已安装扩展版本，不一致时在「浏览器集成」对话框提示更新

## 授权

- **试用**：首次使用起 7 天，或累计 50 次成功下载（先到为准），到期后需激活
- **激活码**：`KORU1.xxx.yyy`，ed25519 签名，粘贴到「设置 > 授权」即可激活；支持有效期（可过期）
- **生成激活码**（仅仓库所有者，用于给付费用户发码）：

```bash
# 在项目根目录执行
powershell -File gen-license.ps1
```

- 私钥文件 `license-private.key` 严禁泄露；安装包与发布产物不含私钥和发码工具

## 技术说明 / 已知问题

- 无 ESLint / Prettier / GitHub Actions（无 CI）；改代码后自行确保 `cargo clippy` 与 `npx vue-tsc --noEmit` 无新增 warning
- Vue 3.5 升级后 scoped `<style>` 中的 CSS 变量可能无法解析，遇到时使用硬编码值代替
- 修改扩展后需 `pnpm extension:sync` 同步到安装目录，或重新构建安装包

# Video Tool — 设计文档

## 概述

在 Rust + Tauri 上复刻 Internet Download Manager (IDM) 核心功能，包含 Windows 桌面端和浏览器扩展。同时针对主流视频平台（B站/抖音/小红书/YouTube）提供专门的视频下载能力。

## 技术栈

| 层级 | 技术 |
|------|------|
| 桌面 UI | Tauri 2.x + Vue 3 + Vite + TypeScript |
| 包管理 | pnpm |
| 后端语言 | Rust (tokio async runtime) |
| HTTP 客户端 | reqwest + rustls |
| 数据库 | SQLite (rusqlite) |
| 媒体处理 | ffmpeg (通过 `std::process::Command` 调用) |
| 浏览器扩展 | TypeScript, Manifest V3 |
| 扩展↔桌面通信 | Native Messaging Host (Rust) + 本地 HTTP (axum) |

## 系统架构

```
浏览器扩展 (平台嗅探 + 通用捕获)
  └─ Native Messaging (stdin/stdout)
       └─ NMH (Rust 独立进程)
            └─ HTTP JSON API (localhost:随机端口)
                 └─ Tauri 桌面应用
                      ├─ Rust Backend
                      │   ├─ 下载引擎 (分片下载/断点续传)
                      │   ├─ 任务管理器 (队列/调度)
                      │   ├─ ffmpeg 集成 (HLS/DASH/转码)
                       │   ├─ 平台提取器 (处理各平台URL)
                       │   └─ 本地 HTTP API 服务
                      └─ Vue 3 Frontend
```

## 下载引擎设计

### 核心流程

1. **解析资源**: HEAD 请求获取文件大小、Range 支持、MIME 类型
2. **动态分片**: 按文件大小决定分片数（4-16 片），每片独立 `tokio` 任务
3. **并行下载**: 每片发 `Range: bytes=start-end` 请求，写入 `.part` 临时文件
4. **容错重试**: 连接断开按指数退避重试（最大 8 次，30s 上限）
5. **分片合并**: 所有分片完成后顺序合并到目标文件，校验总大小
6. **断点续传**: `.td` 任务元数据文件记录每片状态（大小/偏移/已下载/状态）
7. **取消清理**: 取消时删除 `.td` 和所有 `.part` 文件

### 关键参数

- 默认分片数: 8（动态调整: <10MB = 2片, 10-100MB = 8片, >100MB = 16片）
- 最大并发连接: 16（全局 Semaphore 控制）
- 重试策略: 指数退避（1s, 2s, 4s, 8s, 16s, 30s cap）
- 下载限速: 令牌桶算法，可配置

### 文件格式

- `.td`: JSON 任务元数据（URL/文件路径/总大小/分片列表/状态/创建时间）
- `.part/{index}.tmp`: 分片临时数据
- 最终文件: 合并后移除以 `.part` 结尾的临时目录

## ffmpeg 集成

ffmpeg 在以下场景使用：

| 场景 | 处理方式 |
|------|---------|
| **HLS (.m3u8) 下载** | 先用 ffmpeg 获取实际媒体分片列表，下载后 ffmpeg 合并为 MP4 |
| **YouTube DASH** | YouTube 将视频和音频分离，分别下载后用 ffmpeg 合并 |
| **B站 flv 转 mp4** | B站部分视频是分段 flv，用 ffmpeg 合并后转码 |
| **格式转换** | 用户可选将下载文件转为指定格式 |

### Rust 集成方式

```rust
use std::process::Command;

fn convert_m3u8_to_mp4(input_url: &str, output_path: &str) -> Result<(), String> {
    let status = Command::new("ffmpeg")
        .args(["-i", input_url, "-c", "copy", output_path, "-y"])
        .status()
        .map_err(|e| format!("ffmpeg not found: {}", e))?;

    if status.success() {
        Ok(())
    } else {
        Err("ffmpeg conversion failed".to_string())
    }
}

fn merge_audio_video(audio_path: &str, video_path: &str, output_path: &str) -> Result<(), String> {
    let status = Command::new("ffmpeg")
        .args([
            "-i", video_path, "-i", audio_path,
            "-c", "copy", output_path, "-y",
        ])
        .status()
        .map_err(|e| format!("ffmpeg not found: {}", e))?;

    if status.success() {
        Ok(())
    } else {
        Err("ffmpeg merge failed".to_string())
    }
}
```

设计考虑:
- 不捆绑 ffmpeg 二进制到安装包，检测系统 `PATH` 中的 ffmpeg
- 若未安装，在 UI 提示用户下载并指引安装
- 后续可选支持自动下载便携版 ffmpeg

## 平台特定视频提取

### YouTube

- **视频结构**: 使用 DASH 流，视频轨道（video only）和音频轨道（audio only）分离
- **提取方式**: 扩展拦截页面请求，从 `/videoplayback` 或 `player_response` 数据中提取各 itag 的 URL
- **下载策略**: 分别下载最佳视频 + 最佳音频，用 ffmpeg 合并
- **备选**: 若用户选择"低质量"，可直接下载 progressive 格式（音视频合一）

### Bilibili (B站)

- **视频结构**: 分段 flv 或 mp4，通过 `api.bilibili.com` 接口获取视频 cid 和下载 URL
- **画质说明**: 下载画质取决于用户在浏览器中当前播放的画质，工具不处理 Cookie/认证注入
- **提取方式**: 扩展从页面获取 `window.__INITIAL_STATE__`（包含视频信息和 cid），或拦截 `/x/player/pagelist` API
- **下载策略**: 获取所有分段 flv URL → 多线程下载各分段 → ffmpeg 合并为 mp4

### 抖音 (Douyin / TikTok)

- **视频结构**: 单 MP4 文件，通过 CDN 分发
- **API 问题**: 
  - 抖音的下载 API 经常变动（`/aweme/v1/play/` 等），签名算法（_signature）反爬严格
  - 简单方案：通过扩展从页面 DOM 中提取视频元素 src（`<video>` 的 src 属性）
  - 优点是纯前端方式，无需 API 签名
- **提取方式**: 扩展扫描页面中 video 标签的 src 属性，或捕获播放器的网络请求
- **下载策略**: 直接单文件下载（抖音视频通常不分片）

### 小红书 (Xiaohongshu)

- **视频结构**: 单 MP4 或 M3U8 流，通过 `sns-video-bd.xhscdn.com` 等 CDN 分发
- **提取方式**: 
  - 从页面 DOM 中提取 video 标签 src
  - 或从 `window.__INITIAL_STATE__` 解析视频 URL
  - 笔记中的图片可从页面直接抓取
- **下载策略**: 视频 → 单文件下载；图片 → 批量下载

### 平台嗅探的结构化设计

浏览器扩展中，各平台探测器是独立模块：

```
extension/src/detectors/
├── youtube.ts      # YouTube 视频检测
├── bilibili.ts     # B站视频检测
├── douyin.ts       # 抖音视频检测
├── xiaohongshu.ts  # 小红书检测
└── generic.ts      # 通用视频/链接检测
```

各探测器实现统一接口：

```typescript
interface SiteDetector {
  name: string
  hostnames: string[]
  detect(): DownloadCandidate[]
}
```

### 核心策略：扩展侧拦截 API 获取直链

参考旧项目的经验，各平台的**视频直链通过浏览器扩展拦截 API 请求直接获取**，桌面端不做反爬对抗：

| 平台 | 扩展拦截策略 |
|------|------------|
| YouTube | 从 `ytInitialPlayerResponse` 提取 `streamingData.formats` 中的 `url` |
| Bilibili | 从 `window.__INITIAL_STATE__` 提取 aid/cid，或直接捕获视频元素 |
| 抖音 | Hook fetch 拦截 `/aweme/v*/web/aweme/detail`，从 `play_addr.url_list` 获取直链 |
| 小红书 | Hook fetch 拦截 `/api/sns/web/v1/feed`，从 `media.stream.h264[].masterUrl` 获取 |
| 通用 | 检测 `<video>`/`<audio>` 标签 src、`.m3u8`/`.mpd` 链接、可下载扩展名 |

### 平台路由（桌面端）

桌面端 Rust 根据 URL 或 platform 标记路由到对应处理逻辑：

```
create_task(url)
  → detect_platform(url)  # 从 domain 识别平台
  → 直链（.mp4/.ts 等）→ reqwest 分片下载
  → DASH 流（YouTube/B站）→ 提取器解析 DASH → 分别下载 video+audio → ffmpeg 合并
  → HLS 流（.m3u8）→ ffmpeg 下载并合并
```

### 平台特定处理

**Bilibili：**
- 扩展提取 `__INITIAL_STATE__` 中的 `aid`/`cid`，发送到桌面端
- 桌面端调 `api.bilibili.com/x/player/playurl?avid={aid}&cid={cid}` 获取 DASH 流
- 解析返回的 `data.dash.video[]` 和 `data.dash.audio[]`，选择最佳码率
- 分别下载 video only + audio only 流 → ffmpeg `-c copy` 合并为 MP4
- Cookie 说明：未登录最高 480p。本工具不做 Cookie 注入，画质取决于 API 返回

**抖音：**
- 扩展 hook fetch → 拦截到 `play_addr.url_list[0]` 直接发送到桌面端
- 桌面端收到的是最终直链（.mp4），直接 reqwest 下载
- 无需 X-Bogus 签名，无需 API 调用，无需 Cookie

**小红书：**
- 扩展 hook fetch → 拦截 API 响应，从 `media.stream.h264[]` 的 `masterUrl` 提取直链
- 桌面端收到直链直接 reqwest 下载
- 网页降级：扩展也可从 DOM `<video>` 标签 src 或 `__INITIAL_STATE__` 提取

## 浏览器扩展设计

### Content Script

- 注入所有页面，根据域名分发到对应 `SiteDetector`
- **关键能力 - Hook Fetch/XHR**：拦截平台 API 请求，从响应 JSON 中提取真实视频直链
- 通用检测（回退到平台检测之后）:
  - `<video>`/`<audio>` 标签的 src 和 source 子元素
  - 检测 HLS (`.m3u8`) 和 DASH (`.mpd`)
  - 正则匹配可下载文件扩展名
- 在可下载元素旁注入浮动按钮

### Service Worker

- 通过 `chrome.runtime.connectNative` 与 NMH 建立持久连接
- 维护活跃下载 URL 集合，去重
- 响应 Content Script 消息，转发给桌面端
- 处理浏览器内建下载拦截（`declarativeNetRequest`）

### Popup

- 快速显示最近捕获的下载链接
- 一键发送到桌面端

## NMH (Native Messaging Host)

- Rust 独立二进制，由浏览器按 Manifest 启动
- stdin/stdout 4字节长度头 + UTF-8 JSON 协议
- 转发消息到 Tauri 后端的本地 HTTP API
- 支持: 新增下载 / 查询状态 / 唤醒桌面端

## 桌面端 UI

### 布局（与 IDM 一致的三分区布局）

- **左侧**: 分类树（全部/下载中/已完成/暂停/失败/队列/历史）
- **中间**: 任务列表表格（状态|文件名|大小|进度|速度|剩余时间）
- **底部/右侧**: 详情面板（选中任务时展开，URL/保存路径/分片信息/日志/平台图标）
- **顶部**: 菜单栏 + 工具栏

### 组件树

```
App.vue
├── MenuBar.vue
├── ToolBar.vue
├── MainLayout.vue
│   ├── CategoryTree.vue (左侧)
│   ├── DownloadTable.vue (中间)
│   │   └── DownloadRow.vue
│   └── DetailPanel.vue (底部/右侧)
├── StatusBar.vue
├── AddDownloadDialog.vue
└── SettingsDialog.vue
```

### 主题系统

- **默认主题**: Anthropic 红橙色系为主色调
- 亮色/暗色双主题
- 用户可自定义: 主色/背景色/文字色/圆角/间距
- 配置存储在 SQLite 中

### 交互

- 系统托盘图标（最小化到托盘，右键菜单: 显示/暂停全部/退出）
- 系统通知（下载完成/失败）
- 拖拽 URL 到窗口自动添加下载
- 剪贴板监控（可选，自动捕获复制的 URL）

## 数据库设计 (SQLite)

```sql
CREATE TABLE tasks (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    url TEXT NOT NULL,
    filename TEXT NOT NULL,
    save_path TEXT NOT NULL,
    total_size INTEGER DEFAULT 0,
    downloaded_size INTEGER DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'pending',
    segments INTEGER DEFAULT 8,
    mime_type TEXT,
    platform TEXT,               -- youtube/bilibili/douyin/xiaohongshu/generic
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    completed_at TEXT,
    error_message TEXT
);

CREATE TABLE segments (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    task_id INTEGER NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    index INTEGER NOT NULL,
    start_offset INTEGER NOT NULL,
    end_offset INTEGER NOT NULL,
    downloaded INTEGER DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'pending',
    retry_count INTEGER DEFAULT 0
);

CREATE TABLE settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
```

## 目录结构

```
video-tool/
├── src-tauri/
│   ├── src/
│   │   ├── main.rs
│   │   ├── download/
│   │   │   ├── mod.rs
│   │   │   ├── engine.rs
│   │   │   ├── segment.rs
│   │   │   └── merge.rs
│   │   ├── extractor/         # 平台视频提取器
│   │   │   ├── mod.rs
│   │   │   ├── youtube.rs
│   │   │   ├── bilibili.rs
│   │   │   ├── douyin.rs
│   │   │   ├── xiaohongshu.rs
│   │   │   └── generic.rs
│   │   ├── media/
│   │   │   ├── mod.rs
│   │   │   └── ffmpeg.rs      # ffmpeg 封装
│   │   ├── task/
│   │   │   ├── mod.rs
│   │   │   ├── manager.rs
│   │   │   └── store.rs
│   │   ├── api/
│   │   │   ├── mod.rs
│   │   │   └── server.rs
│   │   └── system/
│   │       ├── mod.rs
│   │       ├── tray.rs
│   │       └── notify.rs
│   ├── Cargo.toml
│   └── tauri.conf.json
├── src/
│   ├── components/
│   │   ├── MenuBar.vue
│   │   ├── ToolBar.vue
│   │   ├── CategoryTree.vue
│   │   ├── DownloadTable.vue
│   │   ├── DownloadRow.vue
│   │   ├── DetailPanel.vue
│   │   ├── StatusBar.vue
│   │   ├── AddDownloadDialog.vue
│   │   └── SettingsDialog.vue
│   ├── stores/
│   │   └── download.ts
│   ├── styles/
│   │   ├── theme.css
│   │   └── variables.css
│   ├── App.vue
│   └── main.ts
├── extension/
│   ├── manifest.json
│   ├── src/
│   │   ├── content.ts
│   │   ├── service.ts
│   │   ├── popup.ts
│   │   ├── popup.html
│   │   └── detectors/        # 平台检测器
│   │       ├── youtube.ts
│   │       ├── bilibili.ts
│   │       ├── douyin.ts
│   │       ├── xiaohongshu.ts
│   │       └── generic.ts
│   └── icons/
├── nmh/
│   ├── src/main.rs
│   ├── Cargo.toml
│   └── manifest.chrome.json
├── package.json
├── pnpm-lock.yaml
└── vite.config.ts
```

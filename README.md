# VideoTool

IDM 风格视频下载管理器，支持 YouTube / Bilibili / 抖音 / 小红书。

**技术栈：** Rust + Tauri 2.x + Vue 3 + Vite + Pinia + Chrome Extension MV3

## 功能

- 多平台视频检测与下载（YouTube / Bilibili / 抖音 / 小红书 / 通用网页）
- 分段下载 + 断点续传 + 并发
- ffmpeg 自动合并（HLS→MP4 / YouTube DASH / B站 FLV 拼接）
- 本地 HTTP API（端口动态分配，供浏览器扩展通信）
- 系统托盘（关闭→隐藏，右键菜单控制）
- Chrome 浏览器扩展（自动检测页面下载候选，浮动按钮一键下载）
- Vue 3 UI（三分区布局：分类树 / 下载列表 / 详情面板）
- Native Messaging Host（浏览器扩展与桌面端通信）
- 浏览器集成自动检测（启动时自动更新扩展版本）

## 目录结构

```text
├── src/                        # Vue 3 前端
│   ├── components/             # 11 个 UI 组件
│   ├── stores/                 # Pinia 状态管理
│   ├── styles/                 # 主题 CSS
│   ├── App.vue                 # 主布局（三分区）
│   └── router.ts               # 路由
├── src-tauri/                  # Rust 后端
│   └── src/
│       ├── download/           # 下载引擎（engine/segment/merge/manager）
│       ├── extractor/          # 平台提取器（youtube/bilibili/douyin/xiaohongshu/generic）
│       ├── task/               # SQLite 持久化
│       ├── media/              # ffmpeg 封装（HLS→MP4 / 音视频合并 / 分片拼接）
│       ├── api/                # 本地 HTTP API（axum）
│       ├── system/             # 系统托盘
│       ├── lib.rs              # Tauri 入口 + IPC 命令
│       └── main.rs             # 启动入口
├── extension/                  # Chrome 浏览器扩展 MV3
│   └── src/
│       ├── platforms/          # 平台检测器（bilibili/douyin/xiaohongshu/youtube）
│       ├── content.ts          # Content Script（浮动下载按钮）
│       ├── service.ts          # Service Worker（Native Messaging + HTTP API）
│       └── popup.ts            # 弹出面板
├── nmh/                        # Native Messaging Host（Rust 二进制）
├── ffmpeg/                     # ffmpeg.exe + ffprobe.exe + yt-dlp.exe（捆绑）
├── scripts/                    # 构建脚本
│   ├── build-release.ps1       # 一键打包发布版
│   └── prepare-browser-assets.ps1  # 准备浏览器扩展资源
└── release/                    # 打包输出目录
```

## 开发启动

### 前置依赖

- Rust 1.70+（推荐 1.94+）
- Node.js 18+ + pnpm 8+
- ffmpeg（已捆绑在 `ffmpeg/` 目录）

### 启动开发模式

```bash
# 安装前端依赖
pnpm install

# 启动 Tauri 开发模式（自动启动 Vite 前端）
pnpm tauri dev
```

### 仅启动前端（不连接 Tauri）

```bash
pnpm dev
```

### 构建发布版

```bash
pnpm build:release
```

发布版安装包生成在项目根目录的 `release/` 文件夹下：

```text
release/
├── VideoTool-1.0.0/
│   ├── VideoTool_1.0.0_x64-setup.exe    # NSIS 安装包（中/英文）
│   ├── VideoTool_1.0.0_x64_zh-CN.msi    # MSI 安装包（中文）
│   └── Extension/                        # 浏览器扩展文件夹
├── VideoTool-1.0.0.zip                   # 完整包（安装包 + 扩展）
└── VideoTool-1.0.0-extension.zip         # 仅扩展
```

### 运行 Rust 测试

```bash
cd src-tauri && cargo test
```

## 浏览器扩展

### 安装（开发模式）

1. 构建扩展：

   ```bash
   cd extension
   pnpm install
   pnpm build
   ```

2. 打开 Chrome → `chrome://extensions`
3. 开启"开发者模式" → "加载已解压的扩展"
4. 选择 `extension/` 目录

### 通信方式

扩展通过 Native Messaging Host（`nmh/`）或直接调用桌面端 HTTP API 发送下载请求。API 端口由 Tauri 启动时写入临时文件 `%TEMP%/video-tool-port.txt`。

### 平台支持

| 平台 | 检测器 | 提取器 |
|------|--------|--------|
| YouTube | `youtube-main.ts` | `youtube.rs` |
| Bilibili | `bilibili-main.ts` | `bilibili.rs` |
| 抖音 | `douyin-main.ts` | `douyin.rs` |
| 小红书 | `xiaohongshu-main.ts` | `xiaohongshu.rs` |
| 通用网页 | `content.ts` | `generic.rs` |

## 架构

```
Chrome Extension → Native Messaging Host (nmh) → HTTP API (axum) → Tauri Rust backend → SQLite
                    ↓
              Direct HTTP API call (fallback)
```

### 数据存储

- SQLite 数据库：`%APPDATA%\VideoTool\tasks.db`
- 浏览器扩展：`%LOCALAPPDATA%\VideoTool\Extension\`
- Native Messaging Host：`%LOCALAPPDATA%\VideoTool\NativeMessagingHosts\`

## License

MIT

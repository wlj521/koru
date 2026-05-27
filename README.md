# Video Tool

IDM 风格视频下载管理器，支持 YouTube / Bilibili / 抖音 / 小红书。

**技术栈:** Rust + Tauri 2.x + Vue 3 + Vite + Pinia + Chrome Extension MV3

## 功能

- 多平台视频检测与下载（YouTube / Bilibili / 抖音 / 小红书 / 通用网页）
- 分段下载 + 断点续传 + 并发
- ffmpeg 自动合并（HLS→MP4 / YouTube DASH / B站 FLV 拼接）
- 本地 HTTP API（端口动态分配，供浏览器扩展通信）
- 系统托盘（关闭→隐藏，右键菜单控制）
- Chrome 浏览器扩展（自动检测页面下载候选，浮动按钮一键下载）
- Vue 3 UI（三分区布局：分类树 / 下载列表 / 详情面板）

## 目录结构

```text
├── src/                    # Vue 3 前端
│   ├── components/         # 7 个 UI 组件
│   ├── stores/             # Pinia 状态管理
│   ├── styles/             # 主题 CSS（Anthropic 红橙色系）
│   ├── App.vue             # 主布局（三分区）
│   ├── main.ts             # 入口
│   └── router.ts           # 路由
├── src-tauri/              # Rust 后端
│   └── src/
│       ├── download/       # 下载引擎（engine/segment/merge/manager）
│       ├── extractor/      # 平台提取器（youtube/bilibili/douyin/xiaohongshu/generic）
│       ├── task/           # SQLite 持久化
│       ├── media/          # ffmpeg 封装
│       ├── api/            # 本地 HTTP API
│       ├── system/         # 系统托盘
│       ├── lib.rs          # Tauri 入口 + IPC 命令
│       └── main.rs         # 启动入口
├── extension/              # Chrome 浏览器扩展 MV3
│   └── src/
│       ├── detectors/      # 平台检测器
│       ├── content.ts      # Content Script（浮动按钮）
│       ├── service.ts      # Service Worker
│       ├── popup.ts        # 弹出面板
│       └── popup.html
├── nmh/                    # Native Messaging Host
│   └── src/main.rs
└── ffmpeg/                 # ffmpeg.exe + ffprobe.exe（捆绑）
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
cd src-tauri
cargo tauri dev
# 或在项目根目录：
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
- `Video Tool_1.0.0_x64-setup.exe` — NSIS 安装包（推荐，支持中/英文切换）
- `Video Tool_1.0.0_x64_zh-CN.msi` — MSI 安装包（中文）
- `VideoTool-1.0.0/` — 浏览器扩展文件夹
- `VideoTool-1.0.0-package.zip` — 扩展 zip 包

### 运行 Rust 测试

```bash
cd src-tauri
cargo test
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

## 配置

SQLite 数据库文件位于：`%APPDATA%/com.videotool.app/video-tool.db`

存储三张表：

- `tasks` — 下载任务
- `segments` — 分片信息
- `settings` — 用户设置

## 测试

```bash
# Rust 后端测试（23 个测试）
cd src-tauri && cargo test

# 前端构建检查
pnpm build

# 扩展 TypeScript 编译检查
cd extension && pnpm build
```

## License

MIT

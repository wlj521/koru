# Video Tool 执行路线图

## 前置准备

```bash
# 1. 确认工具链
rustc --version          # 需 ≥1.77
cargo --version
pnpm --version           # 需 ≥8
ffmpeg -version          # 需在 PATH 中

# 2. 安装 Tauri CLI
cargo install tauri-cli --version "^2"

# 3. 创建项目（用当前文件夹名 video-tool）
cd D:\code\web-project\video-tool
pnpm create tauri-app ./ --template vue-ts
```

验证：运行 `cargo tauri dev` → 看到 Vue 默认页面

---

## 阶段一：下载引擎（纯 Rust，可独立测试）

### 1.1 核心类型 + HEAD 请求
```
src-tauri/src/download/types.rs     # DownloadTask, Segment, FileInfo 等
src-tauri/src/download/engine.rs    # get_file_info() - HEAD 请求
src-tauri/src/download/mod.rs
```
验证：`cargo test test_get_file_info` → PASS

### 1.2 单分片下载
```
src-tauri/src/download/segment.rs   # download_segment() - Range 请求 + 重试
```
验证：`cargo test test_download_segment` → PASS

### 1.3 分片合并 + 多片调度
```
src-tauri/src/download/merge.rs     # merge_segments()
src-tauri/src/download/manager.rs   # calc_segments() + start_download()
```
验证：`cargo test` → 所有测试 PASS

---

## 阶段二：持久化 + 媒体处理

### 2.1 SQLite 存储
```
src-tauri/src/task/store.rs     # TaskStore: CRUD 任务
```
验证：`cargo build` → 编译成功

### 2.2 ffmpeg 封装
```
src-tauri/src/media/ffmpeg.rs   # Ffmpeg struct
                                # convert_m3u8_to_mp4()
                                # merge_audio_video()
                                # concat_segments()
```
验证：`cargo build` → 编译成功（ffmpeg 集成测试需要手动验证）

---

## 阶段三：平台提取器

### 3.1 YouTube + Bilibili
```
src-tauri/src/extractor/youtube.rs    # 解析 ytInitialPlayerResponse → DASH URL
src-tauri/src/extractor/bilibili.rs   # 调 B站 API → DASH 流 → 选最佳音视频
```
验证：`cargo test extractor` → PASS

### 3.2 抖音 + 小红书 + 通用
```
src-tauri/src/extractor/douyin.rs       # HTML 回退解析（扩展会拦截 API 直链）
src-tauri/src/extractor/xiaohongshu.rs  # DOM 回退 + API 响应解析
src-tauri/src/extractor/generic.rs      # 扩展名检测 / HLS / DASH 检测
```
验证：`cargo test extractor` → PASS

---

## 阶段四：后端 API + Tauri 绑定

### 4.1 本地 HTTP 服务
```
src-tauri/src/api/server.rs   # axum: /health /tasks /download
```
验证：启动后 `curl http://127.0.0.1:17320/health` → "ok"

### 4.2 Tauri IPC 命令
```
src-tauri/src/main.rs    # fetch_file_info / create_task / list_tasks / delete_task / check_ffmpeg
```
验证：`cargo build` → 编译成功

---

## 阶段五：Vue UI

### 5.1 基础框架
```
src/main.ts            # Pinia + Router
src/styles/            # Anthropic 红色主题（亮/暗）
src/stores/download.ts # 下载状态管理
```
验证：`pnpm build` → 构建成功

### 5.2 全部组件
```
src/components/
├── ToolBar.vue          # 新建 / 开始 / 暂停 / 删除
├── CategoryTree.vue     # 全部 / 下载中 / 已完成 / 暂停 / 失败
├── DownloadTable.vue    # 表格列表
├── DownloadRow.vue      # 单行（进度条/文件名/大小）
├── DetailPanel.vue      # 底部详情
├── StatusBar.vue        # 状态栏
├── AddDownloadDialog.vue
└── SettingsDialog.vue
```
验证：`cargo tauri dev` → 看到完整的 IDM 三分区布局

---

## 阶段六：系统集成

### 6.1 系统托盘
```
src-tauri/src/system/tray.rs   # 最小化到托盘 / 右键菜单 / 关闭到托盘
```
验证：关闭窗口 → 图标在系统托盘 → 右键"显示"恢复

---

## 阶段七：浏览器扩展

### 7.1 平台检测器
```
extension/src/detectors/
├── youtube.ts       # ytInitialPlayerResponse 解析
├── bilibili.ts      # __INITIAL_STATE__ 提取
├── douyin.ts        # DOM + parseDouyinResponse()
├── xiaohongshu.ts   # DOM + parseXiaohongshuResponse()
├── generic.ts       # interface + 通用检测
```
验证：`cd extension && npx tsc --noEmit` → 编译成功

### 7.2 Content Script
```
extension/src/content.ts   # fetch hook + DOM 检测 + 浮动按钮
```
验证：`npx tsc` → 编译成功

### 7.3 Service Worker + Popup
```
extension/src/service.ts   # Native Messaging 连接
extension/src/popup.ts     # 弹出窗口
extension/src/popup.html
```
验证：`npx tsc` → 编译成功

---

## 阶段八：Native Messaging Host

### 8.1 NMH 通信桥梁
```
nmh/src/main.rs           # stdin/stdout → HTTP 转发到 Tauri
nmh/manifest.chrome.json  # 浏览器注册
nmh/install.ps1           # 安装脚本
```
验证：`cd nmh && cargo build --release` → 编译成功

---

## 阶段九：端到端验证

```bash
# 1. 启动桌面端
cd D:\code\web-project\video-tool
cargo tauri dev

# 2. 安装浏览器扩展
# Chrome → 扩展管理 → 加载已解压 → 选择 extension/dist/

# 3. 注册 NMH
.\nmh\install.ps1

# 4. 测试流程
# 打开 B站/抖音/YouTube 页面 → 看到浮动按钮
# 点击下载 → 桌面端收到任务 → 开始下载 → 进度更新
```

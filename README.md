# Koru

IDM 风格视频下载管理器，支持 YouTube / Bilibili / 抖音 / 小红书。

技术栈：Rust + Tauri 2.x + Vue 3 + Vite + Pinia + Chrome Extension MV3

## 开发

```bash
# 启动完整应用（前端 + Rust 后端）
pnpm tauri dev

# 仅启动前端（浏览器预览）
pnpm dev
```

## 构建

```bash
# 生产构建（输出到 release/）
pnpm build:release

# 前端类型检查
npx vue-tsc --noEmit

# Rust 测试
cd src-tauri && cargo test

# Rust 代码检查
cd src-tauri && cargo clippy

# Native Messaging Host 构建
cd nmh && cargo build --release
```

## Chrome 扩展

```bash
# 仅构建扩展
pnpm extension:build

# 构建并同步到本地安装目录
pnpm extension:sync

# 打包扩展（用于插件市场发布）
powershell -ExecutionPolicy Bypass -File scripts/pack-extension.ps1
```

- 扩展安装路径：`%LOCALAPPDATA%\Koru\Extension\`
- 打包输出：`release/koru-extension-{版本号}.zip`

## 项目结构

```
src-tauri/          # Rust 后端
  src/
    download/       # 下载引擎
    task/           # SQLite 持久化
    media/          # ffmpeg 封装
    api/            # 本地 HTTP API (axum)
    system/         # 系统托盘
    lib.rs          # Tauri 入口 + bilibili DASH 解析
    main.rs         # 启动入口

src/                # Vue 3 前端
  components/       # UI 组件
  composables/      # 共享组合式函数
  stores/           # Pinia 状态管理
  styles/           # CSS 主题变量

extension/          # Chrome 扩展 MV3
  src/
    platforms/      # 平台检测器
    content.ts      # Content Script
    service.ts      # Service Worker
    popup.ts/html   # 弹出面板
```

## 授权码生成

仅仓库所有者使用，用于给付费用户生成激活码。

```bash
# 一键生成激活码（自动用当前时间作为订单号）
powershell -File gen-license.ps1

# 手动指定订单号
cd src-tauri && cargo run --bin license-gen -- issue --private ../license-private.key --order 订单号
```

- 私钥文件：`license-private.key`（勿泄露）
- 激活码格式：`KORU1.xxx.yyy`，发给用户粘贴到设置 > 授权 即可激活
- 安装包不包含私钥和发码工具

## 技术说明

- 包管理器：pnpm
- ffmpeg 捆绑在 `ffmpeg/` 目录
- 扩展修改后需 `pnpm extension:sync` 同步到安装目录
- SQLite 数据库位于 `%APPDATA%\Koru\tasks.db`
- HTTP API 端口写入 `%TEMP%\koru-port.txt`

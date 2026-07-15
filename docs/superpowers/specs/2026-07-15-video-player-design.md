# Video Player Design Spec

## Overview

为 Koru 桌面视频下载管理器添加独立视频播放器，支持播放已下载的视频文件（mp4/mkv/webm），包含全屏、字幕、画中画、截图功能。在下载列表中右键视频文件即可打开播放器。

## Scope

### In Scope

- 独立视频播放器窗口（与现有音频播放器分离）
- 共享播放组件提取（PlayButton、ProgressBar、VolumeControl、PlaylistPanel）
- 下载列表右键菜单"播放"选项
- 基础播放控制：播放/暂停、进度条、音量、播放速度
- 全屏播放（双击切换 / 按钮切换）
- 画中画 (PiP) 浮窗
- SRT/VTT 字幕加载与显示
- 视频截图保存

### Out of Scope

- 在线链接视频播放（后续扩展）
- 系统级右键菜单集成（Windows Explorer 集成）
- 视频缩略图/封面提取（非必要）
- 视频转码/格式转换（已有 media tools 处理）

## Architecture

### Component Structure

```
src/components/
├── player/                    # 共享播放组件
│   ├── PlayButton.vue         # 播放/暂停按钮
│   ├── ProgressBar.vue        # 进度条
│   ├── VolumeControl.vue      # 音量控制（含滑块）
│   ├── PlaylistPanel.vue      # 播放列表
│   └── PlaybackSpeed.vue      # 播放速度选择器
├── audio-player/              # 音频播放器（现有，使用共享组件）
│   └── PlayerWindow.vue
└── video-player/              # 视频播放器（新增）
    ├── VideoPlayerWindow.vue  # 视频弹窗主组件
    ├── VideoControls.vue      # 视频控制栏（截图/全屏/PiP 按钮）
    └── SubtitleTrack.vue      # 字幕轨道管理
```

### Backend Changes

- `src-tauri/src/player/commands.rs` 新增 `open_video_player` 命令
  - 查询任务文件路径、格式、字幕信息
  - 校验文件存在性
  - 返回 `VideoPlayerInfo { path, format, subtitles: Vec<SubtitleInfo> }`
- 新增 `list_video_tasks` 命令（支持 mp4/mkv/webm 扩展名）
- `src-tauri/src/api/server.rs` 无需改动（已有 Range 请求支持）

### Data Flow

1. 用户在 `DownloadTable.vue` 右键视频任务 → 点击"播放"
2. 前端调用 `open_video_player` Tauri command（传入 task_id）
3. Rust 返回 `VideoPlayerInfo`
4. 前端创建 `WebviewWindow`，通过 URL 参数传递数据
5. `VideoPlayerWindow.vue` 通过 serve 端点加载视频
6. 字幕文件通过 `/serve/{task_id}/subtitles/{lang}.vtt` 加载

## UI Design

### 视频播放器窗口布局

```
┌──────────────────────────────────────────────┐
│  ┌────────────────────────────────────────┐  │
│  │                                        │  │
│  │           视频画面区域                   │  │
│  │         （object-fit: contain）          │  │
│  │                                        │  │
│  │         ┌──────────────────┐           │  │
│  │         │   字幕文字（底部） │           │  │
│  │         └──────────────────┘           │  │
│  └────────────────────────────────────────┘  │
│  ───────────── 进度条 ────────────────────── │
│  ▶ ⏸   0:32 / 5:12   🔊 ━━━●━━   1x   📷  │
│  └──────────────────────────────────────────┘│
└──────────────────────────────────────────────┘
```

### 窗口参数

| 参数 | 值 |
|---|---|
| 默认尺寸 | 960×600 |
| 最小尺寸 | 640×480 |
| 可拖拽调整 | 是 |

### 控制栏行为

- 鼠标静止 3 秒后自动隐藏
- 鼠标移动重新显示
- 全屏时保留控制栏，同样自动隐藏

### 音频 vs 视频播放器对比

| | 音频播放器 | 视频播放器 |
|---|---|---|
| 窗口大小 | 700×440 | 960×600 |
| 主视觉区 | 170×170 专辑封面 | 视频画面全宽 |
| 控制栏 | 播放/暂停/上一首/下一首/随机/循环 | 播放/暂停/进度/音量/字幕/全屏/PiP/截图 |
| 播放列表 | 右侧固定面板 | 底部可收起面板或侧边栏 |

## Features

### 基础播放控制

- 复用共享组件：PlayButton、ProgressBar、VolumeControl
- 新增 PlaybackSpeed 组件（0.5x / 0.75x / 1x / 1.25x / 1.5x / 2x）
- 快捷键：空格 播放/暂停，← → seek 5秒，↑ ↓ 音量±5%，M 静音，N/P 上下曲，S 切换速度

### 全屏播放

- 使用 Tauri 窗口 API `appWindow.setFullscreen(true)`
- 双击视频画面切换全屏
- 全屏时隐藏标题栏，控制栏保留但自动隐藏
- Esc 键退出全屏

### 画中画 (PiP)

- 使用浏览器原生 `video.requestPictureInPicture()` API
- PiP 浮窗约 320×180，可拖拽
- 主窗口关闭时 PiP 继续播放
- 点击 PiP 小窗回到主窗口

### 字幕支持

- `<track>` 元素加载 SRT/VTT
- 右键菜单选择字幕轨道（来源：下载任务的 `subtitle_urls` 字段）
- 支持开关字幕
- 支持字幕大小调整（小/中/大）
- 字幕通过 `/serve/{task_id}/subtitles/{lang}.vtt` 加载

### 视频截图

- 通过 `<canvas>` 捕获当前视频帧：`canvas.drawImage(video, ...)`
- `canvas.toBlob()` 导出为 PNG
- Tauri `save` dialog 保存到用户选择位置
- 截图快捷键：C

## Error Handling

- 文件不存在：弹出错误提示，关闭播放器窗口
- 格式不支持：提示"无法播放此格式"，列出支持的格式
- 字幕加载失败：静默失败，字幕菜单中不显示该轨道
- 截图失败：提示保存失败原因

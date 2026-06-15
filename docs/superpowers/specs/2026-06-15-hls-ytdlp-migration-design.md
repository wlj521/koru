# HLS (m3u8) 下载迁移至 yt-dlp 设计方案

## 背景

自研 HLS 引擎（`hls.rs`）支持 12 线程并发下载分片 + ffmpeg 解密/合并，但存在维护成本高、加密流需额外 ffmpeg 步骤、Live 流不兼容等问题。yt-dlp 已作为项目依赖存在（用于 YouTube 下载），经过对比，决定将 m3u8 下载全面迁移至 yt-dlp。

## 目标

1. 所有 m3u8/HLS 任务由 yt-dlp 处理
2. 不修改现有的 `ytdlp.rs`（YouTube 下载专用）
3. 不修改 Chrome 扩展
4. 保留 `hls.rs` 作为备份代码

## 检测逻辑

`is_hls_task()` 保持不变，两者择一即认为 m3u8：
- URL 含 `.m3u8` 或 `/m3u8/`
- 数据库 `mime_type` 字段含 `mpegurl`（由 `create_task` 内部 HEAD 请求获取 Content-Type 填充）

## 新文件 `hls_ytdlp.rs`

### 函数接口

```rust
pub(crate) fn is_hls_task(task: &TaskRow) -> bool

pub(crate) async fn download_hls_with_ytdlp(
    state: &AppState,
    task: &TaskRow,
    destination: &Path,
    cancel: Arc<AtomicBool>,
) -> Result<DownloadResult, String>
```

### yt-dlp 参数

```
yt-dlp --no-playlist --no-warnings --newline
       --concurrent-fragments 12
       --retries 10 --fragment-retries 10
       --ffmpeg-location <ffmpeg_path>
       --merge-output-format mp4
       --referer <task.referer>    (条件：存在且非空)
       --proxy <proxy_url>         (条件：系统配置了代理)
  -o   <destination>
       <task.url>
```

参数说明：

| 参数 | 作用 |
|------|------|
| `--no-playlist` | 只下载单条流，不展开列表 |
| `--no-warnings` | 减少干扰输出 |
| `--newline` | 进度行用换行分隔（方便逐行解析） |
| `--concurrent-fragments 12` | 12 线程并发下载分片 |
| `--retries 10` | 任务重试 10 次 |
| `--fragment-retries 10` | 单分片重试 10 次 |
| `--ffmpeg-location` | ffmpeg 路径（用于解密 + 转封装） |
| `--merge-output-format mp4` | 最终输出保证为 MP4 |

### 进度报告

m3u8 只有单轨（无视频/音频分离），进度解析比 YouTube 双轨简单。

解析 stderr 行格式：
```
[download]  45.3% of ~300.00MiB at 5.00MiB/s ETA 01:00
```
提取 `percent` + `total`，每 350ms 写入 `DownloadProgress`：
```rust
DownloadProgress {
    total_bytes,
    downloaded_bytes,
    percent,
    phase: "downloading",
    message: "45.3%",
    ..Default::default()
}
```

合并阶段：yt-dlp 输出 `[Merger]` 或 `[ffmpeg]` 行时，阶段切换为 `"merging"`。

### 暂停/取消

与现有机制一致：
- 主循环 `try_wait()` + 250ms 轮询
- 检测到 `cancel.load()` → `child.kill()` → `DownloadResult::Paused`

### 最终处理

- `resolve_output_file_size(destination)` 获取最终文件大小
- 更新 SQLite `downloaded_size`
- 返回 `DownloadResult::Completed(size)`

## 改动文件

| 文件 | 改动 |
|------|------|
| `download/mod.rs` | + `pub mod hls_ytdlp;` |
| `download/engine.rs` | 路由：`hls::download_hls_with_ffmpeg` → `hls_ytdlp::download_hls_with_ytdlp` |
| `download/hls_ytdlp.rs` | 新增（~120 行） |
| `download/hls.rs` | 不动 |

## 错误处理

- yt-dlp 子进程退出码非 0 → 读取 stderr 中的错误信息 → `Err(format!("yt-dlp failed: ..."))`
- yt-dlp 找不到 → `Err("yt-dlp not found")`（复用 `find_yt_dlp_binary`）
- 超时/被杀 → 返回 `DownloadResult::Paused`

## 不做的事项

| 事项 | 原因 |
|------|------|
| 修改 `ytdlp.rs` | YouTube 下载独立文件，各管各的 |
| 修改扩展 | 明确不碰 |
| 删除 `hls.rs` | 备份代码，降低风险 |
| 自实现 AES-128 解密 | yt-dlp 内置 |
| 分片级进度展示 | yt-dlp 百分比精度已足够 |

## 验证

构建通过后：
1. 用含 `.m3u8` 的 URL 创建一个任务 → 确认调 yt-dlp 而非自研引擎
2. 用无 `.m3u8` 后缀但有正确 Content-Type 的 URL 创建任务 → 同上
3. 确认暂停/取消正常结束子进程
4. 确认输出文件为 .mp4

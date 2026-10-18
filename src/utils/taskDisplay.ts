import type { TaskRow, TaskStatus } from '../stores/download'

/**
 * 状态文案与进度计算的唯一实现。
 *
 * 原先列表行、详情面板、进度窗各写一套：新增状态（如 merging）时漏改一处，
 * 就会出现"列表显示下载中、详情显示失败"这种静默不一致。
 */
export const STATUS_LABEL: Record<TaskStatus, string> = {
  pending: '等待中',
  downloading: '下载中',
  paused: '已暂停',
  completed: '已完成',
  failed: '失败',
}

export function statusLabel(status: TaskStatus): string {
  return STATUS_LABEL[status] ?? status
}

// 状态角标只有 160px 且单行省略，长错误塞进去就变成 "media request failed: e…"，
// 等于没告诉用户任何东西。所以：角标放一个能看懂的短标签，完整原因单独换行显示。
export function failureTag(message: string): string {
  if (!message) return '下载失败'
  if (message.includes('连接被拒绝')) return '连接被拒绝'
  if (message.includes('连接超时')) return '连接超时'
  if (message.includes('域名解析失败')) return 'DNS 解析失败'
  if (message.includes('TLS 握手失败')) return '证书/代理握手失败'
  if (message.includes('连接被中断')) return '连接被中断'
  const http = /got HTTP (\d{3})/.exec(message)
  if (http) return `HTTP ${http[1]}`
  return '下载失败'
}

/** 进度窗用的完整状态文案（含合并/处理阶段）。 */
export function progressStatusText(task: TaskRow | null): string {
  if (!task) return '等待下载'
  if (task.status === 'downloading') {
    if (task.merge_phase === 'merging') return '正在合并音视频'
    if (task.merge_phase === 'processing') return '正在处理音频'
    return '正在接收数据'
  }
  if (task.status === 'paused') return '已暂停'
  if (task.status === 'completed') return '下载完成'
  if (task.status === 'failed') return failureTag(task.error_message || '')
  return '等待下载'
}

/**
 * 进度百分比：
 * 1. 已完成 → 100；
 * 2. YouTube 分阶段（视频 0-50%、音频 50-100%，合并阶段 100%）；
 * 3. HLS VOD 按时长；
 * 4. 其余按字节。
 */
export function taskProgress(task: TaskRow | null): number {
  if (!task) return 0
  if (task.status === 'completed') return 100

  if (task.video_total || task.audio_total) {
    const videoTotal = task.video_total || 0
    const audioTotal = task.audio_total || 0
    const videoDone = task.video_downloaded || 0
    const audioDone = task.audio_downloaded || 0
    let percent = 0
    if (videoTotal > 0 && audioTotal > 0) {
      const videoPct = Math.min(100, (videoDone / videoTotal) * 100)
      const audioPct = Math.min(100, (audioDone / audioTotal) * 100)
      percent = (videoPct + audioPct) / 2
    } else if (videoTotal > 0) {
      // 仅视频：映射到 0-50%，为后续音频预留空间
      percent = ((videoDone / videoTotal) * 100) / 2
    } else if (audioTotal > 0) {
      percent = (audioDone / audioTotal) * 100
    }
    if (task.merge_phase === 'merging' || task.merge_phase === 'processing') {
      percent = 100
    }
    return Math.max(0, Math.min(100, percent))
  }

  if (task.hls_total_duration && task.hls_total_duration > 0) {
    return Math.max(0, Math.min(100,
      ((task.hls_finished_duration || 0) / task.hls_total_duration) * 100,
    ))
  }

  if (task.total_size <= 0) return 0
  return Math.max(0, Math.min(100, (task.downloaded_size / task.total_size) * 100))
}

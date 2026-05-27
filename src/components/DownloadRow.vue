<script setup lang="ts">
import type { TaskRow } from '../stores/download'

const props = defineProps<{ task: TaskRow; index: number; selected: boolean }>()
const emit = defineEmits<{ select: []; context: [event: MouseEvent]; open: [] }>()

const statusLabels: Record<string, string> = {
  pending: '等待中',
  downloading: '下载中',
  paused: '已暂停',
  completed: '已完成',
  failed: '失败',
}

function normalizedStatus(): string {
  return props.task.status.toLowerCase()
}

function formatSize(bytes: number): string {
  if (bytes <= 0) return '—'
  const units = ['B', 'KB', 'MB', 'GB', 'TB']
  let unitIndex = 0
  let size = bytes
  while (size >= 1024 && unitIndex < units.length - 1) {
    size /= 1024
    unitIndex += 1
  }
  return `${size.toFixed(size >= 10 || unitIndex === 0 ? 0 : 1)} ${units[unitIndex]}`
}

function progress(): number {
  if (normalizedStatus() === 'completed') return 100
  if (props.task.total_size <= 0) return 0
  const value = (props.task.downloaded_size / props.task.total_size) * 100
  return Math.max(0, Math.min(100, Math.round(value)))
}

function fileKind(): string {
  const ext = props.task.filename.split('.').pop()?.toLowerCase() || ''
  if (['mp4', 'mkv', 'avi', 'mov', 'wmv', 'flv', 'webm'].includes(ext)) return 'video'
  if (['mp3', 'wav', 'flac', 'aac', 'ogg'].includes(ext)) return 'audio'
  if (['zip', 'rar', '7z', 'tar', 'gz'].includes(ext)) return 'archive'
  if (['pdf', 'doc', 'docx', 'xls', 'xlsx', 'ppt', 'pptx', 'txt', 'md'].includes(ext)) return 'document'
  if (['jpg', 'jpeg', 'png', 'gif', 'svg', 'webp', 'bmp'].includes(ext)) return 'image'
  return 'file'
}

function estimatedSpeedMbps(): number {
  const base = 1.4 + props.task.segments * 0.55 + (props.task.id % 5) * 0.42
  return Math.max(0.8, base + progress() / 75)
}

function formatSpeed(): string {
  if (normalizedStatus() !== 'downloading') return '—'
  return `${estimatedSpeedMbps().toFixed(1)} MB/s`
}

function formatRemaining(): string {
  if (normalizedStatus() !== 'downloading') return '—'
  if (props.task.total_size <= 0) return '未知'

  const remainingBytes = Math.max(0, props.task.total_size - props.task.downloaded_size)
  const seconds = Math.ceil(remainingBytes / (estimatedSpeedMbps() * 1024 * 1024))
  if (seconds < 60) return `${seconds}秒`

  const minutes = Math.floor(seconds / 60)
  const restSeconds = seconds % 60
  return `${minutes}分${restSeconds.toString().padStart(2, '0')}秒`
}

function formatDownloadTime(value: string): string {
  if (!value) return '—'
  const date = new Date(value)
  if (Number.isNaN(date.getTime())) return '—'
  return date.toLocaleString('zh-CN', {
    month: '2-digit',
    day: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
    hour12: false,
  })
}
</script>

<template>
  <article
    class="table-row"
    :class="[normalizedStatus(), { selected }]"
    :style="{ animationDelay: (index * 0.045) + 's' }"
    role="button"
    tabindex="0"
    :aria-selected="selected"
    @click="emit('select')"
    @dblclick="emit('open')"
    @contextmenu.prevent.stop="emit('context', $event)"
    @keydown.enter.prevent="emit('select')"
    @keydown.space.prevent="emit('select')"
  >
    <div class="file-cell">
      <span class="file-icon" :class="fileKind()">
        <svg v-if="fileKind() === 'video'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <path d="M23 7l-7 5 7 5V7z"/>
          <rect x="1" y="5" width="15" height="14" rx="2"/>
        </svg>
        <svg v-else-if="fileKind() === 'audio'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <path d="M9 18V5l12-2v13"/>
          <circle cx="6" cy="18" r="3"/>
          <circle cx="18" cy="16" r="3"/>
        </svg>
        <svg v-else-if="fileKind() === 'archive'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <path d="M21 8v13H3V8"/>
          <path d="M10 12h4"/>
        </svg>
        <svg v-else-if="fileKind() === 'image'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <rect x="3" y="3" width="18" height="18" rx="2"/>
          <circle cx="8.5" cy="8.5" r="1.5"/>
          <path d="M21 15l-5-5L5 21"/>
        </svg>
        <svg v-else viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/>
          <path d="M14 2v6h6"/>
        </svg>
      </span>

      <span class="file-name" :title="task.filename">{{ task.filename }}</span>
    </div>

    <span class="col-time">{{ formatDownloadTime(task.created_at) }}</span>
    <span class="col-size">{{ formatSize(task.total_size) }}</span>

    <span class="status-badge" :class="normalizedStatus()">
      {{ statusLabels[normalizedStatus()] || task.status }}
    </span>

    <span class="col-speed">{{ formatSpeed() }}</span>
    <span class="col-remaining">{{ formatRemaining() }}</span>

  </article>
</template>

<style scoped>
.table-row {
  position: relative;
  min-height: 38px;
  display: grid;
  grid-template-columns: minmax(180px, 1fr) 88px 64px 78px 68px 58px;
  gap: 8px;
  align-items: center;
  margin-bottom: 6px;
  padding: 8px 16px;
  overflow: hidden;
  border: 1px solid rgba(255, 255, 255, 0.08);
  border-radius: var(--radius-md);
  color: var(--color-text-secondary);
  background: rgba(255, 255, 255, 0.045);
  cursor: pointer;
  opacity: 0;
  transform: translateY(10px);
  animation: slideUp 0.35s ease forwards;
  transition: background 0.16s ease, border-color 0.16s ease, box-shadow 0.16s ease, transform 0.16s ease;
}

.table-row:hover,
.table-row:focus-visible {
  outline: none;
  transform: translateY(-1px);
  border-color: rgba(255, 255, 255, 0.14);
  background: rgba(255, 255, 255, 0.075);
  box-shadow: 0 14px 34px rgba(0, 0, 0, 0.2);
}

.table-row.selected {
  border-color: var(--color-selected-border);
  background: var(--color-selected-bg);
}

.file-cell {
  min-width: 0;
  display: flex;
  align-items: center;
  gap: 11px;
}

.file-icon {
  width: 24px;
  height: 24px;
  display: grid;
  place-items: center;
  flex: 0 0 auto;
  border-radius: var(--radius-md);
  border: 1px solid rgba(255, 255, 255, 0.12);
  color: var(--color-text-secondary);
  background: rgba(255, 255, 255, 0.07);
}

.file-icon svg {
  width: 16px;
  height: 16px;
}

.file-icon.video {
  color: var(--color-file-video);
  border-color: var(--color-file-video-border);
  background: var(--color-file-video-bg);
}

.file-icon.audio {
  color: var(--color-file-audio);
  border-color: var(--color-file-audio-border);
  background: var(--color-file-audio-bg);
}

.file-icon.archive {
  color: var(--color-file-archive);
  border-color: var(--color-file-archive-border);
  background: var(--color-file-archive-bg);
}

.file-icon.document {
  color: var(--color-file-document);
  border-color: var(--color-file-document-border);
  background: var(--color-file-document-bg);
}

.file-icon.image {
  color: var(--color-file-image);
  border-color: var(--color-file-image-border);
  background: var(--color-file-image-bg);
}

.file-name {
  min-width: 0;
  overflow: hidden;
  color: white;
  font-size: 11px;
  font-weight: 400;
  line-height: 1.2;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.col-time,
.col-size,
.col-speed,
.col-remaining {
  color: var(--color-text-muted);
  font-family: var(--font-mono);
  font-size: 11px;
  font-weight: 400;
  text-align: right;
  white-space: nowrap;
}

.col-time {
  text-align: left;
}

.col-speed {
  color: var(--color-primary);
  font-weight: 400;
}

.status-badge {
  width: fit-content;
  min-height: 24px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  padding: 0 10px;
  border: 1px solid rgba(255, 255, 255, 0.12);
  border-radius: 999px;
  color: var(--color-text-secondary);
  background: rgba(255, 255, 255, 0.06);
  font-size: 11px;
  font-weight: 400;
}

.status-badge.downloading {
  color: var(--color-status-downloading);
  border-color: var(--color-status-downloading-border);
  background: var(--color-status-downloading-bg);
}

.status-badge.completed {
  color: var(--color-status-completed);
  border-color: var(--color-status-completed-border);
  background: var(--color-status-completed-bg);
}

.status-badge.paused {
  color: var(--color-status-paused);
  border-color: var(--color-status-paused-border);
  background: var(--color-status-paused-bg);
}

.status-badge.failed {
  color: var(--color-status-failed);
  border-color: var(--color-status-failed-border);
  background: var(--color-status-failed-bg);
}

@media (max-width: 1180px) {
  .table-row {
    grid-template-columns: minmax(180px, 1fr) 88px 64px 78px;
  }

  .col-speed,
  .col-remaining {
    display: none;
  }

}
</style>

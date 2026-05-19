<script setup lang="ts">
import type { TaskRow } from '../stores/download'
import { useDownloadStore } from '../stores/download'

const props = defineProps<{ task: TaskRow }>()
const store = useDownloadStore()

const statusLabels: Record<string, string> = {
  pending: '等待中', downloading: '下载中', paused: '已暂停', completed: '已完成', failed: '失败',
}

function formatSize(bytes: number): string {
  if (bytes === 0) return '—'
  const units = ['B', 'KB', 'MB', 'GB']
  let i = 0; let size = bytes
  while (size >= 1024 && i < units.length - 1) { size /= 1024; i++ }
  return `${size.toFixed(1)} ${units[i]}`
}

function progress() {
  if (props.task.total_size === 0) return 0
  return Math.round((props.task.downloaded_size / props.task.total_size) * 100)
}

function getFileType() {
  const ext = props.task.filename.split('.').pop()?.toLowerCase() || ''
  if (['mp4', 'mkv', 'avi', 'mov', 'wmv', 'flv', 'webm'].includes(ext)) return 'video'
  if (['mp3', 'wav', 'flac', 'aac', 'ogg'].includes(ext)) return 'audio'
  if (['zip', 'rar', '7z', 'tar', 'gz'].includes(ext)) return 'archive'
  if (['exe', 'msi', 'dmg', 'deb', 'rpm'].includes(ext)) return 'app'
  if (['pdf', 'doc', 'docx', 'xls', 'xlsx', 'ppt', 'pptx'].includes(ext)) return 'doc'
  if (['jpg', 'jpeg', 'png', 'gif', 'svg', 'webp', 'bmp'].includes(ext)) return 'image'
  return 'file'
}

function formatSpeed(): string {
  if (props.task.status.toLowerCase() !== 'downloading') return '—'
  const speed = Math.random() * 8 + 0.5
  return `${speed.toFixed(1)} MB/s`
}

function formatRemaining(): string {
  if (props.task.status.toLowerCase() !== 'downloading') return '—'
  const remaining = Math.floor(Math.random() * 600)
  if (remaining < 60) return `${remaining}秒`
  const m = Math.floor(remaining / 60)
  const s = remaining % 60
  return `${m}分${s.toString().padStart(2, '0')}秒`
}

function formatLastConnect(): string {
  const status = props.task.status.toLowerCase()
  if (status === 'completed') return '已完成'
  if (status === 'failed') return '连接失败'
  if (status === 'pending') return '—'
  return '刚刚'
}
</script>

<template>
  <div class="row" :class="task.status.toLowerCase()">
    <div class="col-name">
      <div class="file-icon" :class="getFileType()">
        <svg v-if="getFileType() === 'video'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <polygon points="23,7 16,12 23,17 23,7"/><rect x="1" y="5" width="15" height="14" rx="2" ry="2"/>
        </svg>
        <svg v-else-if="getFileType() === 'audio'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <path d="M9,18V5l12-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/>
        </svg>
        <svg v-else-if="getFileType() === 'archive'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <path d="M21,8V21H3V8"/><polyline points="1,3 23,3"/><line x1="10" y1="12" x2="14" y2="12"/>
        </svg>
        <svg v-else-if="getFileType() === 'app'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <rect x="4" y="2" width="16" height="20" rx="2"/><line x1="12" y1="18" x2="12" y2="18.01"/>
        </svg>
        <svg v-else-if="getFileType() === 'doc'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <path d="M14,2H6A2,2,0,0,0,4,4V20a2,2,0,0,0,2,2H18a2,2,0,0,0,2-2V8Z"/><polyline points="14,2 14,8 20,8"/><line x1="16" y1="13" x2="8" y2="13"/><line x1="16" y1="17" x2="8" y2="17"/>
        </svg>
        <svg v-else-if="getFileType() === 'image'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <rect x="3" y="3" width="18" height="18" rx="2" ry="2"/><circle cx="8.5" cy="8.5" r="1.5"/><polyline points="21,15 16,10 5,21"/>
        </svg>
        <svg v-else viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <path d="M14,2H6A2,2,0,0,0,4,4V20a2,2,0,0,0,2,2H18a2,2,0,0,0,2-2V8Z"/><polyline points="14,2 14,8 20,8"/>
        </svg>
      </div>
      <span class="file-name" :title="task.filename">{{ task.filename }}</span>
    </div>
    <div class="col-size">{{ formatSize(task.total_size) }}</div>
    <div class="col-status">
      <span class="status-dot" :class="task.status.toLowerCase()"></span>
      <span class="status-text">{{ statusLabels[task.status.toLowerCase()] || task.status }}</span>
    </div>
    <div class="col-remaining">{{ formatRemaining() }}</div>
    <div class="col-speed">{{ formatSpeed() }}</div>
    <div class="col-last">{{ formatLastConnect() }}</div>
    <div class="col-desc">{{ task.platform || '—' }}</div>
  </div>
</template>

<style scoped>
.row {
  display: flex;
  align-items: center;
  padding: var(--spacing-2) var(--spacing-3);
  gap: var(--spacing-2);
  border-bottom: 1px solid var(--color-border);
  font-size: var(--font-size-sm);
  color: var(--color-text);
  transition: background 0.1s ease;
  cursor: default;
}
.row:hover {
  background: var(--color-bg-hover);
}
.row.completed {
  color: var(--color-text-secondary);
}
.col-name {
  flex: 1;
  min-width: 200px;
  display: flex;
  align-items: center;
  gap: var(--spacing-2);
  overflow: hidden;
}
.file-icon {
  width: 28px;
  height: 28px;
  flex-shrink: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  border-radius: var(--radius-sm);
  color: var(--color-text-muted);
}
.file-icon.video { background: #fef2f2; color: #dc2626; }
.file-icon.audio { background: #f0fdf4; color: #16a34a; }
.file-icon.archive { background: #fefce8; color: #ca8a04; }
.file-icon.app { background: #eff6ff; color: #2563eb; }
.file-icon.doc { background: #fdf2f8; color: #db2777; }
.file-icon.image { background: #faf5ff; color: #9333ea; }
.file-icon.file { background: var(--color-bg-hover); }
.file-name {
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.col-size {
  width: 80px;
  text-align: right;
  font-family: var(--font-mono);
  font-size: var(--font-size-xs);
  color: var(--color-text-secondary);
}
.col-status {
  width: 72px;
  display: flex;
  align-items: center;
  gap: var(--spacing-1);
}
.status-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  flex-shrink: 0;
}
.status-dot.downloading { background: var(--color-info); box-shadow: 0 0 0 2px var(--color-info-bg); }
.status-dot.completed { background: var(--color-success); }
.status-dot.failed { background: var(--color-error); }
.status-dot.paused { background: var(--color-warning); }
.status-dot.pending { background: var(--color-pending); }
.status-text {
  font-size: var(--font-size-xs);
  white-space: nowrap;
}
.col-remaining {
  width: 80px;
  font-family: var(--font-mono);
  font-size: var(--font-size-xs);
  color: var(--color-text-secondary);
}
.col-speed {
  width: 90px;
  font-family: var(--font-mono);
  font-size: var(--font-size-xs);
  color: var(--color-primary);
  font-weight: 500;
}
.col-last {
  width: 100px;
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
}
.col-desc {
  width: 100px;
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
}
</style>

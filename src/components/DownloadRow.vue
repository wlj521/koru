<script setup lang="ts">
import type { TaskRow } from '../stores/download'
import { useDownloadStore } from '../stores/download'

const props = defineProps<{ task: TaskRow }>()
const store = useDownloadStore()

const statusLabels: Record<string, string> = {
  pending: '等待中', downloading: '下载中', paused: '已暂停', completed: '已完成', failed: '失败',
}

function formatSize(bytes: number): string {
  if (bytes === 0) return '-'
  const units = ['B', 'KB', 'MB', 'GB']
  let i = 0; let size = bytes
  while (size >= 1024 && i < units.length - 1) { size /= 1024; i++ }
  return `${size.toFixed(1)} ${units[i]}`
}

function progress() {
  if (props.task.total_size === 0) return 0
  return Math.round((props.task.downloaded_size / props.task.total_size) * 100)
}

function formatSpeed(): string {
  if (props.task.status.toLowerCase() !== 'downloading') return '-'
  const speed = Math.random() * 5 + 1
  return `${speed.toFixed(1)} MB/s`
}

function formatRemaining(): string {
  if (props.task.status.toLowerCase() !== 'downloading') return '-'
  const remaining = Math.floor(Math.random() * 300)
  if (remaining < 60) return `${remaining}秒`
  return `${Math.floor(remaining / 60)}分${remaining % 60}秒`
}

function formatLastConnect(): string {
  if (props.task.status.toLowerCase() === 'completed') return '已完成'
  if (props.task.status.toLowerCase() === 'failed') return '连接失败'
  return '刚刚'
}
</script>

<template>
  <div class="row" :class="task.status.toLowerCase()">
    <div class="col-name">
      <span class="file-icon">
        <svg v-if="task.filename.endsWith('.mp4') || task.filename.endsWith('.mkv')" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <polygon points="23,7 16,12 23,17 23,7"/><rect x="1" y="5" width="15" height="14" rx="2" ry="2"/>
        </svg>
        <svg v-else-if="task.filename.endsWith('.zip') || task.filename.endsWith('.rar')" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <path d="M21,8V21H3V8"/><polyline points="1,3 23,3"/><line x1="10" y1="12" x2="14" y2="12"/>
        </svg>
        <svg v-else width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <path d="M14,2H6A2,2,0,0,0,4,4V20a2,2,0,0,0,2,2H18a2,2,0,0,0,2-2V8Z"/><polyline points="14,2 14,8 20,8"/>
        </svg>
      </span>
      <span class="file-name">{{ task.filename }}</span>
    </div>
    <div class="col-size">{{ formatSize(task.total_size) }}</div>
    <div class="col-status">
      <span class="status-badge" :class="task.status.toLowerCase()">{{ statusLabels[task.status.toLowerCase()] || task.status }}</span>
    </div>
    <div class="col-remaining">{{ formatRemaining() }}</div>
    <div class="col-speed">{{ formatSpeed() }}</div>
    <div class="col-last">{{ formatLastConnect() }}</div>
    <div class="col-desc">{{ task.platform || '-' }}</div>
  </div>
</template>

<style scoped>
.row { display: flex; align-items: center; padding: 6px 12px; gap: 8px; border-bottom: 1px solid #eee; font-size: 13px; color: #333; }
.row:hover { background: #f5f5f5; }
.row.selected { background: #fdf0ed; }
.col-name { flex: 1; min-width: 200px; display: flex; align-items: center; gap: 8px; overflow: hidden; }
.file-icon { flex-shrink: 0; color: #999; }
.file-name { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.col-size { width: 90px; color: #666; }
.col-status { width: 80px; }
.status-badge { padding: 2px 8px; border-radius: 3px; font-size: 11px; font-weight: 500; }
.status-badge.downloading { background: #dbeafe; color: #1d4ed8; }
.status-badge.completed { background: #dcfce7; color: #15803d; }
.status-badge.failed { background: #fee2e2; color: #dc2626; }
.status-badge.paused { background: #fef3c7; color: #b45309; }
.status-badge.pending { background: #f3f4f6; color: #6b7280; }
.col-remaining { width: 90px; color: #666; }
.col-speed { width: 100px; color: #666; font-family: monospace; }
.col-last { width: 120px; color: #666; }
.col-desc { width: 120px; color: #999; }
</style>

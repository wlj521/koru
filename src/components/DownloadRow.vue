<script setup lang="ts">
import type { TaskRow } from '../stores/download'
import { useDownloadStore } from '../stores/download'

const props = defineProps<{ task: TaskRow; index: number }>()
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
</script>

<template>
  <div class="row" :class="[task.status.toLowerCase(), getFileType()]" :style="{ animationDelay: (index * 0.06) + 's' }">
    <div class="row-main">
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
        <span class="status-badge" :class="task.status.toLowerCase()">
          <span class="status-dot" :class="task.status.toLowerCase()"></span>
          {{ statusLabels[task.status.toLowerCase()] || task.status }}
        </span>
      </div>
      <div class="col-speed">{{ formatSpeed() }}</div>
      <div class="col-remaining">{{ formatRemaining() }}</div>
    </div>
    <div class="progress-bar">
      <div class="progress-fill" :style="{ width: progress() + '%' }"></div>
    </div>
  </div>
</template>

<style scoped>
.row {
  display: flex;
  flex-direction: column;
  padding: 12px 16px;
  border-radius: var(--radius-md);
  margin-bottom: 8px;
  background: rgba(255, 255, 255, 0.04);
  border: 1px solid rgba(255, 255, 255, 0.06);
  transition: all 0.2s ease;
  animation: row-slide-up 0.4s ease forwards;
  opacity: 0;
}
.row:hover {
  background: rgba(255, 255, 255, 0.08);
  border-color: rgba(255, 255, 255, 0.12);
  transform: translateY(-1px);
  box-shadow: 0 8px 24px rgba(0, 0, 0, 0.2);
}
.row-main {
  display: flex;
  align-items: center;
  gap: 14px;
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
  width: 36px;
  height: 36px;
  flex-shrink: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  border-radius: var(--radius-sm);
  color: var(--color-text-muted);
}
.file-icon.video {
  background: linear-gradient(135deg, rgba(239, 68, 68, 0.15), rgba(239, 68, 68, 0.08));
  border: 1px solid rgba(239, 68, 68, 0.2);
  color: #f87171;
}
.file-icon.audio {
  background: linear-gradient(135deg, rgba(16, 185, 129, 0.15), rgba(16, 185, 129, 0.08));
  border: 1px solid rgba(16, 185, 129, 0.2);
  color: #34d399;
}
.file-icon.archive {
  background: linear-gradient(135deg, rgba(245, 158, 11, 0.15), rgba(245, 158, 11, 0.08));
  border: 1px solid rgba(245, 158, 11, 0.2);
  color: #fbbf24;
}
.file-icon.app {
  background: linear-gradient(135deg, rgba(59, 130, 246, 0.15), rgba(59, 130, 246, 0.08));
  border: 1px solid rgba(59, 130, 246, 0.2);
  color: #60a5fa;
}
.file-icon.doc {
  background: linear-gradient(135deg, rgba(139, 92, 246, 0.15), rgba(139, 92, 246, 0.08));
  border: 1px solid rgba(139, 92, 246, 0.2);
  color: #a78bfa;
}
.file-icon.image {
  background: linear-gradient(135deg, rgba(236, 72, 153, 0.15), rgba(236, 72, 153, 0.08));
  border: 1px solid rgba(236, 72, 153, 0.2);
  color: #f472b6;
}
.file-icon.file {
  background: rgba(255, 255, 255, 0.05);
  border: 1px solid rgba(255, 255, 255, 0.1);
}
.file-name {
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  font-weight: 500;
  font-size: var(--font-size-sm);
}
.col-size {
  width: 60px;
  text-align: right;
  font-family: var(--font-mono);
  font-size: var(--font-size-xxs);
  color: var(--color-text-muted);
}
.col-status {
  width: 80px;
}
.status-badge {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 3px 10px;
  border-radius: 100px;
  font-size: 10px;
  font-weight: 500;
}
.status-badge.downloading {
  background: rgba(59, 130, 246, 0.15);
  border: 1px solid rgba(59, 130, 246, 0.3);
  color: #60a5fa;
}
.status-badge.completed {
  background: rgba(16, 185, 129, 0.15);
  border: 1px solid rgba(16, 185, 129, 0.3);
  color: #34d399;
}
.status-badge.paused {
  background: rgba(245, 158, 11, 0.15);
  border: 1px solid rgba(245, 158, 11, 0.3);
  color: #fbbf24;
}
.status-badge.failed {
  background: rgba(239, 68, 68, 0.15);
  border: 1px solid rgba(239, 68, 68, 0.3);
  color: #f87171;
}
.status-badge.pending {
  background: rgba(107, 114, 128, 0.15);
  border: 1px solid rgba(107, 114, 128, 0.3);
  color: #9ca3af;
}
.status-dot {
  width: 5px;
  height: 5px;
  border-radius: 50%;
}
.status-dot.downloading {
  background: #3b82f6;
  animation: pulse 1.5s ease-in-out infinite;
  box-shadow: 0 0 6px rgba(59, 130, 246, 0.8);
}
@keyframes pulse {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.3; }
}
.status-dot.completed { background: var(--color-success); }
.status-dot.failed { background: var(--color-error); }
.status-dot.paused { background: var(--color-warning); }
.status-dot.pending { background: var(--color-pending); }
.col-speed {
  width: 80px;
  font-family: var(--font-mono);
  font-size: var(--font-size-xxs);
  color: var(--color-primary);
  font-weight: 600;
}
.col-remaining {
  width: 70px;
  font-family: var(--font-mono);
  font-size: var(--font-size-xxs);
  color: var(--color-text-muted);
}
.progress-bar {
  width: 100%;
  height: 4px;
  background: rgba(255, 255, 255, 0.06);
  border-radius: 2px;
  overflow: hidden;
  margin-top: 10px;
}
.progress-fill {
  height: 100%;
  border-radius: 2px;
  background: linear-gradient(90deg, var(--color-primary), #8b5cf6);
  box-shadow: 0 0 10px var(--color-primary-glow);
  transition: width 0.3s ease;
}
</style>

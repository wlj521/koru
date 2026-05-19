<script setup lang="ts">
import type { TaskRow } from '../stores/download'
import { useDownloadStore } from '../stores/download'

const props = defineProps<{ task: TaskRow }>()
const store = useDownloadStore()

const statusLabels: Record<string, string> = {
  pending: 'Pending', downloading: 'Downloading', paused: 'Paused', completed: 'Completed', failed: 'Failed',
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
</script>

<template>
  <div class="row" :class="task.status.toLowerCase()">
    <div class="col-icon">
      <span v-if="task.status === 'Downloading'">⬇️</span>
      <span v-else-if="task.status === 'Completed'">✅</span>
      <span v-else-if="task.status === 'Failed'">❌</span>
      <span v-else-if="task.status === 'Paused'">⏸️</span>
      <span v-else>📄</span>
    </div>
    <div class="col-info">
      <div class="row-name">{{ task.filename }}</div>
      <div class="row-meta">
        <span class="status-badge" :class="task.status.toLowerCase()">{{ statusLabels[task.status.toLowerCase()] || task.status }}</span>
        <span>{{ formatSize(task.total_size) }}</span>
        <span v-if="task.platform" class="platform-tag">{{ task.platform }}</span>
      </div>
    </div>
    <div class="col-progress">
      <div class="progress-bar">
        <div class="progress-fill" :style="{ width: progress() + '%' }"></div>
      </div>
      <span class="progress-text">{{ progress() }}%</span>
    </div>
    <div class="col-action">
      <button class="btn-icon" @click="store.deleteTask(task.id)" title="Delete">✕</button>
    </div>
  </div>
</template>

<style scoped>
.row { display: flex; align-items: center; padding: 8px var(--spacing-md); gap: var(--spacing-md); border-bottom: 1px solid var(--color-border-light); cursor: default; }
.row:hover { background: var(--color-bg-secondary); }
.col-icon { width: 28px; text-align: center; font-size: 16px; }
.col-info { flex: 1; min-width: 0; }
.row-name { font-size: var(--font-size-base); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.row-meta { display: flex; gap: var(--spacing-sm); font-size: var(--font-size-sm); color: var(--color-text-secondary); margin-top: 2px; align-items: center; }
.status-badge { padding: 1px 6px; border-radius: var(--radius-sm); font-size: 11px; }
.status-badge.downloading { background: #dbeafe; color: #1d4ed8; }
.status-badge.completed { background: #dcfce7; color: #15803d; }
.status-badge.failed { background: #fee2e2; color: #dc2626; }
.status-badge.paused { background: #fef3c7; color: #b45309; }
.status-badge.pending { background: #f3f4f6; color: #6b7280; }
.platform-tag { background: var(--color-bg-tertiary); padding: 1px 6px; border-radius: var(--radius-sm); font-size: 11px; }
.col-progress { width: 160px; display: flex; align-items: center; gap: var(--spacing-sm); }
.progress-bar { flex: 1; height: 6px; background: var(--color-bg-tertiary); border-radius: 3px; overflow: hidden; }
.progress-fill { height: 100%; background: var(--color-primary); border-radius: 3px; transition: width 0.3s; }
.progress-text { font-size: var(--font-size-sm); color: var(--color-text-secondary); width: 40px; text-align: right; }
.col-action { width: 24px; }
.btn-icon { background: none; border: none; cursor: pointer; color: var(--color-text-disabled); font-size: 14px; padding: 2px; }
.btn-icon:hover { color: var(--color-error); }
</style>

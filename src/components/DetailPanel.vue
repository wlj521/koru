<script setup lang="ts">
import { computed } from 'vue'
import { useDownloadStore } from '../stores/download'

const store = useDownloadStore()

const task = computed(() => store.selectedTask)

function statusText(status: string) {
  const labels: Record<string, string> = {
    pending: '等待中',
    downloading: '下载中',
    paused: '已暂停',
    completed: '已完成',
    failed: '失败',
  }
  return labels[status.toLowerCase()] || status
}

function progress() {
  if (!task.value) return 0
  if (task.value.status.toLowerCase() === 'completed') return 100
  if (task.value.total_size <= 0) return 0
  return Math.max(0, Math.min(100, Math.round((task.value.downloaded_size / task.value.total_size) * 100)))
}

function formatSize(bytes: number): string {
  if (bytes <= 0) return '—'
  const units = ['B', 'KB', 'MB', 'GB', 'TB']
  let size = bytes
  let unitIndex = 0
  while (size >= 1024 && unitIndex < units.length - 1) {
    size /= 1024
    unitIndex += 1
  }
  return `${size.toFixed(size >= 10 || unitIndex === 0 ? 0 : 1)} ${units[unitIndex]}`
}

function formatDate(value: string | null): string {
  if (!value) return '—'
  const date = new Date(value)
  if (Number.isNaN(date.getTime())) return '—'
  return date.toLocaleString('zh-CN', {
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
  })
}
</script>

<template>
  <section class="detail-panel">
    <template v-if="task">
      <header class="detail-header">
        <span class="detail-eyebrow">Inspector</span>
        <h2 :title="task.filename">{{ task.filename }}</h2>
        <span class="status-badge" :class="task.status.toLowerCase()">{{ statusText(task.status) }}</span>
      </header>

      <div class="progress-card">
        <div class="progress-copy">
          <span>任务进度</span>
          <strong>{{ progress() }}%</strong>
        </div>
        <div class="progress-track">
          <div class="progress-fill" :style="{ width: progress() + '%' }"></div>
        </div>
      </div>

      <dl class="detail-list">
        <div>
          <dt>文件大小</dt>
          <dd>{{ formatSize(task.total_size) }}</dd>
        </div>
        <div>
          <dt>已下载</dt>
          <dd>{{ formatSize(task.downloaded_size) }}</dd>
        </div>
        <div>
          <dt>线程数</dt>
          <dd>{{ task.segments }}</dd>
        </div>
        <div>
          <dt>来源</dt>
          <dd>{{ task.platform || 'generic' }}</dd>
        </div>
        <div>
          <dt>保存路径</dt>
          <dd :title="task.save_path">{{ task.save_path || '—' }}</dd>
        </div>
        <div>
          <dt>创建时间</dt>
          <dd>{{ formatDate(task.created_at) }}</dd>
        </div>
        <div>
          <dt>完成时间</dt>
          <dd>{{ formatDate(task.completed_at) }}</dd>
        </div>
        <div>
          <dt>链接</dt>
          <dd :title="task.url">{{ task.url }}</dd>
        </div>
      </dl>

      <div v-if="task.error_message" class="error-box">
        {{ task.error_message }}
      </div>

      <button class="delete-btn" type="button" @click="store.deleteSelectedTask">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <path d="M3 6h18"/>
          <path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/>
          <path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>
        </svg>
        删除任务
      </button>
    </template>

    <div v-else class="detail-empty">
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
        <path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/>
        <path d="M14 2v6h6"/>
        <path d="M9 15h6"/>
      </svg>
      <span>未选择任务</span>
    </div>
  </section>
</template>

<style scoped>
.detail-panel {
  height: 100%;
  display: flex;
  flex-direction: column;
  padding: 18px;
}

.detail-header {
  min-width: 0;
}

.detail-eyebrow {
  display: block;
  margin-bottom: 7px;
  color: var(--color-accent-lime);
  font-family: var(--font-mono);
  font-size: 10px;
  font-weight: 800;
  letter-spacing: 0.6px;
  text-transform: uppercase;
}

.detail-header h2 {
  display: -webkit-box;
  overflow: hidden;
  color: var(--color-text);
  font-size: 16px;
  line-height: 1.35;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
}

.status-badge {
  width: fit-content;
  display: inline-flex;
  align-items: center;
  min-height: 25px;
  margin-top: 12px;
  padding: 0 10px;
  border-radius: 999px;
  color: var(--color-text-secondary);
  background: var(--color-panel);
  font-size: 11px;
  font-weight: 800;
}

.status-badge.downloading {
  color: var(--color-status-downloading);
  background: var(--color-status-downloading-bg);
}

.status-badge.completed {
  color: var(--color-status-completed);
  background: var(--color-status-completed-bg);
}

.status-badge.paused {
  color: var(--color-status-paused);
  background: var(--color-status-paused-bg);
}

.status-badge.failed {
  color: var(--color-status-failed);
  background: var(--color-status-failed-bg);
}

.progress-card {
  margin: 18px 0 14px;
  padding: 13px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-md);
  background: var(--color-panel);
}

.progress-copy {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  color: var(--color-text-muted);
  font-size: 11px;
}

.progress-copy strong {
  color: var(--color-accent-teal);
  font-family: var(--font-mono);
  font-size: 15px;
}

.progress-track {
  height: 6px;
  margin-top: 11px;
  overflow: hidden;
  border-radius: 999px;
  background: var(--color-panel);
}

.progress-fill {
  height: 100%;
  border-radius: inherit;
  background: var(--color-progress-fill);
  transition: width 0.24s ease;
}

.detail-list {
  min-height: 0;
  flex: 1;
  overflow-y: auto;
}

.detail-list div {
  padding: 11px 0;
  border-top: 1px solid var(--color-border);
}

.detail-list dt {
  margin-bottom: 5px;
  color: var(--color-text-muted);
  font-size: 10px;
  font-weight: 900;
  letter-spacing: 0.6px;
  text-transform: uppercase;
}

.detail-list dd {
  overflow: hidden;
  color: var(--color-text-secondary);
  font-size: 12px;
  line-height: 1.4;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.error-box {
  margin-top: 12px;
  padding: 10px;
  border: 1px solid var(--color-error-btn-border);
  border-radius: var(--radius-md);
  color: var(--color-error-light);
  background: var(--color-error-btn-bg);
  font-size: 12px;
}

.delete-btn {
  height: 38px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  margin-top: 14px;
  border: 1px solid var(--color-error-btn-border);
  border-radius: var(--radius-md);
  color: var(--color-error-light);
  background: var(--color-error-btn-bg);
  cursor: pointer;
  transition: background 0.16s ease, border-color 0.16s ease;
}

.delete-btn:hover {
  border-color: var(--color-error-btn-border-hover);
  background: var(--color-error-btn-bg-hover);
}

.delete-btn svg {
  width: 15px;
  height: 15px;
}

.detail-empty {
  height: 100%;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 12px;
  color: var(--color-text-muted);
  font-size: 12px;
}

.detail-empty svg {
  width: 42px;
  height: 42px;
  opacity: 0.48;
}
</style>

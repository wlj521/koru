<script setup lang="ts">
import { computed, ref } from 'vue'
import { useDownloadStore } from '../stores/download'
import ConfirmDeleteDialog from './ConfirmDeleteDialog.vue'

const store = useDownloadStore()

const task = computed(() => store.selectedTask)
const showDeleteDialog = ref(false)

const isAudioFile = computed(() => {
  if (!task.value) return false
  const ext = task.value.filename.split('.').pop()?.toLowerCase()
  return ['mp3', 'aac', 'wav', 'flac', 'ogg', 'm4a', 'wma'].includes(ext || '')
})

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
        <div class="detail-list-item">
          <dt>文件大小</dt>
          <dd>{{ formatSize(task.total_size) }}</dd>
        </div>
        <div class="detail-list-item">
          <dt>已下载</dt>
          <dd>{{ formatSize(task.downloaded_size) }}</dd>
        </div>
        <div class="detail-list-item">
          <dt>线程数</dt>
          <dd>{{ task.segments }}</dd>
        </div>
        <div class="detail-list-item">
          <dt>来源</dt>
          <dd>{{ task.platform || 'generic' }}</dd>
        </div>
        <div class="detail-list-item">
          <dt>保存路径</dt>
          <dd :title="task.save_path">{{ task.save_path || '—' }}</dd>
        </div>
        <div class="detail-list-item">
          <dt>创建时间</dt>
          <dd>{{ formatDate(task.created_at) }}</dd>
        </div>
        <div class="detail-list-item">
          <dt>完成时间</dt>
          <dd>{{ formatDate(task.completed_at) }}</dd>
        </div>
        <div class="detail-list-item">
          <dt>链接</dt>
          <dd :title="task.url">{{ task.url }}</dd>
        </div>
      </dl>

      <div v-if="task.error_message" class="error-box">
        {{ task.error_message }}
      </div>

      <button v-if="isAudioFile" class="play-btn" type="button" @click="store.openPlayerWindow(task.id)">
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="6 3 20 12 6 21 6 3"/></svg>
        播放
      </button>
      <button class="delete-btn" type="button" @click="showDeleteDialog = true">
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

    <ConfirmDeleteDialog
      v-if="showDeleteDialog"
      :filename="task?.filename"
      @close="showDeleteDialog = false"
      @confirm="async (deleteFiles) => { showDeleteDialog = false; await store.deleteSelectedTask(deleteFiles) }"
    />
  </section>
</template>

<style scoped>
.detail-panel {
  height: 100%;
  display: flex;
  flex-direction: column;
}

.detail-header {
  min-width: 0;
  padding: 18px 16px 14px;
  border-bottom: 1px solid var(--color-border);
}

.detail-eyebrow {
  display: block;
  margin-bottom: 6px;
  color: var(--color-primary);
  font-family: var(--font-mono);
  font-size: 10px;
  font-weight: 600;
  letter-spacing: 0.08em;
  text-transform: uppercase;
}

.detail-header h2 {
  display: -webkit-box;
  overflow: hidden;
  color: var(--color-text);
  font-size: var(--font-size-md);
  font-weight: 400;
  line-height: 1.35;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  line-clamp: 2;
}

.status-badge {
  width: fit-content;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  min-height: 22px;
  margin-top: 10px;
  padding: 0 8px;
  border-radius: 999px;
  color: var(--color-text-secondary);
  background: var(--color-panel);
  font-size: 11px;
  font-weight: 600;
}

.status-badge::before {
  content: '';
  width: 6px;
  height: 6px;
  border-radius: 50%;
  flex-shrink: 0;
}

.status-badge.downloading {
  color: var(--color-status-downloading);
  background: var(--color-status-downloading-bg);
}
.status-badge.downloading::before {
  background: var(--color-status-downloading);
}

.status-badge.completed {
  color: var(--color-status-completed);
  background: var(--color-status-completed-bg);
}
.status-badge.completed::before {
  background: var(--color-status-completed);
}

.status-badge.paused {
  color: var(--color-status-paused);
  background: var(--color-status-paused-bg);
}
.status-badge.paused::before {
  background: var(--color-status-paused);
}

.status-badge.failed {
  color: var(--color-status-failed);
  background: var(--color-status-failed-bg);
}
.status-badge.failed::before {
  background: var(--color-status-failed);
}

.progress-card {
  margin: 0;
  padding: 14px 16px;
  border-bottom: 1px solid var(--color-border);
}

.progress-copy {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  color: var(--color-text-muted);
  font-size: var(--font-size-xs);
  font-weight: 500;
}

.progress-copy strong {
  color: var(--color-primary);
  font-family: var(--font-mono);
  font-size: var(--font-size-md);
  font-weight: 600;
}

.progress-track {
  height: 4px;
  margin-top: 10px;
  overflow: hidden;
  border-radius: 999px;
  background: var(--color-panel-active);
}

.progress-fill {
  height: 100%;
  border-radius: inherit;
  background: var(--color-progress-fill);
  transition: width 0.3s cubic-bezier(0.4, 0, 0.2, 1);
}

.detail-list {
  min-height: 0;
  flex: 1;
  overflow-y: auto;
  padding: 0 16px;
}

.detail-list-item {
  display: flex;
  flex-direction: column;
  gap: 3px;
  padding: 10px 0;
  border-bottom: 1px solid var(--color-border);
}

.detail-list-item:last-child {
  border-bottom: none;
}

.detail-list dt {
  color: var(--color-text-muted);
  font-size: 10px;
  font-weight: 600;
  letter-spacing: 0.06em;
  text-transform: uppercase;
}

.detail-list dd {
  overflow: hidden;
  color: var(--color-text-secondary);
  font-size: var(--font-size-sm);
  line-height: 1.4;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.error-box {
  flex: 0 0 auto;
  margin: 12px 16px 0;
  padding: 10px;
  border: 1px solid var(--color-error-btn-border);
  border-radius: var(--radius-sm);
  color: var(--color-error-light);
  background: var(--color-error-btn-bg);
  font-size: var(--font-size-sm);
  /* 失败原因现在带完整 cause 链和几百字符的直链：必须能折行、能滚动画看，
     不能被面板高度挤掉 */
  max-height: 40%;
  overflow-y: auto;
  overflow-wrap: anywhere;
  line-height: 1.5;
}

.play-btn {
  height: 36px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  margin: 14px 16px 0;
  border: 1px solid rgba(1, 194, 195, 0.3);
  border-radius: var(--radius-sm);
  color: var(--primary, #01c2c3);
  background: rgba(1, 194, 195, 0.06);
  cursor: pointer;
  font-size: var(--font-size-xs);
  font-weight: 500;
  transition: all 0.15s ease;
}

.play-btn:hover {
  border-color: rgba(1, 194, 195, 0.5);
  background: rgba(1, 194, 195, 0.12);
}

.delete-btn {
  height: 36px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  margin: 14px 16px;
  border: 1px solid var(--color-error-btn-border);
  border-radius: var(--radius-sm);
  color: var(--color-error-light);
  background: var(--color-error-btn-bg);
  cursor: pointer;
  font-size: var(--font-size-xs);
  font-weight: 500;
  transition: all 0.15s ease;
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
  gap: 10px;
  color: var(--color-text-muted);
  font-size: var(--font-size-sm);
}

.detail-empty svg {
  width: 36px;
  height: 36px;
  opacity: 0.3;
}
</style>

<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { formatSize as formatSizeValue } from '../utils/format'
import { isAudioFilename, isVideoFilename } from '../utils/fileKind'
import { runIpcAction } from '../utils/ipcAlert'
import { failureTag, statusLabel, taskProgress } from '../utils/taskDisplay'
import { resolveTaskFilePath, useDownloadStore, type TaskStatus } from '../stores/download'
import ConfirmDeleteDialog from './ConfirmDeleteDialog.vue'
import DownloadErrorNotice from './DownloadErrorNotice.vue'

const store = useDownloadStore()

const task = computed(() => store.selectedTask)
const showDeleteDialog = ref(false)
const isLocal = computed(() => task.value?.source === 'local')

const isAudioFile = computed(() => {
  if (!task.value) return false
  return isAudioFilename(task.value.filename)
})
const isVideoFile = computed(() => {
  if (!task.value) return false
  return isVideoFilename(task.value.filename)
})

function playAudioTask() {
  const current = task.value
  if (!current) return
  return runIpcAction('打开播放器', () => store.openPlayerWindow(current.id))
}

function playVideoTask() {
  const current = task.value
  if (!current) return
  return runIpcAction('打开视频播放器', () => store.openVideoPlayerWindow(current.id))
}

function revealTask() {
  const current = task.value
  if (!current) return
  return runIpcAction('打开文件位置', () => store.revealTaskFile(current.id))
}

function editVideoTask() {
  const current = task.value
  if (!current) return
  return runIpcAction('打开剪辑器', () => store.openEditorWindow(current.id))
}

function statusText(status: TaskStatus) {
  if (task.value?.source === 'local') return '本地视频'
  if (task.value?.source === 'generated') return '剪辑产物'
  if (status === 'failed') return failureTag(task.value?.error_message || '')
  return statusLabel(status)
}

function progress() {
  return Math.round(taskProgress(task.value))
}

// 统一实现见 src/utils/format.ts（此前 7 个组件各有一份）
function formatSize(bytes: number): string {
  return formatSizeValue(bytes)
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

interface VideoInfo {
  duration: number
  width: number
  height: number
  video_codec: string
  audio_codec: string
  format_name: string
}

const videoInfo = ref<VideoInfo | null>(null)
const videoInfoLoading = ref(false)
let probeToken = 0

watch(
  () => task.value?.id,
  async () => {
    const token = ++probeToken
    videoInfo.value = null
    const current = task.value
    if (!current || current.source !== 'local') {
      videoInfoLoading.value = false
      return
    }
    videoInfoLoading.value = true
    try {
      const info = await invoke<VideoInfo>('probe_video_info', {
        filePath: resolveTaskFilePath(current),
      })
      if (token === probeToken) videoInfo.value = info
    } catch {
      if (token === probeToken) videoInfo.value = null
    } finally {
      if (token === probeToken) videoInfoLoading.value = false
    }
  },
  { immediate: true },
)

function formatDuration(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds <= 0) return '—'
  const total = Math.round(seconds)
  const hours = Math.floor(total / 3600)
  const minutes = Math.floor((total % 3600) / 60)
  const remaining = total % 60
  return hours > 0
    ? `${hours}:${String(minutes).padStart(2, '0')}:${String(remaining).padStart(2, '0')}`
    : `${minutes}:${String(remaining).padStart(2, '0')}`
}

function formatResolution(info: VideoInfo | null): string {
  return info && info.width > 0 && info.height > 0 ? `${info.width} × ${info.height}` : '—'
}
</script>

<template>
  <section class="detail-panel">
    <template v-if="task">
      <header class="detail-header">
        <span class="detail-eyebrow">Inspector</span>
        <h2 :title="task.filename">{{ task.filename }}</h2>
        <span class="status-badge" :class="task.status">{{ statusText(task.status) }}</span>
      </header>

      <div v-if="!isLocal" class="progress-card">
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
        <template v-if="isLocal">
          <div class="detail-list-item">
            <dt>时长</dt>
            <dd>{{ videoInfoLoading ? '读取中…' : formatDuration(videoInfo?.duration || 0) }}</dd>
          </div>
          <div class="detail-list-item">
            <dt>分辨率</dt>
            <dd>{{ formatResolution(videoInfo) }}</dd>
          </div>
          <div class="detail-list-item">
            <dt>格式</dt>
            <dd>{{ videoInfo?.format_name || task.mime_type || '—' }}</dd>
          </div>
        </template>
        <div v-if="!isLocal" class="detail-list-item">
          <dt>已下载</dt>
          <dd>{{ formatSize(task.downloaded_size) }}</dd>
        </div>
        <div v-if="!isLocal" class="detail-list-item">
          <dt>线程数</dt>
          <dd>{{ task.segments }}</dd>
        </div>
        <div class="detail-list-item">
          <dt>来源</dt>
          <dd>{{ isLocal ? '本地导入' : task.source === 'generated' ? '剪辑产物' : (task.platform || 'generic') }}</dd>
        </div>
        <div class="detail-list-item">
          <dt>保存路径</dt>
          <dd :title="task.save_path">{{ task.save_path || '—' }}</dd>
        </div>
        <div class="detail-list-item">
          <dt>{{ isLocal ? '导入时间' : '创建时间' }}</dt>
          <dd>{{ formatDate(task.created_at) }}</dd>
        </div>
        <div v-if="!isLocal" class="detail-list-item">
          <dt>完成时间</dt>
          <dd>{{ formatDate(task.completed_at) }}</dd>
        </div>
        <div v-if="!isLocal" class="detail-list-item">
          <dt>链接</dt>
          <dd :title="task.url">{{ task.url }}</dd>
        </div>
      </dl>

      <div v-if="task.error_message" class="error-area">
        <DownloadErrorNotice :message="task.error_message" />
      </div>

      <!-- 只有已完成的任务才可播放：未完成时 /serve 会返回 403，播放器只会黑屏 -->
      <button v-if="isAudioFile && task.status === 'completed'" class="play-btn" type="button" @click="playAudioTask">
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="6 3 20 12 6 21 6 3"/></svg>
        播放
      </button>
      <div v-if="isVideoFile && task.status === 'completed'" class="local-actions">
        <button class="play-btn" type="button" @click="playVideoTask">
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="6 3 20 12 6 21 6 3"/></svg>
          播放
        </button>
        <button class="play-btn" type="button" @click="editVideoTask">
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <path d="M12 20h9"/><path d="M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4z"/>
          </svg>
          剪辑
        </button>
        <button class="play-btn" type="button" @click="revealTask">
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/>
          </svg>
          打开位置
        </button>
      </div>
      <button class="delete-btn" type="button" @click="showDeleteDialog = true">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <path d="M3 6h18"/>
          <path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/>
          <path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>
        </svg>
        {{ isLocal ? '删除记录' : '删除任务' }}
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
      :has-local-source="isLocal"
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

.error-area {
  flex: 0 0 auto;
  max-height: 46%;
  margin: 12px 16px 0;
  overflow-y: auto;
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

.local-actions {
  display: flex;
  gap: 8px;
  margin: 14px 16px 0;
}

.local-actions .play-btn {
  flex: 1;
  margin: 0;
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

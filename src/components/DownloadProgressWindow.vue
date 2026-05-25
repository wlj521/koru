<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import type { TaskRow } from '../stores/download'

const currentWindow = getCurrentWindow()
const taskId = Number(currentWindow.label.replace(/^download-progress-/, ''))

const task = ref<TaskRow | null>(null)
const error = ref('')
const detailsVisible = ref(false)
const speedBytes = ref(0)
const completionShown = ref(false)
const lastSample = ref<{ at: number; bytes: number } | null>(null)
let timer: number | null = null

const statusKey = computed(() => task.value?.status.toLowerCase() || '')

const statusText = computed(() => {
  if (statusKey.value === 'downloading') return '正在接收数据'
  if (statusKey.value === 'paused') return '已暂停'
  if (statusKey.value === 'completed') return '下载完成'
  if (statusKey.value === 'failed') return task.value?.error_message || '下载失败'
  return '等待下载'
})

const progress = computed(() => {
  if (!task.value) return 0
  if (statusKey.value === 'completed') return 100
  if (task.value.total_size <= 0) return 0
  return Math.max(0, Math.min(100, (task.value.downloaded_size / task.value.total_size) * 100))
})

const remainingText = computed(() => {
  if (!task.value || task.value.total_size <= 0 || speedBytes.value <= 0 || statusKey.value !== 'downloading') return '未知'
  const remaining = Math.max(0, task.value.total_size - task.value.downloaded_size)
  const seconds = Math.ceil(remaining / speedBytes.value)
  if (seconds <= 0) return '0 秒'
  if (seconds < 60) return `${seconds} 秒`
  const minutes = Math.floor(seconds / 60)
  const rest = seconds % 60
  return `${minutes} 分 ${rest.toString().padStart(2, '0')} 秒`
})

const detailRows = computed(() => {
  const current = task.value
  if (!current) return []
  const count = Math.max(1, Math.min(current.segments || 1, 12))
  const total = current.total_size > 0 ? current.total_size : Math.max(current.downloaded_size, 1)
  const part = Math.ceil(total / count)

  return Array.from({ length: count }, (_, index) => {
    const start = index * part
    const size = Math.max(0, Math.min(part, total - start))
    const downloaded = total > 0
      ? Math.max(0, Math.min(size, Math.floor((Math.min(current.downloaded_size, total) / total) * size)))
      : 0
    return {
      index: index + 1,
      downloaded,
      percent: size > 0 ? (downloaded / size) * 100 : 0,
      status: downloaded >= size && size > 0
        ? '完成'
        : statusKey.value === 'downloading'
          ? '正在接收数据'
          : statusText.value,
    }
  })
})

function formatSize(bytes: number) {
  if (!bytes || bytes <= 0) return '未知'
  const units = ['B', 'KB', 'MB', 'GB', 'TB']
  let size = bytes
  let unitIndex = 0
  while (size >= 1024 && unitIndex < units.length - 1) {
    size /= 1024
    unitIndex += 1
  }
  return `${size.toFixed(size >= 100 || unitIndex === 0 ? 0 : 2)} ${units[unitIndex]}`
}

function formatSpeed(bytes: number) {
  if (bytes <= 0 || statusKey.value !== 'downloading') return '0 B/秒'
  return `${formatSize(bytes)}/秒`
}

async function loadTask() {
  try {
    const next = await invoke<TaskRow | null>('get_task', { taskId })
    if (!next) {
      error.value = '任务记录不存在'
      return
    }

    const now = Date.now()
    const sample = lastSample.value
    if (sample && next.downloaded_size >= sample.bytes) {
      const elapsed = Math.max(1, now - sample.at) / 1000
      speedBytes.value = (next.downloaded_size - sample.bytes) / elapsed
    }
    lastSample.value = { at: now, bytes: next.downloaded_size }
    task.value = next

    if (next.status.toLowerCase() === 'completed' && !completionShown.value) {
      completionShown.value = true
      await invoke('show_download_completed', { taskId })
      window.setTimeout(() => {
        void currentWindow.close()
      }, 500)
    }
  } catch (e) {
    error.value = String(e)
  }
}

async function pause() {
  if (!task.value || statusKey.value !== 'downloading') return
  await invoke('pause_task', { taskId })
  await loadTask()
}

async function resume() {
  if (!task.value || statusKey.value !== 'paused') return
  await invoke('resume_task', { taskId })
  await loadTask()
}

async function cancel() {
  await invoke('delete_task', { taskId })
  await currentWindow.close()
}

onMounted(() => {
  void loadTask()
  timer = window.setInterval(loadTask, 600)
})

onBeforeUnmount(() => {
  if (timer !== null) window.clearInterval(timer)
})
</script>

<template>
  <main class="download-progress">
    <section v-if="task" class="progress-panel">
      <header class="panel-header">
        <div class="heading">
          <div class="title-line">
            <span class="percent">{{ progress.toFixed(0) }}%</span>
            <div class="filename" :title="task.filename">{{ task.filename }}</div>
          </div>
        </div>
        <span class="status-pill" :class="statusKey">{{ statusText }}</span>
      </header>

      <div class="body">
        <div class="url-strip" :title="task.url">{{ task.url }}</div>

        <div class="metrics">
          <div class="metric">
            <span>文件大小</span>
            <strong>{{ formatSize(task.total_size) }}</strong>
          </div>
          <div class="metric">
            <span>已经下载</span>
            <strong>{{ formatSize(task.downloaded_size) }} · {{ progress.toFixed(2) }}%</strong>
          </div>
          <div class="metric">
            <span>传输速度</span>
            <strong>{{ formatSpeed(speedBytes) }}</strong>
          </div>
          <div class="metric">
            <span>剩余时间</span>
            <strong>{{ remainingText }}</strong>
          </div>
        </div>

        <div class="progress-bar" aria-label="总体下载进度">
          <span :style="{ width: `${progress}%` }"></span>
        </div>

        <div class="controls">
          <button class="action-button" type="button" @click="detailsVisible = !detailsVisible">
            {{ detailsVisible ? '隐藏线程细节' : '显示线程细节' }}
          </button>
          <div class="spacer"></div>
          <button v-if="statusKey === 'paused'" class="action-button" type="button" @click="resume">
            继续
          </button>
          <button v-else class="action-button" type="button" :disabled="statusKey !== 'downloading'" @click="pause">
            暂停
          </button>
          <button class="action-button danger" type="button" @click="cancel">取消</button>
        </div>

        <section v-if="detailsVisible" class="details">
          <div class="details-title">各线程的起始位置以及下载进度</div>
          <div class="thread-strip">
            <span
              v-for="row in detailRows"
              :key="row.index"
              :style="{ width: `${Math.max(2, 100 / detailRows.length)}%`, opacity: Math.max(0.3, row.percent / 100) }"
            ></span>
          </div>

          <div class="table-wrap">
            <table>
              <thead>
                <tr>
                  <th>N.</th>
                  <th>已经下载</th>
                  <th>信息</th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="row in detailRows" :key="row.index">
                  <td>{{ row.index }}</td>
                  <td>{{ formatSize(row.downloaded) }}</td>
                  <td>{{ row.status }}</td>
                </tr>
              </tbody>
            </table>
          </div>
        </section>

        <div v-if="error" class="error-box">{{ error }}</div>
      </div>
    </section>

    <div v-else class="loading">{{ error || '正在打开下载状态...' }}</div>
  </main>
</template>

<style>
.download-progress,
.download-progress * {
  box-sizing: border-box;
}

.download-progress {
  width: 100vw;
  height: 100vh;
  display: grid;
  place-items: center;
  overflow: hidden;
  padding: 14px;
  color: #f8fafc;
  background:
    linear-gradient(135deg, rgba(255, 138, 61, 0.16), transparent 34%),
    linear-gradient(215deg, rgba(45, 212, 191, 0.12), transparent 36%),
    linear-gradient(135deg, #10111d 0%, #171728 52%, #11131f 100%);
  font-family: "Aptos", "Segoe UI Variable", "Segoe UI", "Microsoft YaHei UI", sans-serif;
  font-size: 13px;
}

.download-progress .progress-panel,
.download-progress .loading {
  width: min(900px, 100%);
  height: min(100%, 560px);
  display: flex;
  flex-direction: column;
  overflow: hidden;
  border: 1px solid rgba(255, 255, 255, 0.13);
  border-radius: 10px;
  background: linear-gradient(145deg, rgba(255, 255, 255, 0.12), rgba(255, 255, 255, 0.055));
  box-shadow:
    0 24px 58px rgba(0, 0, 0, 0.38),
    inset 0 1px 0 rgba(255, 255, 255, 0.18);
}

.download-progress .loading {
  align-items: center;
  justify-content: center;
  height: 160px;
  color: rgba(255, 255, 255, 0.62);
}

.download-progress .panel-header {
  flex: 0 0 auto;
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 14px;
  padding: 16px 18px 12px;
  border-bottom: 1px solid rgba(255, 255, 255, 0.1);
  background: rgba(255, 255, 255, 0.04);
}

.download-progress .heading {
  min-width: 0;
}

.download-progress .eyebrow {
  margin-bottom: 7px;
  color: rgba(255, 255, 255, 0.56);
  font-size: 12px;
  line-height: 1;
}

.download-progress .title-line {
  min-width: 0;
  display: flex;
  align-items: flex-start;
  gap: 10px;
}

.download-progress .percent {
  flex: 0 0 auto;
  min-width: 54px;
  padding: 5px 8px;
  border-radius: 7px;
  color: #fff;
  background: linear-gradient(135deg, #ff8a3d, #f97316);
  font-size: 17px;
  font-weight: 800;
  line-height: 1;
  text-align: center;
}

.download-progress .filename {
  min-width: 0;
  display: -webkit-box;
  overflow: hidden;
  color: #fff;
  font-size: 16px;
  font-weight: 760;
  line-height: 1.35;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  word-break: break-all;
}

.download-progress .status-pill {
  flex: 0 0 auto;
  max-width: 180px;
  overflow: hidden;
  padding: 6px 10px;
  border: 1px solid rgba(59, 130, 246, 0.34);
  border-radius: 999px;
  color: #bfdbfe;
  background: rgba(59, 130, 246, 0.15);
  font-size: 12px;
  font-weight: 700;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.download-progress .status-pill.completed {
  color: #86efac;
  border-color: rgba(16, 185, 129, 0.34);
  background: rgba(16, 185, 129, 0.15);
}

.download-progress .status-pill.failed {
  color: #fecaca;
  border-color: rgba(239, 68, 68, 0.34);
  background: rgba(239, 68, 68, 0.13);
}

.download-progress .body {
  min-height: 0;
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 12px;
  overflow: hidden;
  padding: 14px 18px 16px;
}

.download-progress .url-strip {
  overflow: hidden;
  padding: 9px 10px;
  border: 1px solid rgba(255, 255, 255, 0.12);
  border-radius: 6px;
  color: rgba(255, 255, 255, 0.68);
  background: rgba(255, 255, 255, 0.06);
  font: 12px/1.35 "Cascadia Mono", Consolas, monospace;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.download-progress .metrics {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 10px;
}

.download-progress .metric {
  min-width: 0;
  display: grid;
  gap: 6px;
  padding: 11px 12px;
  border: 1px solid rgba(255, 255, 255, 0.1);
  border-radius: 7px;
  background: rgba(255, 255, 255, 0.055);
}

.download-progress .metric span {
  color: rgba(255, 255, 255, 0.5);
  font-size: 11px;
  line-height: 1;
}

.download-progress .metric strong {
  min-width: 0;
  overflow: hidden;
  color: #fff;
  font-family: "Cascadia Mono", Consolas, monospace;
  font-size: 13px;
  font-weight: 760;
  line-height: 1.2;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.download-progress .progress-bar {
  flex: 0 0 auto;
  height: 13px;
  overflow: hidden;
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.1);
}

.download-progress .progress-bar span {
  display: block;
  height: 100%;
  border-radius: inherit;
  background: linear-gradient(90deg, #ff8a3d, #2dd4bf);
  box-shadow: 0 0 18px rgba(45, 212, 191, 0.34);
  transition: width 0.24s ease;
}

.download-progress .controls {
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  gap: 10px;
}

.download-progress .spacer {
  flex: 1;
}

.download-progress .action-button {
  min-width: 108px;
  height: 34px;
  border: 1px solid rgba(255, 255, 255, 0.17);
  border-radius: 5px;
  color: rgba(255, 255, 255, 0.78);
  background: rgba(255, 255, 255, 0.075);
  cursor: pointer;
  font-size: 13px;
  font-weight: 650;
}

.download-progress .action-button:hover:not(:disabled) {
  color: #fff;
  background: rgba(255, 255, 255, 0.13);
}

.download-progress .action-button:disabled {
  cursor: not-allowed;
  opacity: 0.48;
}

.download-progress .action-button.danger:hover {
  color: #fecaca;
  border-color: rgba(239, 68, 68, 0.32);
  background: rgba(239, 68, 68, 0.13);
}

.download-progress .details {
  min-height: 0;
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 9px;
  overflow: hidden;
  padding-top: 2px;
}

.download-progress .details-title {
  color: rgba(255, 255, 255, 0.5);
  font-size: 12px;
  text-align: center;
}

.download-progress .thread-strip {
  flex: 0 0 auto;
  height: 10px;
  display: flex;
  overflow: hidden;
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.09);
}

.download-progress .thread-strip span {
  height: 100%;
  border-right: 1px solid rgba(255, 255, 255, 0.18);
  background: linear-gradient(90deg, #2dd4bf, #3b82f6);
}

.download-progress .table-wrap {
  min-height: 0;
  overflow: auto;
  border: 1px solid rgba(255, 255, 255, 0.1);
  border-radius: 7px;
}

.download-progress table {
  width: 100%;
  border-collapse: collapse;
  table-layout: fixed;
}

.download-progress th,
.download-progress td {
  height: 28px;
  padding: 0 10px;
  overflow: hidden;
  border-bottom: 1px solid rgba(255, 255, 255, 0.075);
  color: rgba(255, 255, 255, 0.72);
  font-size: 12px;
  text-align: left;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.download-progress th {
  color: rgba(255, 255, 255, 0.5);
  background: rgba(255, 255, 255, 0.075);
}

.download-progress td {
  background: rgba(255, 255, 255, 0.035);
}

.download-progress th:first-child,
.download-progress td:first-child {
  width: 56px;
}

.download-progress th:nth-child(2),
.download-progress td:nth-child(2) {
  width: 170px;
}

.download-progress .error-box {
  flex: 0 0 auto;
  padding: 9px 10px;
  border: 1px solid rgba(239, 68, 68, 0.34);
  border-radius: 5px;
  color: #fecaca;
  background: rgba(239, 68, 68, 0.12);
  font-size: 12px;
  line-height: 1.45;
}

@media (max-width: 760px) {
  .download-progress .metrics {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }

  .download-progress .panel-header,
  .download-progress .controls {
    align-items: stretch;
    flex-direction: column;
  }

  .download-progress .spacer {
    display: none;
  }
}
</style>

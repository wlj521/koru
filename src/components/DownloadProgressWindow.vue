<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { formatSize as formatSizeValue } from '../utils/format'
import { invoke } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { LogicalSize } from '@tauri-apps/api/dpi'
import type { TaskRow } from '../stores/download'

const currentWindow = getCurrentWindow()
const taskId = Number(currentWindow.label.replace(/^download-progress-/, ''))

const task = ref<TaskRow | null>(null)
const error = ref('')
const detailsVisible = ref(false)
const speedBytes = ref(0)
const completionShown = ref(false)
const lastSample = ref<{ at: number; bytes: number } | null>(null)
const maxProgress = ref(0)
let timer: number | null = null
/** 完成后延时关闭窗口的 timer，卸载时需要清理。 */
let closeTimer: number | null = null

const statusKey = computed(() => task.value?.status || '')

const statusText = computed(() => {
  if (statusKey.value === 'downloading') {
    if (task.value?.merge_phase === 'merging') return '正在合并音视频'
    if (task.value?.merge_phase === 'processing') return '正在处理音频'
    return '正在接收数据'
  }
  if (statusKey.value === 'paused') return '已暂停'
  if (statusKey.value === 'completed') return '下载完成'
  if (statusKey.value === 'failed') return failureTag(failureDetail.value)
  return '等待下载'
})

// 状态角标只有 160px 且单行省略，长错误塞进去就变成 "media request failed: e…"，
// 等于没告诉用户任何东西。所以：角标放一个能看懂的短标签，完整原因单独换行显示。
const failureDetail = computed(() =>
  statusKey.value === 'failed' ? task.value?.error_message || '' : '',
)

function failureTag(message: string) {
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

const rawProgress = computed(() => {
  if (!task.value) return 0
  if (statusKey.value === 'completed') return 100
  // YouTube 分阶段进度
  if (task.value.video_total || task.value.audio_total) {
    const vTotal = task.value.video_total || 0
    const aTotal = task.value.audio_total || 0
    const vDl = task.value.video_downloaded || 0
    const aDl = task.value.audio_downloaded || 0
    const hasVideo = vTotal > 0
    const hasAudio = aTotal > 0
    let pct = 0
    if (hasVideo && hasAudio) {
      // 视频 + 音频：视频占 0-50%，音频占 50-100%
      const vPct = Math.min(100, (vDl / vTotal) * 100)
      const aPct = Math.min(100, (aDl / aTotal) * 100)
      pct = (vPct + aPct) / 2
    } else if (hasVideo) {
      // 仅视频：映射到 0-50%，为后续音频预留空间
      pct = ((vDl / vTotal) * 100) / 2
    } else if (hasAudio) {
      // 仅音频：直接 0-100%
      pct = (aDl / aTotal) * 100
    }
    if (task.value.merge_phase === 'merging' || task.value.merge_phase === 'processing') {
      pct = 100
    }
    return Math.max(0, Math.min(100, pct))
  }
  // HLS VOD 时长进度
  if (task.value.hls_total_duration && task.value.hls_total_duration > 0) {
    return Math.max(0, Math.min(100,
      ((task.value.hls_finished_duration || 0) / task.value.hls_total_duration) * 100
    ))
  }
  if (task.value.total_size <= 0) return 0
  return Math.max(0, Math.min(100, (task.value.downloaded_size / task.value.total_size) * 100))
})

// 进度只增不减，防止视频完成→音频开始时进度条回缩。
// 用 watch 维护而不是在 computed 里写状态：computed 应当是纯函数，
// 副作用会让「何时重算」变得不可预测，且 restart 时这个值从不清零，
// 重新下载的任务进度条会一直卡在 100%。
const progress = computed(() => maxProgress.value)
watch(rawProgress, value => {
  if (value > maxProgress.value) maxProgress.value = value
})

// YouTube 分阶段进度
const isYoutubePhased = computed(() => {
  return !!(task.value?.video_total || task.value?.audio_total)
})

const videoProgress = computed(() => {
  if (!task.value?.video_total) return 0
  return Math.max(0, Math.min(100, ((task.value.video_downloaded || 0) / task.value.video_total) * 100))
})

const audioProgress = computed(() => {
  if (!task.value?.audio_total) return 0
  return Math.max(0, Math.min(100, ((task.value.audio_downloaded || 0) / task.value.audio_total) * 100))
})

const mergeStatus = computed(() => {
  const phase = task.value?.merge_phase
  if (!phase || phase === 'waiting') return '等待中'
  if (phase === 'merging') return '合并中...'
  if (phase === 'processing') return '处理中...'
  return '已完成'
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

// 统一实现见 src/utils/format.ts（此前 7 个组件各有一份）
function formatSize(bytes: number): string {
  return formatSizeValue(bytes, { empty: '未知' })
}

function formatSpeed(bytes: number) {
  if (bytes <= 0 || statusKey.value !== 'downloading') return '0 B/秒'
  return `${formatSize(bytes)}/秒`
}

/** 轮询与按钮触发的 loadTask 的序号，用于丢弃过期响应。 */
let loadSeq = 0

async function loadTask() {
  // 轮询（800ms）与按钮触发的 loadTask 会并发。没有序号时，先发出的慢响应可能晚于
  // 后发出的快响应落地，把新状态覆盖成旧快照（进度倒退、状态回退）。
  // 与 stores/download.ts 的 loadTasks 用同一套写法。
  const seq = ++loadSeq
  try {
    const next = await invoke<TaskRow | null>('get_task', { taskId })
    if (seq !== loadSeq) return
    if (!next) {
      error.value = '任务记录不存在'
      return
    }

    const now = Date.now()
    const sample = lastSample.value
    // 已下载字节变小 = 任务被重新下载了（restart 会把进度清零）。
    // 此时必须重置「只增不减」的封顶值和测速采样，否则进度条卡在 100%。
    if (sample && next.downloaded_size < sample.bytes) {
      maxProgress.value = 0
      speedBytes.value = 0
      lastSample.value = { at: now, bytes: next.downloaded_size }
    } else if (sample) {
      const elapsed = Math.max(1, now - sample.at) / 1000
      speedBytes.value = (next.downloaded_size - sample.bytes) / elapsed
      lastSample.value = { at: now, bytes: next.downloaded_size }
    } else {
      lastSample.value = { at: now, bytes: next.downloaded_size }
    }
    task.value = next

    if (next.status === 'completed' && !completionShown.value) {
      completionShown.value = true
      await invoke('show_download_completed', { taskId })
      // 保存 timer id，卸载时清理，避免窗口关掉后还去 close 一个已销毁的窗口
      closeTimer = window.setTimeout(() => {
        void currentWindow.close()
      }, 500)
    }
    // 这里刻意不调 resizeToFitContent：进度变化不影响面板高度，见 layoutSignature。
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
  try {
    await invoke('delete_task', { taskId, deleteFiles: false })
  } catch { /* ignore: task may already be gone */ }
  await currentWindow.close()
}

const INITIAL_HEIGHT = 400

async function resizeToFitContent() {
  await nextTick()
  const panel = document.querySelector('.progress-panel') as HTMLElement | null
  if (!panel) return
  const clone = panel.cloneNode(true) as HTMLElement
  clone.style.position = 'fixed'
  clone.style.visibility = 'hidden'
  clone.style.height = 'auto'
  clone.style.maxHeight = 'none'
  clone.style.flex = 'none'
  clone.style.width = `${panel.clientWidth}px`
  clone.style.overflow = 'visible'
  document.body.appendChild(clone)
  const measured = Math.ceil(clone.scrollHeight) + 16
  document.body.removeChild(clone)
  const height = Math.max(INITIAL_HEIGHT, measured)
  const scaleFactor = await currentWindow.scaleFactor()
  const current = await currentWindow.innerSize()
  const logicalHeight = Math.round(current.height / scaleFactor)
  if (Math.abs(logicalHeight - height) > 4) {
    const logicalWidth = Math.round(current.width / scaleFactor)
    await currentWindow.setSize(new LogicalSize(logicalWidth, height))
    await currentWindow.center()
  }
}

/**
 * 只有会改变面板高度的状态才需要重新量高。
 *
 * 原先每个轮询 tick（800ms）都 clone 整块 DOM 量 scrollHeight：一小时的下载约
 * 4500 次 DOM 克隆 + 强制同步布局 + 两次窗口 IPC（scaleFactor/innerSize），而且
 * 一旦高度变化 setSize+center 会让窗口反复漂移。任务进行中真正会变的只是文字
 * 长度，不影响高度；高度只随这几个结构性的 v-if 变化。
 */
const layoutSignature = computed(() =>
  [
    task.value ? 1 : 0,
    failureDetail.value ? 1 : 0,
    isYoutubePhased.value ? 1 : 0,
    detailsVisible.value ? 1 : 0,
    error.value ? 1 : 0,
  ].join('|'),
)

watch(layoutSignature, () => { void resizeToFitContent() })

onMounted(() => {
  // 首次量高由上面的 layoutSignature watch 触发（task 从空到有值）。
  // 800ms 一次的 IPC + SQLite 查询对长任务负担偏重；再短对进度观感没有区别。
  timer = window.setInterval(loadTask, 800)
  void loadTask()
})

onBeforeUnmount(() => {
  if (timer !== null) window.clearInterval(timer)
  if (closeTimer !== null) window.clearTimeout(closeTimer)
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
        <span class="status-pill" :class="statusKey" :title="failureDetail || undefined">{{ statusText }}</span>
      </header>

      <div class="body">
        <div class="url-strip" :title="task.url">{{ task.url }}</div>

        <div v-if="failureDetail" class="error-box">{{ failureDetail }}</div>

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

        <!-- YouTube 分阶段进度（IDM 风格） -->
        <div v-if="isYoutubePhased" class="phased-progress">
          <div class="phase-row">
            <span class="phase-label">视频</span>
            <div class="phase-bar">
              <span :style="{ width: `${videoProgress}%` }"></span>
            </div>
            <span class="phase-text">{{ videoProgress.toFixed(0) }}%</span>
          </div>
          <div class="phase-row">
            <span class="phase-label">音频</span>
            <div class="phase-bar">
              <span :style="{ width: `${audioProgress}%` }"></span>
            </div>
            <span class="phase-text">{{ audioProgress.toFixed(0) }}%</span>
          </div>
          <div class="phase-row">
            <span class="phase-label">合并</span>
            <div class="phase-status" :class="{ active: task?.merge_phase === 'merging' }">{{ mergeStatus }}</div>
          </div>
        </div>

        <div class="controls">
          <button class="w-btn" type="button" @click="detailsVisible = !detailsVisible">
            {{ detailsVisible ? '隐藏线程细节' : '显示线程细节' }}
          </button>
          <div class="spacer"></div>
          <button v-if="statusKey === 'paused'" class="w-btn w-btn--primary" type="button" @click="resume">
            继续
          </button>
          <button v-else class="w-btn w-btn--primary" type="button" :disabled="statusKey !== 'downloading'" @click="pause">
            暂停
          </button>
          <button class="w-btn w-btn--danger" type="button" @click="cancel">取消</button>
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
  display: flex;
  align-items: stretch;
  justify-content: center;
  overflow: hidden;
  padding: 8px;
  color: var(--color-text);
  background: var(--bg-gradient);
  font-family: var(--font-sans);
  font-size: 13px;
}

.download-progress .progress-panel,
.download-progress .loading {
  width: min(900px, 100%);
  max-height: 100%;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  border: var(--glass-border-width) solid var(--glass-border);
  border-radius: 10px;
  background: var(--glass-bg);
  box-shadow: var(--shadow-lg), var(--glass-shadow);
}

.download-progress .loading {
  align-items: center;
  justify-content: center;
  height: 160px;
  color: var(--color-text-muted);
}

.download-progress .panel-header {
  flex: 0 0 auto;
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 14px;
  padding: 12px 18px 10px;
  border-bottom: 1px solid var(--color-border);
  background: var(--color-dialog-header-bg);
}

.download-progress .heading {
  min-width: 0;
}

.download-progress .title-line {
  min-width: 0;
  display: flex;
  align-items: flex-start;
  gap: 10px;
}

.download-progress .percent {
  flex: 0 0 auto;
  min-width: 52px;
  padding: 5px 8px;
  border-radius: 7px;
  color: var(--color-text);
  background: linear-gradient(135deg, var(--color-primary), var(--color-primary-hover));
  font-size: 15px;
  font-weight: 700;
  line-height: 1;
  text-align: center;
}

.download-progress .filename {
  min-width: 0;
  display: -webkit-box;
  overflow: hidden;
  color: var(--color-text);
  font-size: 15px;
  font-weight: 600;
  line-height: 1.35;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  line-clamp: 2;
  word-break: break-all;
}

.download-progress .status-pill {
  flex: 0 0 auto;
  max-width: 160px;
  overflow: hidden;
  padding: 5px 10px;
  border: 1px solid var(--color-status-downloading-border);
  border-radius: 999px;
  color: var(--color-status-downloading);
  background: var(--color-status-downloading-bg);
  font-size: 12px;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.download-progress .status-pill.completed {
  color: var(--color-status-completed);
  border-color: var(--color-status-completed-border);
  background: var(--color-status-completed-bg);
}

.download-progress .status-pill.failed {
  color: var(--color-status-failed);
  border-color: var(--color-status-failed-border);
  background: var(--color-status-failed-bg);
}

.download-progress .body {
  min-height: 0;
  display: flex;
  flex-direction: column;
  gap: 10px;
  overflow: hidden;
  padding: 10px 18px 12px;
}

.download-progress .url-strip {
  overflow: hidden;
  padding: 8px 10px;
  border: 1px solid var(--color-border);
  border-radius: 6px;
  color: var(--color-text-secondary);
  background: var(--color-panel);
  font: 12px/1.35 var(--font-mono);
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
  gap: 5px;
  padding: 10px 12px;
  border: 1px solid var(--color-border);
  border-radius: 8px;
  background: var(--color-panel);
}

.download-progress .metric span {
  color: var(--color-text-muted);
  font-size: 11px;
  line-height: 1;
}

.download-progress .metric strong {
  min-width: 0;
  overflow: hidden;
  color: var(--color-text);
  font-family: var(--font-mono);
  font-size: 13px;
  font-weight: 600;
  line-height: 1.2;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.download-progress .progress-bar {
  flex: 0 0 auto;
  height: 10px;
  overflow: hidden;
  border-radius: 999px;
  background: var(--color-panel);
}

.download-progress .progress-bar span {
  display: block;
  height: 100%;
  border-radius: inherit;
  background: var(--color-progress-fill);
  box-shadow: 0 0 18px var(--color-primary-glow);
  transition: width 0.24s ease;
}

/* YouTube 分阶段进度 */
.download-progress .phased-progress {
  flex: 0 0 auto;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.download-progress .phase-row {
  display: flex;
  align-items: center;
  gap: 10px;
}

.download-progress .phase-label {
  flex: 0 0 32px;
  color: var(--color-text-muted);
  font-size: 12px;
  font-weight: 500;
  text-align: right;
}

.download-progress .phase-bar {
  flex: 1;
  height: 8px;
  overflow: hidden;
  border-radius: 999px;
  background: var(--color-panel);
}

.download-progress .phase-bar span {
  display: block;
  height: 100%;
  border-radius: inherit;
  transition: width 0.24s ease;
}

.download-progress .phase-row:first-child .phase-bar span {
  background: var(--color-primary);
}

.download-progress .phase-row:nth-child(2) .phase-bar span {
  background: #22c55e;
}

.download-progress .phase-text {
  flex: 0 0 42px;
  color: var(--color-text);
  font-family: var(--font-mono);
  font-size: 12px;
  font-weight: 600;
  text-align: right;
}

.download-progress .phase-status {
  flex: 1;
  color: var(--color-text-muted);
  font-size: 12px;
}

.download-progress .phase-status.active {
  color: var(--color-primary);
  font-weight: 600;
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

/* 按钮样式由共享 src/styles/window.css（w-btn 体系）提供；此处加宽按钮 */
.download-progress .controls .w-btn {
  min-width: 120px;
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
  color: var(--color-text-muted);
  font-size: 12px;
  text-align: center;
}

.download-progress .thread-strip {
  flex: 0 0 auto;
  height: 10px;
  display: flex;
  overflow: hidden;
  border-radius: 999px;
  background: var(--color-panel);
}

.download-progress .thread-strip span {
  height: 100%;
  border-right: 1px solid var(--color-border);
  background: var(--color-progress-fill);
}

.download-progress .table-wrap {
  min-height: 0;
  overflow: auto;
  border: 1px solid var(--color-border);
  border-radius: 8px;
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
  border-bottom: 1px solid var(--color-border);
  color: var(--color-text-secondary);
  font-size: 12px;
  text-align: left;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.download-progress th {
  color: var(--color-text-muted);
  background: var(--color-panel);
}

.download-progress td {
  background: var(--color-panel);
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
  /* 错误里带 500 字符的直链，没有断行点就会被横向裁掉；超长时自身滚动而不是撑破面板 */
  max-height: 132px;
  overflow-y: auto;
  overflow-wrap: anywhere;
  padding: 9px 10px;
  border: 1px solid var(--color-status-failed-border);
  border-radius: 5px;
  color: var(--color-status-failed);
  background: var(--color-status-failed-bg);
  font-size: 12px;
  line-height: 1.45;
  white-space: normal;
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

<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'
import { listen } from '@tauri-apps/api/event'

interface CompressParams {
  mode: string
  encoder: string | null
  crf: number | null
  preset: string | null
  resolution: string | null
  fps: number | null
  audio_codec: string | null
  audio_bitrate: string | null
  audio_sample_rate: number | null
  video_bitrate: string | null
  maxrate: string | null
  target_ratio: number | null
}

interface CompressTask {
  id: number
  input_path: string
  output_path: string
  filename: string
  preset: string | null
  params: CompressParams | null
  status: string
  file_size: number
  progress: number
  error_message: string | null
  created_at: string
}

interface VideoProbeInfo {
  bitrate: number | null
  video_codec: string | null
  audio_codec: string | null
  audio_bitrate: number | null
  width: number | null
  height: number | null
  duration: number | null
}

const MODES = [
  { key: 'compress', label: '视频压缩' },
  { key: 'convert', label: '格式转换' },
  { key: 'extract_audio', label: '提取音频' },
] as const

const tasks = ref<CompressTask[]>([])
const currentMode = ref<string>('compress')
const compressionRatio = ref(80) // percentage: output = ratio% of original
const probeInfo = ref<VideoProbeInfo | null>(null)
const probeWarning = ref('')

const busy = ref(false)

const isCompressMode = computed(() => currentMode.value === 'compress')
const isAudioMode = computed(() => currentMode.value === 'extract_audio')
const isConvertMode = computed(() => currentMode.value === 'convert')

const modeVerb = computed(() => {
  switch (currentMode.value) {
    case 'compress': return '压缩'
    case 'convert': return '转换'
    case 'extract_audio': return '提取'
    default: return '处理'
  }
})

// Quality description based on ratio
const ratioDescription = computed(() => {
  const r = compressionRatio.value
  if (r <= 35) return '画质一般，适合存档'
  if (r <= 50) return '画质良好，推荐'
  if (r <= 70) return '画质优秀'
  return '画质接近原始'
})

const SLIDER_MIN = 30
const SLIDER_MAX = 90
const SLIDER_STEP = 10

// Estimated output size
const estimatedSize = computed(() => null)

const hasPendingTasks = computed(() => tasks.value.some(t => t.status === 'pending'))
const hasActiveTasks = computed(() => tasks.value.some(t => t.status === 'compressing'))
const hasDoneTasks = computed(() => tasks.value.some(t => t.status === 'completed' || t.status === 'failed'))
const pendingCount = computed(() => tasks.value.filter(t => t.status === 'pending').length)
const compressingCount = computed(() => tasks.value.filter(t => t.status === 'compressing').length)

const statusSummary = computed(() => {
  const c = compressingCount.value
  const p = pendingCount.value
  const verb = modeVerb.value
  const parts: string[] = []
  if (c > 0) parts.push(`${verb}中 ${c}/${tasks.value.length}`)
  if (p > 0) parts.push(`等待 ${p}`)
  if (parts.length === 0 && tasks.value.length > 0) {
    const done = tasks.value.filter(t => t.status === 'completed').length
    const failed = tasks.value.filter(t => t.status === 'failed').length
    parts.push(`完成 ${done}`)
    if (failed > 0) parts.push(`失败 ${failed}`)
  }
  return parts.join(' | ') || '空闲'
})

function buildParams(): CompressParams {
  if (isConvertMode.value) {
    return {
      mode: 'convert', encoder: null, crf: null, preset: null,
      resolution: null, fps: null,
      audio_codec: null, audio_bitrate: null, audio_sample_rate: null,
      video_bitrate: null, maxrate: null, target_ratio: null,
    }
  }
  if (isAudioMode.value) {
    return {
      mode: 'extract_audio',
      encoder: 'libmp3lame',
      crf: null, preset: null, resolution: null, fps: null,
      audio_codec: 'libmp3lame',
      audio_bitrate: '192k',
      audio_sample_rate: null,
      video_bitrate: null, maxrate: null, target_ratio: null,
    }
  }
  // Compress mode
  const ratio = compressionRatio.value / 100
  return {
    mode: 'compress',
    encoder: 'libx264', crf: null, preset: 'medium',
    resolution: null, fps: null,
    audio_codec: 'aac', audio_bitrate: null, audio_sample_rate: null,
    video_bitrate: null, maxrate: null,
    target_ratio: ratio,
  }
}

function onModeChange() {
  probeInfo.value = null
  probeWarning.value = ''
}

async function selectFiles() {
  const selected = await open({
    multiple: true,
    filters: [{
      name: '视频/音频',
      extensions: ['mp4', 'mkv', 'avi', 'mov', 'webm', 'flv', 'wmv', 'ts', 'm4v', 'mp3', 'wav', 'flac', 'aac', 'ogg'],
    }],
  })
  if (!selected) return
  const files = Array.isArray(selected) ? selected : [selected]
  await addFiles(files)
}

async function selectFolder() {
  const selected = await open({ directory: true })
  if (!selected) return
  await invoke<number[]>('add_compress_tasks', {
    files: Array.isArray(selected) ? selected : [selected],
    params: buildParams(),
  })
  await loadTasks()
}

async function addFiles(files: string[]) {
  if (files.length === 0) return
  busy.value = true
  try {
    if (files.length === 1 && isCompressMode.value) {
      await probeFile(files[0])
    }
    await invoke<number[]>('add_compress_tasks', { files, params: buildParams() })
    await loadTasks()
  } finally {
    busy.value = false
  }
}

async function probeFile(path: string) {
  try {
    const info = await invoke<VideoProbeInfo>('probe_video', { path })
    probeInfo.value = info
    probeWarning.value = ''
    if (info.bitrate && isCompressMode.value) {
      if (info.video_codec === 'hevc' || info.video_codec === 'vp9' || info.video_codec === 'av1') {
        probeWarning.value = `源视频使用 ${info.video_codec} 编码，转为 H.264 后体积可能增大`
      } else if (info.video_codec === 'h264' && compressionRatio.value >= 80) {
        probeWarning.value = `源视频已是 H.264 编码，当前压缩比例较小，效果可能不明显`
      }
    }
  } catch {
    probeInfo.value = null
    probeWarning.value = ''
  }
}

async function loadTasks() {
  try {
    tasks.value = await invoke<CompressTask[]>('list_compress_tasks')
  } catch {
    tasks.value = []
  }
}

async function startAll() {
  const ids = tasks.value.filter(t => t.status === 'pending').map(t => t.id)
  if (ids.length === 0) return
  for (const t of tasks.value) {
    if (t.status === 'pending') {
      t.progress = 0
      t.status = 'compressing'
    }
  }
  busy.value = true
  try {
    await invoke('start_compress', { taskIds: ids, params: buildParams() })
    await loadTasks()
  } finally {
    busy.value = false
  }
}

async function cancelTask(taskId: number) {
  busy.value = true
  try {
    await invoke('cancel_compress', { taskId })
    await loadTasks()
  } finally {
    busy.value = false
  }
}

async function clearDone() {
  busy.value = true
  try {
    await invoke('cleanup_compress_tasks')
    await loadTasks()
  } finally {
    busy.value = false
  }
}

async function deleteTask(task: CompressTask) {
  if (task.status === 'compressing') {
    await invoke('cancel_compress', { taskId: task.id })
  }
  await invoke('delete_compress_task', { taskId: task.id })
  await loadTasks()
}

function formatSize(bytes: number) {
  if (!bytes || bytes <= 0) return '-'
  const units = ['B', 'KB', 'MB', 'GB', 'TB']
  let size = bytes
  let i = 0
  while (size >= 1024 && i < units.length - 1) {
    size /= 1024
    i++
  }
  return `${size.toFixed(size >= 100 || i === 0 ? 0 : 1)} ${units[i]}`
}

function progressClass(task: CompressTask) {
  if (task.status === 'compressing') return 'fill fill-active'
  if (task.status === 'completed') return 'fill fill-done'
  if (task.status === 'failed') return 'fill fill-failed'
  return 'fill'
}

function statusBadgeClass(status: string) {
  if (status === 'compressing') return 'compressing'
  if (status === 'completed') return 'completed'
  if (status === 'failed') return 'failed'
  return ''
}

function statusLabel(status: string, task?: CompressTask) {
  if (status === 'pending') return '等待中'
  if (status === 'compressing') {
    const m = task?.params?.mode
    if (m === 'convert') return '转换中'
    if (m === 'extract_audio') return '提取中'
    return '压缩中'
  }
  if (status === 'completed') {
    const m = task?.params?.mode
    if (m === 'convert') return '已转换'
    if (m === 'extract_audio') return '已提取'
    return '已压缩'
  }
  if (status === 'failed') return '失败'
  return status
}

let unlisten: (() => void) | null = null

onMounted(async () => {
  await loadTasks()
  unlisten = await listen('compress-tasks-changed', () => {
    void loadTasks()
  })
})

onBeforeUnmount(() => {
  unlisten?.()
})
</script>

<template>
  <main class="compress-window">
    <header class="header glass">
      <div class="header-left">
        <div class="header-mark" aria-hidden="true">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <polygon points="23 7 16 12 23 17 23 7"/>
            <rect x="1" y="5" width="15" height="14" rx="2" ry="2"/>
          </svg>
        </div>
        <span class="app-title">视频压缩</span>
      </div>
      <div class="header-right">
        <button class="btn" type="button" @click="selectFiles" :disabled="busy">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <path d="M12 5v14"/><path d="M5 12h14"/>
          </svg>
          <span>选择文件</span>
        </button>
        <button class="btn" type="button" @click="selectFolder" :disabled="busy">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/>
          </svg>
          <span>添加文件夹</span>
        </button>
        <div class="header-spacer"></div>
        <button class="btn primary" type="button" @click="startAll" :disabled="busy || !hasPendingTasks">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <polygon points="5 3 19 12 5 21 5 3"/>
          </svg>
          <span>开始{{ modeVerb }}</span>
        </button>
        <button class="btn" type="button" @click="clearDone" :disabled="busy || !hasDoneTasks">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <path d="M3 6h18"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/><path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>
          </svg>
          <span>清空已完成</span>
        </button>
      </div>
    </header>

    <section class="params-panel glass">
      <!-- Mode tabs -->
      <div class="mode-tabs">
        <button
          v-for="m in MODES"
          :key="m.key"
          :class="['mode-tab', { active: currentMode === m.key }]"
          type="button"
          @click="currentMode = m.key; onModeChange()"
        >
          {{ m.label }}
        </button>
      </div>

      <!-- Compress mode: ratio slider -->
      <div v-if="isCompressMode" class="slider-section">
        <div class="slider-meta">
          <span class="slider-label">压缩比例</span>
          <span class="slider-value" aria-live="polite">{{ compressionRatio }}%</span>
        </div>

        <div class="slider-stage">
          <input
            type="range"
            class="ratio-slider"
            v-model.number="compressionRatio"
            :min="SLIDER_MIN"
            :max="SLIDER_MAX"
            :step="SLIDER_STEP"
            aria-label="压缩比例"
          />
          <div class="slider-anchors">
            <span>极致压缩</span>
            <span>保留画质</span>
          </div>
        </div>
      </div>

      <!-- Audio mode hint -->
      <div v-if="isAudioMode" class="params-row">
        <span class="param-hint">提取音频将移除视频画面，仅保留音轨（MP3 192kbps）</span>
      </div>

      <div v-if="probeWarning" class="probe-warning">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <path d="M10.29 3.86L1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 0z"/>
          <line x1="12" y1="9" x2="12" y2="13"/><line x1="12" y1="17" x2="12.01" y2="17"/>
        </svg>
        <span>{{ probeWarning }}</span>
      </div>
      <div v-if="probeInfo && probeInfo.bitrate" class="probe-info">
        <span>源码率: {{ Math.round(probeInfo.bitrate / 1000) }}kbps</span>
        <span v-if="probeInfo.video_codec">视频: {{ probeInfo.video_codec }}</span>
        <span v-if="probeInfo.width && probeInfo.height">{{ probeInfo.width }}x{{ probeInfo.height }}</span>
      </div>
    </section>

    <section class="task-list glass">
      <div v-if="tasks.length === 0" class="empty-state">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
          <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/>
        </svg>
        <span>拖拽文件到此处，或点击「选择文件」添加</span>
      </div>

      <div v-else class="task-table">
        <div class="table-header">
          <span class="col-name">文件名</span>
          <span class="col-size">大小</span>
          <span class="col-progress">进度</span>
          <span class="col-status">状态</span>
          <span class="col-action">操作</span>
        </div>
        <div v-for="task in tasks" :key="task.id" class="table-row">
          <span class="col-name" :title="task.filename">{{ task.filename }}</span>
          <span class="col-size">{{ formatSize(task.file_size) }}</span>
          <span class="col-progress">
            <div class="progress-bar">
              <span :class="progressClass(task)" :style="{ width: `${task.progress}%` }"></span>
            </div>
            <span class="progress-text">{{ Math.round(task.progress) }}%</span>
          </span>
          <span class="col-status">
            <span class="status-badge" :class="statusBadgeClass(task.status)">
              {{ statusLabel(task.status, task) }}
            </span>
          </span>
          <span class="col-action">
            <button v-if="task.status === 'pending'" class="icon-btn success" type="button" title="开始"
              @click="invoke('start_compress', { taskIds: [task.id], params: buildParams() }).then(loadTasks)">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="5 3 19 12 5 21 5 3"/></svg>
            </button>
            <button v-if="task.status === 'compressing'" class="icon-btn warning" type="button" title="取消"
              @click="cancelTask(task.id)">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="6" y="6" width="12" height="12" rx="1"/></svg>
            </button>
            <button v-if="task.status === 'completed' || task.status === 'failed'" class="icon-btn success" type="button" title="重新开始"
              @click="invoke('start_compress', { taskIds: [task.id], params: buildParams() }).then(loadTasks)">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="5 3 19 12 5 21 5 3"/></svg>
            </button>
            <button class="icon-btn danger" type="button" title="删除" @click="deleteTask(task)">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="18" y1="6" x2="6" y2="18"/><line x1="6" y1="6" x2="18" y2="18"/></svg>
            </button>
          </span>
        </div>
      </div>
    </section>

    <footer class="status-bar glass">
      <span class="status-text">{{ statusSummary }}</span>
    </footer>
  </main>
</template>

<style scoped>
.compress-window,
.compress-window * {
  box-sizing: border-box;
}

.compress-window {
  width: 100vw;
  height: 100vh;
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 6px;
  overflow: hidden;
  color: var(--color-text);
  background: var(--bg-gradient);
  font-family: var(--font-sans);
  font-size: var(--font-size-base);
  -webkit-font-smoothing: antialiased;
  -moz-osx-font-smoothing: grayscale;
}

.compress-window::before {
  content: '';
  position: fixed;
  inset: 0;
  pointer-events: none;
  background: radial-gradient(ellipse 80% 60% at 20% 10%, var(--color-primary-glow) 0%, transparent 60%);
  z-index: 0;
}

.compress-window > * {
  position: relative;
  z-index: 1;
}

.header {
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 0 12px;
  border-radius: var(--radius-lg);
  min-height: 48px;
}

.header-left {
  display: flex;
  align-items: center;
  gap: 8px;
}

.app-title {
  font-size: var(--font-size-md);
  font-weight: 600;
  color: var(--color-text);
}

.header-mark {
  width: 36px;
  height: 36px;
  display: grid;
  place-items: center;
  border-radius: 8px;
  color: var(--color-primary-text);
  background: var(--color-primary-gradient);
  flex-shrink: 0;
}

.header-mark svg {
  width: 20px;
  height: 20px;
}

.header-right {
  display: flex;
  align-items: center;
  gap: 4px;
  margin-left: auto;
}

.header-spacer {
  width: 1px;
  height: 20px;
  background: var(--color-border);
  margin: 0 4px;
}

.btn {
  height: 32px;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 0 10px;
  border: 1px solid var(--color-input-border);
  border-radius: var(--radius-sm);
  color: var(--color-text-secondary);
  background: var(--color-input-bg);
  cursor: pointer;
  font-size: var(--font-size-xs);
  font-weight: 500;
  transition: all 0.15s;
  white-space: nowrap;
}

.btn svg {
  width: 15px;
  height: 15px;
  flex-shrink: 0;
  opacity: 0.7;
  transition: opacity 0.15s;
}

.btn:hover:not(:disabled) {
  color: var(--color-text);
  border-color: var(--color-primary);
}

.btn:hover:not(:disabled) svg {
  opacity: 1;
}

.btn:disabled {
  cursor: not-allowed;
  opacity: 0.45;
}

.btn.primary {
  color: var(--color-primary-text);
  background: var(--color-primary-gradient);
  border-color: transparent;
  font-weight: 600;
}

.btn.primary:hover:not(:disabled) {
  filter: brightness(1.1);
  box-shadow: var(--shadow-glow-primary);
}

.btn.primary svg {
  opacity: 1;
}

.btn-text {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  padding: 0 8px;
  border: none;
  background: none;
  color: var(--color-text-muted);
  cursor: pointer;
  font-size: var(--font-size-xs);
  font-weight: 500;
  transition: color 0.15s;
}

.btn-text:hover {
  color: var(--color-text-secondary);
}

.chevron {
  width: 14px;
  height: 14px;
  transition: transform 0.2s;
}

.chevron.open {
  transform: rotate(180deg);
}

.params-panel {
  flex: 0 0 auto;
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 10px 14px;
  border-radius: var(--radius-lg);
}

/* Mode tabs */
.mode-tabs {
  display: flex;
  gap: 4px;
}

.mode-tab {
  padding: 6px 16px;
  border: 1px solid var(--color-input-border);
  border-radius: 6px;
  background: var(--color-input-bg);
  color: var(--color-text-secondary);
  font-size: var(--font-size-xs);
  font-weight: 500;
  cursor: pointer;
  transition: all 0.15s;
}

.mode-tab:hover {
  border-color: var(--color-primary);
  color: var(--color-text);
}

.mode-tab.active {
  background: var(--color-primary-gradient);
  border-color: transparent;
  color: var(--color-primary-text);
  font-weight: 600;
}

/* === Slider: thick gradient track + frosted-glass bead thumb === */
.slider-section {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 2px 0 4px;
}

.slider-meta {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  min-height: 14px;
}

.slider-label {
  font-size: 10px;
  font-weight: 600;
  color: var(--color-text-secondary);
  letter-spacing: 0.12em;
  text-transform: uppercase;
}

.slider-value {
  font-size: 12px;
  font-weight: 600;
  font-family: var(--font-mono);
  font-variant-numeric: tabular-nums;
  color: var(--color-text);
}

/* --- Stage --- */
.slider-stage {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

/* --- Native range input --- */
.ratio-slider {
  -webkit-appearance: none;
  appearance: none;
  width: 100%;
  height: 14px;
  background: transparent;
  outline: none;
  cursor: pointer;
  margin: 0;
}

/* Thick gradient track (tube look) */
.ratio-slider::-webkit-slider-runnable-track {
  height: 14px;
  border-radius: 999px;
  border: none;
  background: linear-gradient(
    90deg,
    #38bdf8 0%,
    #818cf8 50%,
    #c084fc 100%
  );
  box-shadow:
    inset 0 1.5px 3px rgba(0, 0, 0, 0.32),
    inset 0 -0.5px 0 rgba(255, 255, 255, 0.12),
    0 0 14px rgba(129, 140, 248, 0.3);
}

.ratio-slider::-moz-range-track {
  height: 14px;
  border-radius: 999px;
  border: none;
  background: linear-gradient(
    90deg,
    #38bdf8 0%,
    #818cf8 50%,
    #c084fc 100%
  );
  box-shadow:
    inset 0 1.5px 3px rgba(0, 0, 0, 0.32),
    inset 0 -0.5px 0 rgba(255, 255, 255, 0.12),
    0 0 14px rgba(129, 140, 248, 0.3);
}

.ratio-slider::-moz-range-progress {
  background: transparent;
  height: 14px;
}

/* Frosted-glass frame thumb: track blurs through, white outline */
.ratio-slider::-webkit-slider-thumb {
  -webkit-appearance: none;
  width: 28px;
  height: 16px;
  border-radius: 7px;
  background: rgba(255, 255, 255, 0.35);
  backdrop-filter: blur(10px) saturate(180%);
  -webkit-backdrop-filter: blur(10px) saturate(180%);
  border: 1.5px solid rgba(255, 255, 255, 0.85);
  box-shadow: none;
  cursor: grab;
  margin-top: -1px;
  transition:
    transform 0.16s cubic-bezier(0.4, 0, 0.2, 1),
    background 0.16s ease,
    border-color 0.16s ease;
}

.ratio-slider:hover::-webkit-slider-thumb {
  transform: scale(1.05);
  background: rgba(255, 255, 255, 0.5);
}

.ratio-slider:active::-webkit-slider-thumb {
  cursor: grabbing;
  transform: scale(1.1);
  background: rgba(255, 255, 255, 0.6);
  border-color: var(--color-primary);
  box-shadow: 0 0 0 2px var(--color-primary-soft);
}

.ratio-slider:focus-visible::-webkit-slider-thumb {
  border-color: var(--color-primary);
  box-shadow: 0 0 0 3px var(--color-primary-soft);
}

.ratio-slider::-moz-range-thumb {
  width: 28px;
  height: 16px;
  border-radius: 7px;
  background: rgba(255, 255, 255, 0.35);
  border: 1.5px solid rgba(255, 255, 255, 0.85);
  box-shadow: none;
  cursor: grab;
  transition:
    transform 0.16s cubic-bezier(0.4, 0, 0.2, 1),
    background 0.16s ease,
    border-color 0.16s ease;
}

.ratio-slider:hover::-moz-range-thumb {
  transform: scale(1.05);
  background: rgba(255, 255, 255, 0.5);
}

.ratio-slider:active::-moz-range-thumb {
  cursor: grabbing;
  transform: scale(1.1);
  background: rgba(255, 255, 255, 0.6);
  border-color: var(--color-primary);
  box-shadow: 0 0 0 2px var(--color-primary-soft);
}

/* --- Anchors --- */
.slider-anchors {
  display: flex;
  justify-content: space-between;
  padding: 0 2px;
  font-size: 10px;
  letter-spacing: 0.14em;
  text-transform: uppercase;
  color: var(--color-text-muted);
  font-weight: 500;
  font-family: var(--font-sans);
}

.params-row {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

.params-row.advanced {
  padding-top: 6px;
  border-top: 1px solid var(--color-border);
}

.param-label {
  color: var(--color-text-muted);
  font-size: var(--font-size-xs);
  font-weight: 500;
  white-space: nowrap;
}

.param-select {
  height: 28px;
  padding: 0 8px;
  border: 1px solid var(--color-input-border);
  border-radius: 6px;
  color: var(--color-text);
  background: var(--color-input-bg);
  font-size: var(--font-size-xs);
  cursor: pointer;
  transition: border-color 0.15s;
}

.param-select:focus {
  outline: none;
  border-color: var(--color-primary);
  box-shadow: 0 0 0 2px var(--color-input-focus-ring);
}

.param-select-sm {
  width: 70px;
}

.param-hint {
  color: var(--color-text-muted);
  font-size: 11px;
  font-style: italic;
}

.advanced-hint {
  width: 100%;
  padding: 6px 10px;
  margin-top: 4px;
  border-radius: 6px;
  background: var(--color-primary-soft);
  color: var(--color-text-secondary);
  font-size: 11px;
  line-height: 1.5;
}

.task-list {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  border-radius: var(--radius-lg);
}

.empty-state {
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 12px;
  color: var(--color-text-muted);
  font-size: var(--font-size-sm);
}

.empty-state svg {
  width: 40px;
  height: 40px;
  opacity: 0.3;
}

.task-table {
  flex: 1;
  display: flex;
  flex-direction: column;
  overflow: auto;
}

.table-header {
  display: flex;
  align-items: center;
  padding: 8px 14px;
  border-bottom: 1px solid var(--color-border);
  background: var(--color-dialog-header-bg);
  font-size: var(--font-size-xs);
  font-weight: 600;
  color: var(--color-text-secondary);
  font-family: var(--font-sans);
}

.table-row {
  display: flex;
  align-items: center;
  padding: 8px 14px;
  border-bottom: 1px solid var(--color-border);
  transition: background 0.12s;
}

.table-row:hover {
  background: var(--color-panel-hover);
}

.table-row:last-child {
  border-bottom: none;
}

.col-name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--font-size-xs);
}

.table-header .col-name,
.table-header .col-size {
  color: var(--color-text-secondary);
  font-family: var(--font-sans);
}

.table-row .col-name {
  color: var(--color-text);
}

.table-row .col-size {
  font-family: var(--font-mono);
}

.col-size {
  flex: 0 0 80px;
  text-align: right;
  font-size: var(--font-size-xs);
  color: var(--color-text-secondary);
}

.col-progress {
  flex: 0 0 160px;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 0 12px;
}

.progress-bar {
  flex: 1;
  height: 8px;
  overflow: hidden;
  border-radius: 999px;
  background: var(--color-panel-active);
}

.fill {
  display: block;
  height: 100%;
  border-radius: inherit;
  transition: width 0.3s ease;
}

.fill-active {
  background: var(--color-progress-fill);
  background-size: 200% 100%;
  animation: progressShimmer 2s ease-in-out infinite;
}

@keyframes progressShimmer {
  0% { background-position: 0% 50%; }
  50% { background-position: 100% 50%; }
  100% { background-position: 0% 50%; }
}

.fill-done {
  background: var(--color-progress-fill);
  background-size: 200% 100%;
}

.fill-failed {
  background: var(--color-status-failed);
}

.progress-text {
  flex: 0 0 36px;
  font-family: var(--font-mono);
  font-size: 11px;
  color: var(--color-text-secondary);
  text-align: right;
}

.col-status {
  flex: 0 0 90px;
  display: flex;
  align-items: center;
}

.status-badge {
  width: fit-content;
  min-height: 22px;
  display: inline-flex;
  align-items: center;
  gap: 5px;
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
  background: var(--color-text-muted);
}

.status-badge.compressing {
  color: var(--color-status-downloading);
  background: var(--color-status-downloading-bg);
}

.status-badge.compressing::before {
  background: var(--color-status-downloading);
  animation: softPulse 2s ease-in-out infinite;
}

.status-badge.completed {
  color: var(--color-status-completed);
  background: var(--color-status-completed-bg);
}

.status-badge.completed::before {
  background: var(--color-status-completed);
}

.status-badge.failed {
  color: var(--color-status-failed);
  background: var(--color-status-failed-bg);
}

.status-badge.failed::before {
  background: var(--color-status-failed);
}

@keyframes softPulse {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.35; }
}

.col-action {
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 4px;
}

.icon-btn {
  width: 28px;
  height: 28px;
  display: flex;
  align-items: center;
  justify-content: center;
  border: none;
  border-radius: 6px;
  color: var(--color-text-muted);
  background: var(--color-input-bg);
  cursor: pointer;
  transition: all 0.15s;
}

.icon-btn svg {
  width: 15px;
  height: 15px;
}

.icon-btn:hover {
  color: var(--color-text);
  background: var(--color-panel-hover);
}

.icon-btn.danger {
  color: var(--color-status-failed);
  background: var(--color-status-failed-bg);
}

.icon-btn.danger:hover {
  color: var(--color-status-failed);
  background: var(--color-status-failed-bg);
  filter: brightness(1.15);
}

.icon-btn.success {
  color: var(--color-status-completed);
  background: var(--color-status-completed-bg);
}

.icon-btn.success:hover {
  color: var(--color-status-completed);
  background: var(--color-status-completed-bg);
  filter: brightness(1.15);
}

.icon-btn.warning {
  color: var(--color-status-paused);
  background: var(--color-status-paused-bg);
}

.icon-btn.warning:hover {
  color: var(--color-status-paused);
  background: var(--color-status-paused-bg);
  filter: brightness(1.15);
}

.status-bar {
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  padding: 0 14px;
  border-radius: var(--radius-lg);
  min-height: 32px;
}

.status-text {
  color: var(--color-text-muted);
  font-size: var(--font-size-xs);
}

.probe-warning {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 6px 10px;
  margin-top: 6px;
  border-radius: 6px;
  background: rgba(234, 179, 8, 0.1);
  border: 1px solid rgba(234, 179, 8, 0.3);
  color: #eab308;
  font-size: var(--font-size-xs);
}

.probe-warning svg {
  width: 14px;
  height: 14px;
  flex-shrink: 0;
}

.probe-info {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 4px 10px;
  margin-top: 4px;
  font-size: 11px;
  color: var(--color-text-muted);
  font-family: var(--font-mono);
}
</style>

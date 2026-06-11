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

const PRESETS = {
  fast: { label: '快速压缩', encoder: 'libx264', crf: 28, preset: 'ultrafast', mode: 'compress' },
  balanced: { label: '均衡压缩', encoder: 'libx264', crf: 23, preset: 'medium', mode: 'compress' },
  quality: { label: '高质量', encoder: 'libx265', crf: 20, preset: 'slow', mode: 'compress' },
  small: { label: '最小体积', encoder: 'libx265', crf: 28, preset: 'medium', mode: 'compress' },
  convert: { label: '格式转换', encoder: null, crf: null, preset: null, mode: 'convert' },
  audio: { label: '提取音频', encoder: 'libmp3lame', crf: null, preset: null, mode: 'extract_audio' },
} as const

type PresetKey = keyof typeof PRESETS

const ENCODERS = ['libx264', 'libx265', 'libx264_nvenc', 'libx265_nvenc']
const RESOLUTIONS = ['original', '1080p', '720p', '480p']
const CRF_OPTIONS = Array.from({ length: 52 }, (_, i) => i)
const FPS_OPTIONS = [24, 25, 30, 50, 60, 120]
const AUDIO_BITRATES = ['128k', '192k', '256k', '320k']

const tasks = ref<CompressTask[]>([])
const selectedPreset = ref<PresetKey>('balanced')
const customEncoder = ref('libx264')
const customCrf = ref(23)
const customPreset = ref('medium')
const customResolution = ref('original')
const customFps = ref<number | null>(null)
const customAudioCodec = ref('aac')
const customAudioBitrate = ref('192k')
const customAudioSampleRate = ref<number | null>(null)
const showAdvanced = ref(false)
const busy = ref(false)

const currentMode = computed(() => PRESETS[selectedPreset.value].mode)
const isCompressMode = computed(() => currentMode.value === 'compress')
const isAudioMode = computed(() => currentMode.value === 'extract_audio')

const hasPendingTasks = computed(() => tasks.value.some(t => t.status === 'pending'))
const hasActiveTasks = computed(() => tasks.value.some(t => t.status === 'compressing'))
const hasDoneTasks = computed(() => tasks.value.some(t => t.status === 'completed' || t.status === 'failed'))
const pendingCount = computed(() => tasks.value.filter(t => t.status === 'pending').length)
const compressingCount = computed(() => tasks.value.filter(t => t.status === 'compressing').length)

const statusSummary = computed(() => {
  const c = compressingCount.value
  const p = pendingCount.value
  const parts: string[] = []
  if (c > 0) parts.push(`压缩中 ${c}/${tasks.value.length}`)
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
  const key = selectedPreset.value
  const p = PRESETS[key]
  if (p.mode === 'convert') {
    return {
      mode: 'convert',
      encoder: null,
      crf: null,
      preset: null,
      resolution: customResolution.value === 'original' ? null : customResolution.value,
      fps: customFps.value,
      audio_codec: null,
      audio_bitrate: null,
      audio_sample_rate: null,
    }
  }
  if (p.mode === 'extract_audio') {
    return {
      mode: 'extract_audio',
      encoder: customAudioCodec.value || 'libmp3lame',
      crf: null,
      preset: null,
      resolution: null,
      fps: null,
      audio_codec: customAudioCodec.value || 'libmp3lame',
      audio_bitrate: customAudioBitrate.value,
      audio_sample_rate: customAudioSampleRate.value,
    }
  }
  return {
    mode: 'compress',
    encoder: customEncoder.value,
    crf: customCrf.value,
    preset: customPreset.value,
    resolution: customResolution.value === 'original' ? null : customResolution.value,
    fps: customFps.value,
    audio_codec: customAudioCodec.value || 'aac',
    audio_bitrate: customAudioBitrate.value,
    audio_sample_rate: customAudioSampleRate.value,
  }
}

function applyPreset() {
  const key = selectedPreset.value
  const p = PRESETS[key]
  if (p.mode === 'compress') {
    customEncoder.value = p.encoder!
    customCrf.value = p.crf!
    customPreset.value = p.preset!
  } else if (p.mode === 'extract_audio') {
    customAudioCodec.value = 'libmp3lame'
    customAudioBitrate.value = '192k'
  }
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
    await invoke<number[]>('add_compress_tasks', {
      files,
      params: buildParams(),
    })
    await loadTasks()
  } finally {
    busy.value = false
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
  busy.value = true
  try {
    await invoke('start_compress', { taskIds: ids })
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

function statusColor(status: string) {
  if (status === 'compressing') return 'var(--color-status-downloading)'
  if (status === 'completed') return 'var(--color-status-completed)'
  if (status === 'failed') return 'var(--color-status-failed)'
  return 'var(--color-text-muted)'
}

function statusLabel(status: string) {
  if (status === 'pending') return '等待中'
  if (status === 'compressing') return '压缩中'
  if (status === 'completed') return '已完成'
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
          <span>开始全部</span>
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
      <div class="params-row">
        <label class="param-label">预设</label>
        <select v-model="selectedPreset" class="param-select" @change="applyPreset">
          <option v-for="(p, key) in PRESETS" :key="key" :value="key">{{ p.label }}</option>
        </select>

        <template v-if="currentMode === 'compress'">
          <label class="param-label">编码器</label>
          <select v-model="customEncoder" class="param-select">
            <option v-for="enc in ENCODERS" :key="enc" :value="enc">{{ enc }}</option>
          </select>
        </template>

        <template v-if="isCompressMode">
          <label class="param-label">CRF</label>
          <select v-model.number="customCrf" class="param-select param-select-sm">
            <option v-for="v in CRF_OPTIONS" :key="v" :value="v">{{ v }}</option>
          </select>

          <label class="param-label">编码速度</label>
          <select v-model="customPreset" class="param-select">
            <option value="ultrafast">ultrafast</option>
            <option value="superfast">superfast</option>
            <option value="veryfast">veryfast</option>
            <option value="faster">faster</option>
            <option value="fast">fast</option>
            <option value="medium">medium</option>
            <option value="slow">slow</option>
            <option value="slower">slower</option>
            <option value="veryslow">veryslow</option>
          </select>
        </template>

        <template v-if="isAudioMode">
          <label class="param-label">音频编码</label>
          <select v-model="customAudioCodec" class="param-select">
            <option value="libmp3lame">MP3</option>
            <option value="aac">AAC</option>
            <option value="libopus">Opus</option>
            <option value="libvorbis">Vorbis</option>
            <option value="flac">FLAC (无损)</option>
          </select>
          <label class="param-label">码率</label>
          <select v-model="customAudioBitrate" class="param-select param-select-sm">
            <option v-for="b in AUDIO_BITRATES" :key="b" :value="b">{{ b }}</option>
          </select>
        </template>

        <button class="btn-text" type="button" @click="showAdvanced = !showAdvanced">
          {{ showAdvanced ? '收起' : '展开高级选项' }}
          <svg :class="['chevron', { open: showAdvanced }]" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <polyline points="6 9 12 15 18 9"/>
          </svg>
        </button>
      </div>

      <div v-if="showAdvanced" class="params-row advanced">
        <label class="param-label">分辨率</label>
        <select v-model="customResolution" class="param-select">
          <option v-for="r in RESOLUTIONS" :key="r" :value="r">{{ r === 'original' ? '原始' : r }}</option>
        </select>

        <label class="param-label">帧率</label>
        <select v-model.number="customFps" class="param-select param-select-sm">
          <option :value="null">原始</option>
          <option v-for="f in FPS_OPTIONS" :key="f" :value="f">{{ f }}</option>
        </select>

        <template v-if="isCompressMode">
          <label class="param-label">音频编码</label>
          <select v-model="customAudioCodec" class="param-select">
            <option value="aac">AAC</option>
            <option value="libmp3lame">MP3</option>
            <option value="copy">复制</option>
          </select>
          <label class="param-label">音频码率</label>
          <select v-model="customAudioBitrate" class="param-select param-select-sm">
            <option v-for="b in AUDIO_BITRATES" :key="b" :value="b">{{ b }}</option>
          </select>
        </template>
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
        <div
          v-for="task in tasks"
          :key="task.id"
          class="table-row"
        >
          <span class="col-name" :title="task.filename">{{ task.filename }}</span>
          <span class="col-size">{{ formatSize(task.file_size) }}</span>
          <span class="col-progress">
            <div class="progress-bar">
              <span :style="{ width: `${task.progress}%`, background: statusColor(task.status) }"></span>
            </div>
            <span class="progress-text">{{ Math.round(task.progress) }}%</span>
          </span>
          <span class="col-status">
            <span class="status-dot" :style="{ background: statusColor(task.status) }"></span>
            {{ statusLabel(task.status) }}
          </span>
          <span class="col-action">
            <button
              v-if="task.status === 'pending'"
              class="icon-btn"
              type="button"
              title="开始"
              @click="invoke('start_compress', { taskIds: [task.id] }).then(loadTasks)"
            >
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                <polygon points="5 3 19 12 5 21 5 3"/>
              </svg>
            </button>
            <button
              v-if="task.status === 'compressing'"
              class="icon-btn danger"
              type="button"
              title="取消"
              @click="cancelTask(task.id)"
            >
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                <rect x="6" y="6" width="12" height="12" rx="1"/>
              </svg>
            </button>
            <button
              v-if="task.status === 'completed' || task.status === 'failed'"
              class="icon-btn"
              type="button"
              title="删除"
              @click="invoke('delete_compress_task', { taskId: task.id }).then(loadTasks)"
            >
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                <line x1="18" y1="6" x2="6" y2="18"/><line x1="6" y1="6" x2="18" y2="18"/>
              </svg>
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
  width: 14px;
  height: 14px;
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
  background: var(--color-primary);
  border-color: transparent;
  font-weight: 600;
}

.btn.primary:hover:not(:disabled) {
  background: var(--color-primary-hover);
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
  font-weight: 500;
  color: var(--color-text-muted);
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
  color: var(--color-text);
}

.col-size {
  flex: 0 0 80px;
  text-align: right;
  font-family: var(--font-mono);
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
  height: 6px;
  overflow: hidden;
  border-radius: 999px;
  background: var(--color-panel);
}

.progress-bar span {
  display: block;
  height: 100%;
  border-radius: inherit;
  transition: width 0.3s ease;
}

.progress-text {
  flex: 0 0 36px;
  font-family: var(--font-mono);
  font-size: 11px;
  color: var(--color-text-secondary);
  text-align: right;
}

.col-status {
  flex: 0 0 80px;
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: var(--font-size-xs);
  color: var(--color-text-secondary);
}

.status-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  flex-shrink: 0;
}

.col-action {
  flex: 0 0 40px;
  display: flex;
  align-items: center;
  justify-content: flex-end;
}

.icon-btn {
  width: 26px;
  height: 26px;
  display: flex;
  align-items: center;
  justify-content: center;
  border: none;
  border-radius: 6px;
  color: var(--color-text-muted);
  background: transparent;
  cursor: pointer;
  transition: all 0.15s;
}

.icon-btn svg {
  width: 14px;
  height: 14px;
}

.icon-btn:hover {
  color: var(--color-text);
  background: var(--color-panel-hover);
}

.icon-btn.danger:hover {
  color: var(--color-status-failed);
  background: var(--color-status-failed-bg);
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
</style>

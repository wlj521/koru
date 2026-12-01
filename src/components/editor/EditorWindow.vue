<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { open, save } from '@tauri-apps/plugin-dialog'
import { serveUrlFor } from '../../composables/useApiCredentials'

interface VideoInfo {
  duration: number
  width: number
  height: number
  video_codec: string
  audio_codec: string
  format_name: string
}

interface Segment {
  id: string
  start: number
  end: number
}

interface ExportProgress {
  jobId: string
  progress: number
}

interface ExportDone {
  jobId: string
  ok: boolean
  cancelled: boolean
  error: string | null
  taskId: number | null
  outputPath: string | null
}

const sourcePath = ref('')
const sourceName = ref('')
const sourceInfo = ref<VideoInfo | null>(null)
const videoUrl = ref('')
const videoRef = ref<HTMLVideoElement | null>(null)
const segments = ref<Segment[]>([])
const selectedId = ref<string | null>(null)
const currentTime = ref(0)
const duration = ref(0)
const isPlaying = ref(false)
const loading = ref(false)
const error = ref('')

const exporting = ref(false)
const exportProgress = ref(0)
const exportJobId = ref('')
const exportError = ref('')
const exportResult = ref<ExportDone | null>(null)

const trackRef = ref<HTMLElement | null>(null)
const trackWidth = ref(0)
let resizeObserver: ResizeObserver | null = null
let rafId = 0
let segmentSeq = 0
let unlisteners: UnlistenFn[] = []
const draggingPlayhead = ref(false)

const undoStack = ref<Segment[][]>([])
const redoStack = ref<Segment[][]>([])
const HISTORY_LIMIT = 50

/** 轨道左右内边距：让首尾片段和播放头不贴边被裁切。 */
const LANE_INSET = 10

const pixelsPerSecond = computed(() =>
  duration.value > 0 && trackWidth.value > LANE_INSET * 2
    ? (trackWidth.value - LANE_INSET * 2) / duration.value
    : 0,
)

function laneLeft(time: number): number {
  return LANE_INSET + time * pixelsPerSecond.value
}

const totalKept = computed(() =>
  segments.value.reduce((sum, segment) => sum + Math.max(0, segment.end - segment.start), 0),
)

const canExport = computed(() =>
  segments.value.length > 0 && totalKept.value > 0.05 && !exporting.value,
)
const canUndo = computed(() => undoStack.value.length > 0 && !exporting.value)
const canRedo = computed(() => redoStack.value.length > 0 && !exporting.value)

const PLAYHEAD_LABEL_HALF = 42
const playheadLabelLeft = computed(() => {
  const raw = laneLeft(currentTime.value)
  if (!trackWidth.value) return raw
  return Math.max(PLAYHEAD_LABEL_HALF, Math.min(trackWidth.value - PLAYHEAD_LABEL_HALF, raw))
})

const ticks = computed(() => {
  if (!duration.value || !pixelsPerSecond.value) return []
  const count = 5
  return Array.from({ length: count + 1 }, (_, index) => {
    const time = (duration.value / count) * index
    return { time, left: laneLeft(time), label: formatTime(time), edge: index === 0 ? 'start' : index === count ? 'end' : '' }
  })
})

function newId() {
  return `segment-${++segmentSeq}`
}

function formatTime(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds < 0) return '0:00'
  const total = Math.round(seconds)
  const hours = Math.floor(total / 3600)
  const minutes = Math.floor((total % 3600) / 60)
  const remaining = total % 60
  return hours > 0
    ? `${hours}:${String(minutes).padStart(2, '0')}:${String(remaining).padStart(2, '0')}`
    : `${minutes}:${String(remaining).padStart(2, '0')}`
}

function formatPrecise(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds < 0) return '0:00.00'
  const total = Math.floor(seconds)
  const hours = Math.floor(total / 3600)
  const minutes = Math.floor((total % 3600) / 60)
  const remaining = total % 60
  const centiseconds = Math.floor((seconds - total) * 100)
  const suffix = `${String(remaining).padStart(2, '0')}.${String(centiseconds).padStart(2, '0')}`
  return hours > 0 ? `${hours}:${String(minutes).padStart(2, '0')}:${suffix}` : `${minutes}:${suffix}`
}

function cloneSegments(source: Segment[]): Segment[] {
  return source.map(segment => ({ ...segment }))
}

function pushHistory() {
  undoStack.value.push(cloneSegments(segments.value))
  if (undoStack.value.length > HISTORY_LIMIT) undoStack.value.shift()
  redoStack.value = []
}

function undo() {
  const previous = undoStack.value.pop()
  if (!previous) return
  redoStack.value.push(cloneSegments(segments.value))
  segments.value = previous
  if (!segments.value.some(segment => segment.id === selectedId.value)) {
    selectedId.value = segments.value[0]?.id || null
  }
}

function redo() {
  const next = redoStack.value.pop()
  if (!next) return
  undoStack.value.push(cloneSegments(segments.value))
  segments.value = next
  if (!segments.value.some(segment => segment.id === selectedId.value)) {
    selectedId.value = segments.value[0]?.id || null
  }
}

async function loadFile(path: string) {
  if (!path) return
  loading.value = true
  error.value = ''
  exportResult.value = null
  exportError.value = ''
  try {
    const info = await invoke<VideoInfo>('probe_video_info', { filePath: path })
    if (!Number.isFinite(info.duration) || info.duration <= 0) {
      throw new Error('无法读取视频时长')
    }
    sourcePath.value = path
    sourceName.value = path.split(/[\\/]/).pop() || path
    sourceInfo.value = info
    duration.value = info.duration
    segments.value = [{ id: newId(), start: 0, end: info.duration }]
    selectedId.value = segments.value[0].id
    undoStack.value = []
    redoStack.value = []
    currentTime.value = 0
    videoUrl.value = await serveUrlFor(path)
    await nextTick()
    if (videoRef.value) videoRef.value.currentTime = 0
  } catch (loadError) {
    error.value = String(loadError)
    sourcePath.value = ''
    sourceName.value = ''
    sourceInfo.value = null
    segments.value = []
    selectedId.value = null
    duration.value = 0
    videoUrl.value = ''
  } finally {
    loading.value = false
  }
}

function onTimeUpdate() {
  const video = videoRef.value
  if (!video) return
  currentTime.value = video.currentTime
}

function tick() {
  if (!isPlaying.value) return
  const video = videoRef.value
  if (!video) return
  currentTime.value = video.currentTime
  const segment = segments.value.find(
    item => video.currentTime >= item.start && video.currentTime < item.end,
  )
  if (!segment) {
    const next = segments.value.find(item => item.start > video.currentTime)
    if (next) {
      video.currentTime = next.start
      currentTime.value = next.start
    } else {
      video.pause()
      return
    }
  } else if (video.currentTime >= segment.end - 0.04) {
    const next = segments.value.find(item => item.start > segment.start + 0.001)
    if (next) {
      video.currentTime = next.start
      currentTime.value = next.start
    } else {
      video.pause()
      return
    }
  }
  rafId = requestAnimationFrame(tick)
}

function onPlay() {
  isPlaying.value = true
  if (rafId) cancelAnimationFrame(rafId)
  rafId = requestAnimationFrame(tick)
}

function onPause() {
  isPlaying.value = false
  if (rafId) {
    cancelAnimationFrame(rafId)
    rafId = 0
  }
}

async function togglePlay() {
  const video = videoRef.value
  if (!video || !sourceInfo.value) return
  if (!video.paused) {
    video.pause()
    return
  }
  const inside = segments.value.some(
    segment => currentTime.value >= segment.start && currentTime.value < segment.end,
  )
  if (!inside) {
    const next = segments.value.find(segment => segment.end > currentTime.value) || segments.value[0]
    if (next) {
      video.currentTime = next.start
      currentTime.value = next.start
    }
  }
  try {
    await video.play()
  } catch {
  }
}

function seekTo(time: number) {
  const clamped = Math.max(0, Math.min(duration.value, time))
  currentTime.value = clamped
  if (videoRef.value) videoRef.value.currentTime = clamped
}

function timeFromClientX(clientX: number): number {
  if (!trackRef.value || !duration.value) return 0
  const rect = trackRef.value.getBoundingClientRect()
  const laneWidth = rect.width - LANE_INSET * 2
  if (laneWidth <= 0) return 0
  const offset = clientX - rect.left - LANE_INSET
  return Math.max(0, Math.min(1, offset / laneWidth)) * duration.value
}

function onTrackClick(event: MouseEvent) {
  seekTo(timeFromClientX(event.clientX))
}

function onSegmentClick(segment: Segment, event: MouseEvent) {
  selectedId.value = segment.id
  seekTo(timeFromClientX(event.clientX))
}

function startPlayheadDrag(event: PointerEvent) {
  if (!duration.value) return
  event.preventDefault()
  draggingPlayhead.value = true

  function onMove(moveEvent: PointerEvent) {
    seekTo(timeFromClientX(moveEvent.clientX))
  }

  function onUp() {
    draggingPlayhead.value = false
    window.removeEventListener('pointermove', onMove)
    window.removeEventListener('pointerup', onUp)
    window.removeEventListener('pointercancel', onUp)
  }

  seekTo(timeFromClientX(event.clientX))
  window.addEventListener('pointermove', onMove)
  window.addEventListener('pointerup', onUp)
  window.addEventListener('pointercancel', onUp)
}

function splitAtPlayhead() {
  const time = currentTime.value
  const index = segments.value.findIndex(
    segment => time > segment.start + 0.05 && time < segment.end - 0.05,
  )
  if (index < 0) return
  pushHistory()
  const segment = segments.value[index]
  const left = { ...segment, end: time }
  const right = { id: newId(), start: time, end: segment.end }
  segments.value.splice(index, 1, left, right)
  selectedId.value = right.id
}

function deleteSelected() {
  if (segments.value.length <= 1) return
  const index = segments.value.findIndex(segment => segment.id === selectedId.value)
  if (index < 0) return
  pushHistory()
  segments.value.splice(index, 1)
  const next = segments.value[Math.min(index, segments.value.length - 1)]
  selectedId.value = next?.id || null
  if (
    next
    && !segments.value.some(
      segment => currentTime.value >= segment.start && currentTime.value < segment.end,
    )
  ) {
    seekTo(next.start)
  }
}

function resetSegments() {
  if (!duration.value) return
  pushHistory()
  segments.value = [{ id: newId(), start: 0, end: duration.value }]
  selectedId.value = segments.value[0].id
  seekTo(0)
}

function seekToSegmentStart() {
  const segment = segments.value.find(item => item.id === selectedId.value)
  if (segment) seekTo(segment.start)
}

function startTrim(segment: Segment, edge: 'start' | 'end', event: PointerEvent) {
  if (!pixelsPerSecond.value) return
  selectedId.value = segment.id
  pushHistory()
  const startX = event.clientX
  const originalStart = segment.start
  const originalEnd = segment.end
  const index = segments.value.findIndex(item => item.id === segment.id)
  const previousEnd = index > 0 ? segments.value[index - 1].end : 0
  const nextStart = index < segments.value.length - 1
    ? segments.value[index + 1].start
    : duration.value
  const minDuration = 0.1

  function onMove(moveEvent: PointerEvent) {
    const delta = (moveEvent.clientX - startX) / pixelsPerSecond.value
    if (edge === 'start') {
      segment.start = Math.max(
        previousEnd,
        Math.min(originalStart + delta, segment.end - minDuration),
      )
    } else {
      segment.end = Math.min(
        nextStart,
        Math.max(segment.start + minDuration, originalEnd + delta),
      )
    }
  }

  function onUp() {
    window.removeEventListener('pointermove', onMove)
    window.removeEventListener('pointerup', onUp)
    window.removeEventListener('pointercancel', onUp)
  }

  window.addEventListener('pointermove', onMove)
  window.addEventListener('pointerup', onUp)
  window.addEventListener('pointercancel', onUp)
}

async function changeVideo() {
  try {
    const selection = await open({
      multiple: false,
      directory: false,
      filters: [
        {
          name: '视频',
          extensions: ['mp4', 'mkv', 'avi', 'mov', 'wmv', 'flv', 'webm', 'ts', 'm4v'],
        },
      ],
    })
    if (typeof selection === 'string') await loadFile(selection)
  } catch (dialogError) {
    error.value = String(dialogError)
  }
}

async function startExport() {
  if (!canExport.value) return
  exportError.value = ''
  exportResult.value = null

  const baseName = (sourceName.value.replace(/\.[^.]+$/, '') || 'koru') + ' (剪辑)'
  let outputPath: string | null = null
  try {
    outputPath = await save({
      defaultPath: baseName + '.mp4',
      filters: [{ name: '视频', extensions: ['mp4'] }],
    })
  } catch (dialogError) {
    exportError.value = String(dialogError)
    return
  }
  if (!outputPath) return

  exporting.value = true
  exportProgress.value = 0
  const jobId = `edit-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`
  exportJobId.value = jobId
  try {
    await invoke('export_edit', {
      jobId,
      outputPath,
      clips: segments.value.map(segment => ({
        source: sourcePath.value,
        start: segment.start,
        end: segment.end,
      })),
    })
  } catch (exportFailure) {
    exporting.value = false
    exportError.value = String(exportFailure)
  }
}

async function cancelExport() {
  if (!exportJobId.value) return
  try {
    await invoke('cancel_editor_export', { jobId: exportJobId.value })
  } catch {
  }
}

async function playResult() {
  if (!exportResult.value?.outputPath) return
  try {
    await invoke('open_video_player', { filePath: exportResult.value.outputPath })
  } catch (playError) {
    exportError.value = String(playError)
  }
}

async function revealResult() {
  if (!exportResult.value?.taskId) return
  try {
    await invoke('reveal_task_file', { taskId: exportResult.value.taskId })
  } catch (revealError) {
    exportError.value = String(revealError)
  }
}

function onKeydown(event: KeyboardEvent) {
  if (event.target instanceof HTMLInputElement || event.target instanceof HTMLTextAreaElement) return
  const modifier = event.ctrlKey || event.metaKey
  if (modifier && event.code === 'KeyZ') {
    event.preventDefault()
    if (event.shiftKey) redo()
    else undo()
    return
  }
  if (modifier && event.code === 'KeyY') {
    event.preventDefault()
    redo()
    return
  }
  if (event.code === 'Space') {
    event.preventDefault()
    void togglePlay()
  } else if (event.code === 'KeyS') {
    event.preventDefault()
    splitAtPlayhead()
  } else if (event.code === 'ArrowLeft') {
    event.preventDefault()
    seekTo(currentTime.value - (event.shiftKey ? 1 : 1 / 30))
  } else if (event.code === 'ArrowRight') {
    event.preventDefault()
    seekTo(currentTime.value + (event.shiftKey ? 1 : 1 / 30))
  } else if (event.key === 'Delete' || event.key === 'Backspace') {
    event.preventDefault()
    deleteSelected()
  }
}

async function setupListeners() {
  try {
    unlisteners.push(await listen<ExportProgress>('editor-export-progress', event => {
      if (event.payload.jobId !== exportJobId.value) return
      exportProgress.value = event.payload.progress
    }))
  } catch (listenError) {
    console.warn('[editor] progress listener failed', listenError)
  }
  try {
    unlisteners.push(await listen<ExportDone>('editor-export-done', event => {
      if (event.payload.jobId !== exportJobId.value) return
      exporting.value = false
      if (event.payload.ok) {
        exportProgress.value = 100
        exportResult.value = event.payload
      } else if (event.payload.cancelled) {
        exportProgress.value = 0
      } else {
        exportError.value = event.payload.error || '导出失败'
      }
    }))
  } catch (listenError) {
    console.warn('[editor] done listener failed', listenError)
  }
  try {
    unlisteners.push(await listen<string>('editor-load-file', event => {
      void loadFile(event.payload)
    }))
  } catch (listenError) {
    console.warn('[editor] load listener failed', listenError)
  }
}

onMounted(async () => {
  await setupListeners()
  window.addEventListener('keydown', onKeydown)
  if (trackRef.value) {
    trackWidth.value = trackRef.value.clientWidth
    resizeObserver = new ResizeObserver(() => {
      if (trackRef.value) trackWidth.value = trackRef.value.clientWidth
    })
    resizeObserver.observe(trackRef.value)
  }
  const file = new URLSearchParams(window.location.search).get('file')
  if (file) await loadFile(file)
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeydown)
  for (const unlisten of unlisteners) unlisten()
  unlisteners = []
  if (rafId) cancelAnimationFrame(rafId)
  resizeObserver?.disconnect()
  resizeObserver = null
})
</script>

<template>
  <main class="editor-shell">
    <header class="topbar">
      <div class="brand">
        <span class="brand-dot"></span>
        <span>Koru 剪辑</span>
      </div>
      <div class="file-name" :title="sourcePath">{{ sourceName || '未选择视频' }}</div>
      <div class="top-actions">
        <button class="ghost" type="button" :disabled="exporting" @click="changeVideo">更换视频</button>
        <button class="primary" type="button" :disabled="!canExport" @click="startExport">
          {{ exporting ? `导出中 ${Math.round(exportProgress)}%` : '导出' }}
        </button>
        <button v-if="exporting" class="ghost danger" type="button" @click="cancelExport">取消</button>
      </div>
    </header>

    <section class="workspace">
      <aside class="media-panel">
        <h2>素材</h2>
        <div v-if="sourceInfo" class="media-card">
          <div class="media-icon">▶</div>
          <div class="media-copy">
            <strong :title="sourceName">{{ sourceName }}</strong>
            <span>{{ formatTime(duration) }} · {{ sourceInfo.width }}×{{ sourceInfo.height }}</span>
          </div>
        </div>
        <div v-else class="media-empty">还没有视频</div>
        <p class="tips">
          空格播放/暂停，S 在播放头处分割，Delete 删除选中片段。拖动片段两端调整入出点。
        </p>
      </aside>

      <section class="preview-panel">
        <div class="preview-stage" @click="togglePlay">
          <video
            v-if="videoUrl"
            ref="videoRef"
            :src="videoUrl"
            preload="metadata"
            @timeupdate="onTimeUpdate"
            @play="onPlay"
            @pause="onPause"
          ></video>
          <div v-else class="preview-empty">
            <span v-if="loading">正在读取视频…</span>
            <span v-else-if="error" class="error-text">{{ error }}</span>
            <span v-else>选择一个视频开始剪辑</span>
          </div>
        </div>
        <div class="preview-bar">
          <button class="ghost" type="button" :disabled="!sourceInfo" @click.stop="togglePlay">
            {{ isPlaying ? '暂停' : '播放' }}
          </button>
          <span class="time">{{ formatPrecise(currentTime) }} / {{ formatTime(duration) }}</span>
          <span class="kept">保留 {{ formatTime(totalKept) }}</span>
        </div>
      </section>
    </section>

    <section class="timeline-panel" :class="{ disabled: exporting }">
      <div class="timeline-toolbar">
        <button class="icon-btn" type="button" :disabled="!canUndo" title="撤销 (Ctrl+Z)" aria-label="撤销" @click="undo">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <path d="M3 7v6h6"/><path d="M21 17a9 9 0 0 0-9-9 9 9 0 0 0-6 2.3L3 13"/>
          </svg>
        </button>
        <button class="icon-btn" type="button" :disabled="!canRedo" title="重做 (Ctrl+Shift+Z)" aria-label="重做" @click="redo">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <path d="M21 7v6h-6"/><path d="M3 17a9 9 0 0 1 9-9 9 9 0 0 1 6 2.3L21 13"/>
          </svg>
        </button>
        <span class="toolbar-divider"></span>
        <button class="icon-btn" type="button" :disabled="!sourceInfo || exporting" title="在播放头处分割 (S)" aria-label="分割" @click="splitAtPlayhead">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <circle cx="6" cy="6" r="3"/><circle cx="6" cy="18" r="3"/>
            <line x1="20" y1="4" x2="8.12" y2="15.88"/><line x1="14.47" y1="14.48" x2="20" y2="20"/>
            <line x1="8.12" y1="8.12" x2="12" y2="12"/>
          </svg>
        </button>
        <button
          class="icon-btn danger"
          type="button"
          :disabled="!selectedId || segments.length <= 1 || exporting"
          title="删除选中片段 (Delete)"
          aria-label="删除选中片段"
          @click="deleteSelected"
        >
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <path d="M3 6h18"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/>
            <path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>
          </svg>
        </button>
        <button class="icon-btn" type="button" :disabled="!sourceInfo || exporting" title="重置全部片段" aria-label="重置" @click="resetSegments">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <polyline points="1 4 1 10 7 10"/><path d="M3.51 15a9 9 0 1 0 2.13-9.36L1 10"/>
          </svg>
        </button>
        <span class="toolbar-divider"></span>
        <button class="icon-btn" type="button" :disabled="!selectedId || exporting" title="跳到选中片段起点" aria-label="跳到片段起点" @click="seekToSegmentStart">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <polygon points="19 20 9 12 19 4 19 20"/><line x1="5" y1="19" x2="5" y2="5"/>
          </svg>
        </button>
        <span class="segment-count">{{ segments.length }} 个片段</span>
        <span v-if="exporting" class="export-status">正在导出 {{ Math.round(exportProgress) }}%</span>
      </div>
      <div ref="trackRef" class="timeline-track" @click="onTrackClick">
        <div class="timeline-header">
          <span class="ruler-time" :style="{ left: playheadLabelLeft + 'px' }">{{ formatPrecise(currentTime) }}</span>
          <div class="timeline-ruler">
            <span
              v-for="tick in ticks"
              :key="tick.time"
              class="tick"
              :class="tick.edge"
              :style="{ left: tick.left + 'px' }"
            >{{ tick.label }}</span>
          </div>
        </div>
        <div class="timeline-lane">
          <div
            v-for="segment in segments"
            :key="segment.id"
            class="segment"
            :class="{ selected: segment.id === selectedId }"
            :style="{ left: laneLeft(segment.start) + 'px', width: Math.max(4, (segment.end - segment.start) * pixelsPerSecond) + 'px' }"
            @pointerdown.stop="selectedId = segment.id"
            @click.stop="onSegmentClick(segment, $event)"
          >
            <span class="trim-handle start" @pointerdown.stop="startTrim(segment, 'start', $event)" @click.stop></span>
            <span class="segment-label">{{ formatTime(segment.end - segment.start) }}</span>
            <span class="trim-handle end" @pointerdown.stop="startTrim(segment, 'end', $event)" @click.stop></span>
          </div>
          <div
            class="playhead"
            :class="{ dragging: draggingPlayhead }"
            :style="{ left: laneLeft(currentTime) + 'px' }"
            @pointerdown.stop="startPlayheadDrag($event)"
          >
          </div>
        </div>
      </div>
      <div v-if="exportError" class="export-message error-text">{{ exportError }}</div>
      <div v-if="exportResult" class="export-message">
        <span class="ok-text">导出完成：{{ exportResult.outputPath }}</span>
        <button class="ghost" type="button" @click="playResult">播放结果</button>
        <button class="ghost" type="button" @click="revealResult">打开位置</button>
      </div>
    </section>
  </main>
</template>

<style scoped>
.editor-shell {
  height: 100vh;
  display: grid;
  grid-template-rows: 52px minmax(0, 1fr) 236px;
  background: #0f1216;
  color: #e6e9ee;
  font-family: var(--font-sans, system-ui, sans-serif);
  user-select: none;
}

.topbar {
  display: flex;
  align-items: center;
  gap: 16px;
  padding: 0 16px;
  border-bottom: 1px solid #242a31;
  background: #15191e;
}

.brand {
  display: flex;
  align-items: center;
  gap: 8px;
  color: #f5f7fa;
  font-size: 13px;
  font-weight: 600;
  white-space: nowrap;
}

.brand-dot {
  width: 9px;
  height: 9px;
  border-radius: 50%;
  background: #01c2c3;
  box-shadow: 0 0 12px rgba(1, 194, 195, 0.7);
}

.file-name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  color: #8e98a6;
  font-size: 12px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.top-actions {
  display: flex;
  gap: 8px;
}

.ghost,
.primary {
  height: 32px;
  padding: 0 12px;
  border: 1px solid #2b323a;
  border-radius: 8px;
  color: #c7ced8;
  background: #1a1f25;
  cursor: pointer;
  font-size: 12px;
}

.ghost:hover:not(:disabled) {
  border-color: #3b444f;
  color: #ffffff;
}

.ghost:disabled,
.primary:disabled {
  opacity: 0.4;
  cursor: not-allowed;
}

.primary {
  border-color: #01c2c3;
  background: #01c2c3;
  color: #052326;
  font-weight: 600;
}

.primary:hover:not(:disabled) {
  background: #03d7d8;
}

.ghost.danger {
  border-color: #4a2a2a;
  color: #ff8f8f;
}

.workspace {
  min-height: 0;
  display: grid;
  grid-template-columns: 220px minmax(0, 1fr);
  gap: 10px;
  padding: 10px;
}

.media-panel {
  min-height: 0;
  overflow: auto;
  padding: 12px;
  border: 1px solid #242a31;
  border-radius: 10px;
  background: #15191e;
}

.media-panel h2 {
  margin: 0 0 10px;
  color: #7f8a98;
  font-size: 11px;
  letter-spacing: 0.08em;
  text-transform: uppercase;
}

.media-card {
  display: flex;
  gap: 10px;
  padding: 10px;
  border: 1px solid #2a3139;
  border-radius: 8px;
  background: #1a1f25;
}

.media-icon {
  width: 40px;
  height: 40px;
  display: grid;
  place-items: center;
  flex-shrink: 0;
  border-radius: 8px;
  background: rgba(1, 194, 195, 0.12);
  color: #01c2c3;
}

.media-copy {
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.media-copy strong {
  overflow: hidden;
  color: #e6e9ee;
  font-size: 12px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.media-copy span {
  color: #7f8a98;
  font-size: 11px;
}

.media-empty {
  padding: 14px;
  border: 1px dashed #2a3139;
  border-radius: 8px;
  color: #7f8a98;
  font-size: 12px;
  text-align: center;
}

.tips {
  margin: 14px 0 0;
  color: #68727f;
  font-size: 11px;
  line-height: 1.6;
}

.preview-panel {
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.preview-stage {
  flex: 1;
  min-height: 0;
  display: grid;
  place-items: center;
  overflow: hidden;
  border: 1px solid #242a31;
  border-radius: 10px;
  background: #07090b;
  cursor: pointer;
}

.preview-stage video {
  width: 100%;
  height: 100%;
  background: #000000;
  object-fit: contain;
}

.preview-empty {
  color: #68727f;
  font-size: 13px;
}

.preview-bar {
  display: flex;
  align-items: center;
  gap: 12px;
  color: #8e98a6;
  font-size: 12px;
}

.time {
  color: #c7ced8;
  font-family: var(--font-mono, monospace);
}

.kept {
  margin-left: auto;
  color: #01c2c3;
}

.timeline-panel {
  min-height: 0;
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 10px 14px 14px;
  border-top: 1px solid #242a31;
  background: #12161a;
}

.timeline-toolbar {
  display: flex;
  align-items: center;
  gap: 4px;
}

.toolbar-divider {
  width: 1px;
  height: 18px;
  margin: 0 6px;
  background: #2b323a;
}

.icon-btn {
  width: 30px;
  height: 30px;
  display: grid;
  place-items: center;
  border: 1px solid transparent;
  border-radius: 6px;
  color: #c7ced8;
  background: transparent;
  cursor: pointer;
  transition: all 0.12s ease;
}

.icon-btn svg {
  width: 16px;
  height: 16px;
}

.icon-btn:hover:not(:disabled) {
  border-color: #2b323a;
  color: #ffffff;
  background: #1a1f25;
}

.icon-btn:disabled {
  opacity: 0.32;
  cursor: not-allowed;
}

.icon-btn.danger:hover:not(:disabled) {
  border-color: #4a2a2a;
  color: #ff8f8f;
  background: rgba(255, 143, 143, 0.08);
}

.segment-count {
  margin-left: 8px;
  color: #7f8a98;
  font-size: 12px;
}

.export-status {
  margin-left: auto;
  color: #01c2c3;
  font-size: 12px;
}

.timeline-track {
  position: relative;
  flex: 1;
  min-height: 120px;
  overflow: hidden;
  border: 1px solid #242a31;
  border-radius: 8px;
  background: #0b0e11;
}

.timeline-header {
  position: absolute;
  inset: 0 0 auto;
  height: 44px;
}

.timeline-ruler {
  position: absolute;
  left: 0;
  right: 0;
  bottom: 0;
  height: 22px;
  border-top: 1px solid #1d232a;
  border-bottom: 1px solid #1d232a;
  background: #0e1216;
}

.tick {
  position: absolute;
  top: 5px;
  transform: translateX(-50%);
  color: #5f6a77;
  font-family: var(--font-mono, monospace);
  font-size: 10px;
  white-space: nowrap;
}

.tick.start {
  transform: none;
}

.tick.end {
  transform: translateX(-100%);
}

.ruler-time {
  position: absolute;
  top: 0;
  transform: translateX(-50%);
  height: 18px;
  padding: 0 8px;
  border-radius: 5px;
  background: #ffb020;
  color: #1a1206;
  font-family: var(--font-mono, monospace);
  font-size: 11px;
  font-weight: 700;
  line-height: 18px;
  white-space: nowrap;
  pointer-events: none;
}

.ruler-time::after {
  content: '';
  position: absolute;
  left: 50%;
  bottom: -4px;
  width: 0;
  height: 0;
  transform: translateX(-50%);
  border-left: 4px solid transparent;
  border-right: 4px solid transparent;
  border-top: 4px solid #ffb020;
}

.timeline-lane {
  position: absolute;
  left: 0;
  right: 0;
  top: 44px;
  bottom: 12px;
  background: repeating-linear-gradient(
    90deg,
    #0b0e11 0,
    #0b0e11 79px,
    #151a1f 79px,
    #151a1f 80px
  );
}

.segment {
  position: absolute;
  top: 0;
  bottom: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  overflow: hidden;
  border: 1px solid #2f7a7b;
  border-radius: 6px;
  background: linear-gradient(180deg, rgba(1, 194, 195, 0.16), rgba(1, 194, 195, 0.06));
  color: #8fd3d4;
  cursor: pointer;
  font-family: var(--font-mono, monospace);
  font-size: 11px;
  opacity: 0.45;
  filter: saturate(0.6);
  transition: opacity 0.12s ease, box-shadow 0.12s ease, border-color 0.12s ease;
}

.segment.selected {
  border-color: #ffffff;
  border-width: 2px;
  background: linear-gradient(180deg, rgba(1, 194, 195, 0.6), rgba(1, 194, 195, 0.3));
  color: #ffffff;
  opacity: 1;
  filter: none;
  z-index: 2;
  box-shadow: 0 0 0 2px rgba(126, 247, 248, 0.75), 0 0 24px rgba(1, 194, 195, 0.4);
}

.segment-label {
  pointer-events: none;
  white-space: nowrap;
}

.trim-handle {
  position: absolute;
  top: 0;
  bottom: 0;
  width: 10px;
  background: rgba(1, 194, 195, 0.35);
  cursor: ew-resize;
  transition: background 0.12s ease;
}

.segment.selected .trim-handle {
  background: rgba(126, 247, 248, 0.85);
}

.trim-handle:hover {
  background: #7ef7f8;
}

.trim-handle.start {
  left: 0;
  border-radius: 6px 0 0 6px;
}

.trim-handle.end {
  right: 0;
  border-radius: 0 6px 6px 0;
}

.playhead {
  position: absolute;
  top: -22px;
  bottom: -6px;
  width: 2px;
  margin-left: -1px;
  background: #ffb020;
  box-shadow: 0 0 8px rgba(255, 176, 32, 0.8);
  cursor: ew-resize;
  z-index: 5;
}

.playhead::before {
  content: '';
  position: absolute;
  top: 0;
  bottom: 0;
  left: -7px;
  right: -7px;
}

.playhead.dragging {
  background: #ffcf6b;
  box-shadow: 0 0 12px rgba(255, 176, 32, 0.95);
}

.timeline-panel.disabled .timeline-track {
  pointer-events: none;
  opacity: 0.6;
}

.export-message {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
  color: #c7ced8;
  font-size: 12px;
}

.export-message .ok-text {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.error-text {
  color: #ff8f8f;
}

@media (max-width: 1000px) {
  .workspace {
    grid-template-columns: 180px minmax(0, 1fr);
  }
}
</style>

<script setup lang="ts">
import { ref, onMounted, onBeforeUnmount, watch } from 'vue'
import { listen } from '@tauri-apps/api/event'

const videoRef = ref<HTMLVideoElement>()
const isPlaying = ref(false)
const currentTime = ref(0)
const duration = ref(0)
const volume = ref(0.75)
const playbackRate = ref(1)
const isMuted = ref(false)
const isFullscreen = ref(false)
const showControls = ref(true)
const isSeeking = ref(false)
let hideTimer = 0

const API_BASE = 'http://127.0.0.1:17320'

function getFilePathFromUrl(): string {
  return new URLSearchParams(window.location.search).get('file') || ''
}

function serveUrl(filePath: string): string {
  return API_BASE + '/serve?path=' + encodeURIComponent(filePath)
}

function formatTime(seconds: number): string {
  if (!isFinite(seconds) || seconds < 0) return '0:00'
  const h = Math.floor(seconds / 3600)
  const m = Math.floor((seconds % 3600) / 60)
  const s = Math.floor(seconds % 60)
  if (h > 0) return `${h}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`
  return `${m}:${String(s).padStart(2, '0')}`
}

function onTimeUpdate() {
  if (videoRef.value && !isSeeking.value) {
    currentTime.value = videoRef.value.currentTime
  }
}

function onLoadedMetadata() {
  if (videoRef.value) duration.value = videoRef.value.duration
}

function onPlay() { isPlaying.value = true }
function onPause() { isPlaying.value = false }

function onEnded() {
  isPlaying.value = false
}

function togglePlay() {
  if (!videoRef.value) return
  if (isPlaying.value) videoRef.value.pause()
  else videoRef.value.play()
}

function seek(time: number) {
  if (videoRef.value) videoRef.value.currentTime = time
  currentTime.value = time
}

function onProgressClick(e: MouseEvent) {
  const bar = e.currentTarget as HTMLElement
  if (!bar || !duration.value) return
  const rect = bar.getBoundingClientRect()
  const ratio = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width))
  seek(ratio * duration.value)
}

function onProgressMouseDown(e: MouseEvent) {
  isSeeking.value = true
  const bar = e.currentTarget as HTMLElement
  if (!bar || !duration.value) return
  const rect = bar.getBoundingClientRect()

  function onMove(ev: MouseEvent) {
    const ratio = Math.max(0, Math.min(1, (ev.clientX - rect.left) / rect.width))
    seek(ratio * duration.value)
  }
  function onUp() {
    isSeeking.value = false
    document.removeEventListener('mousemove', onMove)
    document.removeEventListener('mouseup', onUp)
  }
  document.addEventListener('mousemove', onMove)
  document.addEventListener('mouseup', onUp)
}

function setVolume(v: number) {
  volume.value = Math.max(0, Math.min(1, v))
  if (videoRef.value) videoRef.value.volume = volume.value
}

function onVolumeInput(e: Event) {
  const val = parseFloat((e.target as HTMLInputElement).value)
  setVolume(val)
}

function setPlaybackRate(rate: number) {
  playbackRate.value = rate
  if (videoRef.value) videoRef.value.playbackRate = rate
}

function toggleMute() {
  if (!videoRef.value) return
  isMuted.value = !isMuted.value
  videoRef.value.muted = isMuted.value
}

function onMouseMove() {
  showControls.value = true
  resetHideTimer()
}

function onMouseLeave() {
  if (isPlaying.value) {
    hideTimer = window.setTimeout(() => { showControls.value = false }, 1000)
  }
}

function resetHideTimer() {
  clearTimeout(hideTimer)
  if (isPlaying.value) {
    hideTimer = window.setTimeout(() => { showControls.value = false }, 3000)
  }
}

function onKeyDown(e: KeyboardEvent) {
  if (e.target instanceof HTMLInputElement) return
  switch (e.code) {
    case 'Space': e.preventDefault(); togglePlay(); break
    case 'ArrowLeft': e.preventDefault(); seek(Math.max(0, currentTime.value - 5)); break
    case 'ArrowRight': e.preventDefault(); seek(Math.min(duration.value, currentTime.value + 5)); break
    case 'ArrowUp': e.preventDefault(); setVolume(volume.value + 0.05); break
    case 'ArrowDown': e.preventDefault(); setVolume(volume.value - 0.05); break
    case 'KeyM': toggleMute(); break
    case 'KeyF': toggleFullscreen(); break
    case 'KeyC': takeScreenshot(); break
    case 'Escape':
      if (isFullscreen.value) toggleFullscreen()
      break
  }
}

async function toggleFullscreen() {
  const { getCurrentWindow } = await import('@tauri-apps/api/window')
  const appWindow = getCurrentWindow()
  isFullscreen.value = !isFullscreen.value
  await appWindow.setFullscreen(isFullscreen.value)
}

async function takeScreenshot() {
  if (!videoRef.value) return
  const canvas = document.createElement('canvas')
  canvas.width = videoRef.value.videoWidth
  canvas.height = videoRef.value.videoHeight
  const ctx = canvas.getContext('2d')
  if (!ctx) return
  ctx.drawImage(videoRef.value, 0, 0)
  canvas.toBlob(async (blob) => {
    if (!blob) return
    const arrayBuffer = await blob.arrayBuffer()
    const uint8Array = new Uint8Array(arrayBuffer)
    const { save } = await import('@tauri-apps/plugin-dialog')
    const filePath = await save({
      defaultPath: `screenshot-${Date.now()}.png`,
      filters: [{ name: 'PNG', extensions: ['png'] }],
    })
    if (filePath) {
      const { writeFile } = await import('@tauri-apps/plugin-fs')
      await writeFile(filePath, uint8Array)
    }
  }, 'image/png')
}

function loadFile(filePath: string) {
  if (!videoRef.value || !filePath) return
  videoRef.value.src = serveUrl(filePath)
  videoRef.value.load()
  videoRef.value.play().catch(() => {})
  document.title = filePath.split(/[\\/]/).pop() || 'Koru 视频播放器'
}

watch(() => videoRef.value?.paused, (paused) => {
  isPlaying.value = !paused
})

onMounted(() => {
  const fp = getFilePathFromUrl()
  if (fp) loadFile(fp)
  window.addEventListener('keydown', onKeyDown)
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeyDown)
  clearTimeout(hideTimer)
})

// Listen for hot-swap events when window is reused
listen<string>('video-player-load-file', (event) => {
  loadFile(event.payload)
})
</script>

<template>
  <div
    class="video-player"
    @mousemove="onMouseMove"
    @mouseleave="onMouseLeave"
    @dblclick="toggleFullscreen"
  >
    <video
      ref="videoRef"
      class="video-element"
      preload="metadata"
      @timeupdate="onTimeUpdate"
      @loadedmetadata="onLoadedMetadata"
      @play="onPlay"
      @pause="onPause"
      @ended="onEnded"
    />

    <!-- Inline controls bar -->
    <div
      class="controls-bar"
      :class="{ visible: showControls }"
      @mousemove.stop
      @click.stop
    >
      <!-- Progress bar -->
      <div
        class="progress-bar"
        @click="onProgressClick"
        @mousedown="onProgressMouseDown"
      >
        <div class="progress-track">
          <div
            class="progress-filled"
            :style="{ width: duration ? (currentTime / duration * 100) + '%' : '0%' }"
          />
        </div>
      </div>

      <!-- Control buttons row -->
      <div class="controls-row">
        <div class="controls-left">
          <!-- Play / Pause -->
          <button class="ctrl-btn" :title="isPlaying ? '暂停 (Space)' : '播放 (Space)'" @click="togglePlay">
            <svg v-if="!isPlaying" width="18" height="18" viewBox="0 0 24 24" fill="currentColor">
              <path d="M8 5v14l11-7z"/>
            </svg>
            <svg v-else width="18" height="18" viewBox="0 0 24 24" fill="currentColor">
              <path d="M6 4h4v16H6zM14 4h4v16h-4z"/>
            </svg>
          </button>

          <!-- Time display -->
          <span class="time-display">
            {{ formatTime(currentTime) }} / {{ formatTime(duration) }}
          </span>
        </div>

        <div class="controls-right">
          <!-- Volume -->
          <button class="ctrl-btn" :title="isMuted ? '取消静音 (M)' : '静音 (M)'" @click="toggleMute">
            <svg v-if="isMuted || volume === 0" width="18" height="18" viewBox="0 0 24 24" fill="currentColor">
              <path d="M16.5 12c0-1.77-1.02-3.29-2.5-4.03v2.21l2.45 2.45c.03-.2.05-.41.05-.63zm2.5 0c0 .94-.2 1.82-.54 2.64l1.51 1.51C20.63 14.91 21 13.5 21 12c0-4.28-2.99-7.86-7-8.77v2.06c2.89.86 5 3.54 5 6.71zM4.27 3L3 4.27 7.73 9H3v6h4l5 5v-6.73l4.25 4.25c-.67.52-1.42.93-2.25 1.18v2.06c1.38-.31 2.63-.95 3.69-1.81L19.73 21 21 19.73l-9-9L4.27 3zM12 4L9.91 6.09 12 8.18V4z"/>
            </svg>
            <svg v-else-if="volume < 0.5" width="18" height="18" viewBox="0 0 24 24" fill="currentColor">
              <path d="M18.5 12c0-1.77-1.02-3.29-2.5-4.03v8.05c1.48-.73 2.5-2.25 2.5-4.02zM5 9v6h4l5 5V4L9 9H5z"/>
            </svg>
            <svg v-else width="18" height="18" viewBox="0 0 24 24" fill="currentColor">
              <path d="M3 9v6h4l5 5V4L7 9H3zm13.5 3c0-1.77-1.02-3.29-2.5-4.03v8.05c1.48-.73 2.5-2.25 2.5-4.02zM14 3.23v2.06c2.89.86 5 3.54 5 6.71s-2.11 5.85-5 6.71v2.06c4.01-.91 7-4.49 7-8.77s-2.99-7.86-7-8.77z"/>
            </svg>
          </button>
          <input
            class="volume-slider"
            type="range"
            min="0"
            max="1"
            step="0.01"
            :value="volume"
            @input="onVolumeInput"
            title="音量"
          />

          <!-- Screenshot -->
          <button class="ctrl-btn" title="截图 (C)" @click="takeScreenshot">
            <svg width="18" height="18" viewBox="0 0 24 24" fill="currentColor">
              <path d="M21 19V5c0-1.1-.9-2-2-2H5c-1.1 0-2 .9-2 2v14c0 1.1.9 2 2 2h14c1.1 0 2-.9 2-2zM8.5 13.5l2.5 3.01L14.5 12l4.5 6H5l3.5-4.5z"/>
            </svg>
          </button>

          <!-- Fullscreen -->
          <button class="ctrl-btn" title="全屏 (F)" @click="toggleFullscreen">
            <svg v-if="!isFullscreen" width="18" height="18" viewBox="0 0 24 24" fill="currentColor">
              <path d="M7 14H5v5h5v-2H7v-3zm-2-4h2V7h3V5H5v5zm12 7h-3v2h5v-5h-2v3zM14 5v2h3v3h2V5h-5z"/>
            </svg>
            <svg v-else width="18" height="18" viewBox="0 0 24 24" fill="currentColor">
              <path d="M5 16h3v3h2v-5H5v2zm3-8H5v2h5V5H8v3zm6 11h2v-3h3v-2h-5v5zm2-11V5h-2v5h5V8h-3z"/>
            </svg>
          </button>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.video-player {
  width: 100vw;
  height: 100vh;
  background: #000;
  position: relative;
  overflow: hidden;
  cursor: default;
}

.video-player:hover {
  cursor: default;
}

.video-element {
  width: 100%;
  height: 100%;
  object-fit: contain;
  display: block;
}

/* ── Controls overlay ── */
.controls-bar {
  position: absolute;
  bottom: 0;
  left: 0;
  right: 0;
  background: linear-gradient(transparent, rgba(0, 0, 0, 0.85));
  padding: 24px 12px 8px;
  opacity: 0;
  transition: opacity 0.3s ease;
  pointer-events: none;
}

.controls-bar.visible {
  opacity: 1;
  pointer-events: auto;
}

/* ── Progress bar ── */
.progress-bar {
  width: 100%;
  height: 16px;
  display: flex;
  align-items: center;
  cursor: pointer;
  padding: 6px 0;
}

.progress-track {
  width: 100%;
  height: 4px;
  background: rgba(255, 255, 255, 0.25);
  border-radius: 2px;
  overflow: hidden;
  position: relative;
  transition: height 0.15s ease;
}

.progress-bar:hover .progress-track {
  height: 6px;
}

.progress-filled {
  height: 100%;
  background: #60a5fa;
  border-radius: 2px;
  transition: none;
}

/* ── Controls row ── */
.controls-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 2px 0 4px;
}

.controls-left,
.controls-right {
  display: flex;
  align-items: center;
  gap: 6px;
}

/* ── Buttons ── */
.ctrl-btn {
  width: 32px;
  height: 32px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  background: none;
  border: none;
  color: #e0e0e0;
  cursor: pointer;
  border-radius: 4px;
  transition: background 0.15s ease, color 0.15s ease;
  flex-shrink: 0;
}

.ctrl-btn:hover {
  background: rgba(255, 255, 255, 0.12);
  color: #fff;
}

/* ── Time display ── */
.time-display {
  font-size: 12px;
  color: #ccc;
  font-variant-numeric: tabular-nums;
  user-select: none;
  white-space: nowrap;
}

/* ── Volume slider ── */
.volume-slider {
  width: 72px;
  height: 4px;
  -webkit-appearance: none;
  appearance: none;
  background: rgba(255, 255, 255, 0.25);
  border-radius: 2px;
  outline: none;
  cursor: pointer;
}

.volume-slider::-webkit-slider-thumb {
  -webkit-appearance: none;
  appearance: none;
  width: 12px;
  height: 12px;
  border-radius: 50%;
  background: #60a5fa;
  cursor: pointer;
}

.volume-slider::-moz-range-thumb {
  width: 12px;
  height: 12px;
  border-radius: 50%;
  background: #60a5fa;
  border: none;
  cursor: pointer;
}
</style>

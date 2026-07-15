<script setup lang="ts">
import { ref, onMounted, onBeforeUnmount, watch } from 'vue'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import VideoControls from './VideoControls.vue'
import SubtitleTrack from './SubtitleTrack.vue'

const videoRef = ref<HTMLVideoElement>()
const isPlaying = ref(false)
const currentTime = ref(0)
const duration = ref(0)
const volume = ref(0.75)
const playbackRate = ref(1)
const isMuted = ref(false)
const isFullscreen = ref(false)
const isPiP = ref(false)
const showControls = ref(true)
const isSeeking = ref(false)
const subtitles = ref<{ lang: string; url: string }[]>([])
const activeSubtitle = ref<string | null>(null)
const showSubtitleMenu = ref(false)
const showShortcuts = ref(true)
const errorMsg = ref('')
let hideTimer = 0
let unlistenFileLoad: UnlistenFn | null = null

const API_BASE = 'http://127.0.0.1:17320'

function getFilePathFromUrl(): string {
  return new URLSearchParams(window.location.search).get('file') || ''
}

function serveUrl(filePath: string): string {
  return API_BASE + '/serve?path=' + encodeURIComponent(filePath)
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

function onVideoError() {
  if (!videoRef.value) return
  const error = videoRef.value.error
  if (error) {
    errorMsg.value = `播放失败 (${error.code}): ${
      error.code === 1 ? '加载被中断' :
      error.code === 2 ? '网络错误' :
      error.code === 3 ? '解码失败' :
      error.code === 4 ? '格式不支持' : '未知错误'
    }`
  }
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

function setVolume(v: number) {
  volume.value = Math.max(0, Math.min(1, v))
  if (videoRef.value) videoRef.value.volume = volume.value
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
    case 'KeyS': toggleSubtitleMenu(); break
    case 'Escape':
      if (isFullscreen.value) toggleFullscreen()
      break
  }
}

async function toggleFullscreen() {
  try {
    const { getCurrentWindow } = await import('@tauri-apps/api/window')
    const appWindow = getCurrentWindow()
    const nextFullscreen = !(await appWindow.isFullscreen())
    await appWindow.setFullscreen(nextFullscreen)
    isFullscreen.value = await appWindow.isFullscreen()
  } catch (err) {
    console.error('Fullscreen failed:', err)
    errorMsg.value = '切换全屏失败，请重试'
  }
}

async function togglePiP() {
  if (!videoRef.value) return
  try {
    if (isPiP.value) {
      await document.exitPictureInPicture()
    } else {
      await videoRef.value.requestPictureInPicture()
    }
  } catch (err) {
    console.error('PiP failed:', err)
  }
}

async function takeScreenshot() {
  const video = videoRef.value
  if (!video) return
  if (video.readyState < HTMLMediaElement.HAVE_CURRENT_DATA || !video.videoWidth || !video.videoHeight) {
    errorMsg.value = '视频画面尚未准备好，无法截图'
    return
  }

  try {
    const canvas = document.createElement('canvas')
    canvas.width = video.videoWidth
    canvas.height = video.videoHeight
    const ctx = canvas.getContext('2d')
    if (!ctx) throw new Error('无法创建截图画布')
    ctx.drawImage(video, 0, 0, canvas.width, canvas.height)

    const blob = await new Promise<Blob>((resolve, reject) => {
      canvas.toBlob(
        value => value ? resolve(value) : reject(new Error('无法生成截图文件')),
        'image/png',
      )
    })
    const { save } = await import('@tauri-apps/plugin-dialog')
    const filePath = await save({
      defaultPath: `screenshot-${Date.now()}.png`,
      filters: [{ name: 'PNG', extensions: ['png'] }],
    })
    if (!filePath) return

    const { writeFile } = await import('@tauri-apps/plugin-fs')
    await writeFile(filePath, new Uint8Array(await blob.arrayBuffer()))
  } catch (err) {
    console.error('Screenshot failed:', err)
    errorMsg.value = '截图失败，请重试'
  }
}

function loadFile(filePath: string) {
  if (!videoRef.value || !filePath) return
  videoRef.value.src = serveUrl(filePath)
  videoRef.value.load()
  videoRef.value.play().catch(() => {})
  document.title = filePath.split(/[\\/]/).pop() || 'Koru 视频播放器'
}

function getSubtitlesFromUrl(): { lang: string; url: string }[] {
  const params = new URLSearchParams(window.location.search)
  const subs = params.get('subtitles')
  if (!subs) return []
  try {
    return JSON.parse(decodeURIComponent(subs))
  } catch {
    return []
  }
}

function selectSubtitle(lang: string | null) {
  activeSubtitle.value = lang
  showSubtitleMenu.value = false
  if (!videoRef.value) return
  // Remove existing tracks
  const tracks = videoRef.value.querySelectorAll('track')
  tracks.forEach(t => t.remove())
  if (lang) {
    const sub = subtitles.value.find(s => s.lang === lang)
    if (sub) {
      const track = document.createElement('track')
      track.kind = 'subtitles'
      track.src = sub.url
      track.srclang = sub.lang
      track.label = sub.lang
      track.default = true
      videoRef.value.appendChild(track)
    }
  }
}

function toggleSubtitleMenu() {
  showSubtitleMenu.value = !showSubtitleMenu.value
}

watch(() => videoRef.value?.paused, (paused) => {
  isPlaying.value = !paused
})

onMounted(async () => {
  const fp = getFilePathFromUrl()
  if (fp) {
    loadFile(fp)
    subtitles.value = getSubtitlesFromUrl()
  }
  window.addEventListener('keydown', onKeyDown)

  // PiP event listeners
  if (videoRef.value) {
    videoRef.value.addEventListener('enterpictureinpicture', () => { isPiP.value = true })
    videoRef.value.addEventListener('leavepictureinpicture', () => { isPiP.value = false })
  }

  // Auto-hide keyboard shortcut overlay after 4 seconds
  setTimeout(() => { showShortcuts.value = false }, 4000)

  // Listen for hot-swap events when window is reused
  unlistenFileLoad = await listen<string>('video-player-load-file', (event) => {
    loadFile(event.payload)
  })
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeyDown)
  clearTimeout(hideTimer)
  if (unlistenFileLoad) {
    unlistenFileLoad()
  }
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
      crossorigin="anonymous"
      preload="metadata"
      @timeupdate="onTimeUpdate"
      @loadedmetadata="onLoadedMetadata"
      @play="onPlay"
      @pause="onPause"
      @ended="onEnded"
      @error="onVideoError"
    />

    <!-- VideoControls component -->
    <VideoControls
      :is-playing="isPlaying"
      :current-time="currentTime"
      :duration="duration"
      :volume="volume"
      :is-muted="isMuted"
      :playback-rate="playbackRate"
      :is-fullscreen="isFullscreen"
      :isPiP="isPiP"
      :show-subtitle-menu="showSubtitleMenu"
      :class="{ visible: showControls }"
      @toggle-play="togglePlay"
      @seek="seek"
      @set-volume="setVolume"
      @set-playback-rate="setPlaybackRate"
      @toggle-mute="toggleMute"
      @toggle-fullscreen="toggleFullscreen"
      @togglePiP="togglePiP"
      @screenshot="takeScreenshot"
      @seek-start="isSeeking = true"
      @seek-end="isSeeking = false"
      @toggle-subtitle-menu="toggleSubtitleMenu"
    />

    <!-- SubtitleTrack component -->
    <SubtitleTrack
      v-if="showSubtitleMenu"
      :subtitles="subtitles"
      :active-subtitle="activeSubtitle"
      @select="selectSubtitle"
    />

    <!-- Error overlay -->
    <div v-if="errorMsg" class="error-overlay" @click="errorMsg = ''">
      <div class="error-card">
        <svg width="48" height="48" viewBox="0 0 24 24" fill="#ff6b6b">
          <circle cx="12" cy="12" r="10" stroke="#ff6b6b" fill="none" stroke-width="2" />
          <line x1="12" y1="8" x2="12" y2="12" stroke="#ff6b6b" stroke-width="2" />
          <circle cx="12" cy="16" r="1" fill="#ff6b6b" />
        </svg>
        <div class="error-text">{{ errorMsg }}</div>
      </div>
    </div>

    <!-- Keyboard shortcut hint overlay -->
    <div v-if="showShortcuts" class="shortcuts-overlay" @click="showShortcuts = false">
      <div class="shortcuts-card">
        <div class="shortcut"><kbd>Space</kbd> 播放 / 暂停</div>
        <div class="shortcut"><kbd>← →</kbd> 快退 / 快进 5秒</div>
        <div class="shortcut"><kbd>↑ ↓</kbd> 音量增减</div>
        <div class="shortcut"><kbd>M</kbd> 静音</div>
        <div class="shortcut"><kbd>F</kbd> 全屏</div>
        <div class="shortcut"><kbd>C</kbd> 截图</div>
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

/* ── Controls visibility ── */
:deep(.controls-bar) {
  opacity: 0;
  transition: opacity 0.3s ease;
  pointer-events: none;
}

:deep(.controls-bar.visible) {
  opacity: 1;
  pointer-events: auto;
}

/* ── Keyboard shortcut hint overlay ── */
.shortcuts-overlay {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  background: rgba(0,0,0,0.5);
  z-index: 20;
  animation: fadeInOut 4s forwards;
}
.shortcuts-card {
  background: rgba(30,30,50,0.9);
  border-radius: 12px;
  padding: 20px 28px;
  color: #e0e0e0;
  font-size: 14px;
  line-height: 2;
}
.shortcut kbd {
  background: rgba(255,255,255,0.15);
  padding: 2px 8px;
  border-radius: 4px;
  font-family: monospace;
  margin-right: 8px;
}
@keyframes fadeInOut {
  0% { opacity: 0; }
  10% { opacity: 1; }
  80% { opacity: 1; }
  100% { opacity: 0; pointer-events: none; }
}

/* ── Error overlay ── */
.error-overlay {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  background: rgba(0,0,0,0.7);
  z-index: 20;
  cursor: pointer;
}
.error-card {
  text-align: center;
  color: #e0e0e0;
}
.error-text {
  margin-top: 12px;
  font-size: 14px;
}
</style>

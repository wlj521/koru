<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'

type AspectMode = 'contain' | 'cover' | 'fill' | '16:9' | '4:3'
type ScreenshotAction = 'quick' | 'copy' | 'saveAs'
type ScreenshotSize = 'source' | 'display'
type PopupMenu = 'speed' | 'screenshot' | 'settings'
type ABLoopState = 'none' | 'start' | 'active'
type LoopMode = 'none' | 'single' | 'list' | 'shuffle'

interface WatermarkSettings {
  enabled: boolean
  text: string
  position: 'topLeft' | 'topRight' | 'bottomLeft' | 'bottomRight' | 'center'
  fontSize: number
  color: string
  opacity: number
}

const props = defineProps<{
  isPlaying: boolean
  currentTime: number
  duration: number
  volume: number
  isMuted: boolean
  playbackRate: number
  isFullscreen: boolean
  isPiP: boolean
  shortcutsVisible: boolean
  playlistVisible: boolean
  infoVisible: boolean
  hasPrevious: boolean
  hasNext: boolean
  aspectMode: AspectMode
  flipped: boolean
  abLoopState: ABLoopState
  loopStart: number | null
  loopEnd: number | null
  screenshotSize: ScreenshotSize
  loopMode: LoopMode

}>()

const emit = defineEmits<{
  togglePlay: []
  previous: []
  next: []
  seek: [time: number]
  setVolume: [volume: number]
  setPlaybackRate: [rate: number]
  toggleMute: []
  toggleFullscreen: []
  togglePiP: []
  toggleShortcuts: []
  togglePlaylist: []
  toggleInfo: []
  cycleABLoop: []
  setAspectMode: [mode: AspectMode]
  rotate: [direction: 'left' | 'right']
  toggleFlip: []
  screenshot: [action: ScreenshotAction, size: ScreenshotSize]
  setScreenshotSize: [size: ScreenshotSize]
  toggleLoopMode: []

  'seek-start': []
  'seek-end': []
  'popup-menu-change': [open: boolean]
}>()

const speedOptions = [2.0, 1.5, 1.25, 1.0, 0.75, 0.5]
const aspectOptions: { value: AspectMode; label: string }[] = [
  { value: 'contain', label: '原始' },
  { value: 'cover', label: '裁剪' },
  { value: 'fill', label: '拉伸' },
  { value: '16:9', label: '16:9' },
  { value: '4:3', label: '4:3' },
]
const isSeeking = ref(false)
const volumeActive = ref(false)
const activeMenu = ref<PopupMenu | null>(null)

const volumePercent = computed(() =>
  Math.round(Math.max(0, Math.min(1, props.isMuted ? 0 : props.volume)) * 100),
)

const formattedCurrentTime = computed(() => formatTime(props.currentTime))
const formattedDuration = computed(() => formatTime(props.duration))
const abLoopLabel = computed(() => props.abLoopState === 'start' ? 'A' : 'A-B')
const abLoopTitle = computed(() => {
  if (props.abLoopState === 'none') return '设置 A 点'
  if (props.abLoopState === 'start') return '设置 B 点'
  return '清除 A-B 循环'
})

const loopModeIcon = computed(() => {
  switch (props.loopMode) {
    case 'single': return '🔂'
    case 'list': return '🔁'
    case 'shuffle': return '🔀'
    default: return '➡️'
  }
})

const loopModeTitle = computed(() => {
  switch (props.loopMode) {
    case 'single': return '单曲循环'
    case 'list': return '列表循环'
    case 'shuffle': return '随机播放'
    default: return '顺序播放'
  }
})

function formatTime(seconds: number): string {
  if (!isFinite(seconds) || seconds < 0) return '0:00'
  const h = Math.floor(seconds / 3600)
  const m = Math.floor((seconds % 3600) / 60)
  const s = Math.floor(seconds % 60)
  if (h > 0) return `${h}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`
  return `${m}:${String(s).padStart(2, '0')}`
}

function onProgressClick(e: MouseEvent) {
  if (!props.duration) return
  const bar = e.currentTarget as HTMLElement
  const rect = bar.getBoundingClientRect()
  const ratio = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width))
  emit('seek', ratio * props.duration)
}

function onProgressDrag(e: MouseEvent) {
  if (!props.duration) return
  isSeeking.value = true
  emit('seek-start')
  const bar = e.currentTarget as HTMLElement
  const rect = bar.getBoundingClientRect()

  function onMove(ev: MouseEvent) {
    const ratio = Math.max(0, Math.min(1, (ev.clientX - rect.left) / rect.width))
    emit('seek', ratio * props.duration)
  }

  function onUp() {
    isSeeking.value = false
    emit('seek-end')
    document.removeEventListener('mousemove', onMove)
    document.removeEventListener('mouseup', onUp)
  }

  document.addEventListener('mousemove', onMove)
  document.addEventListener('mouseup', onUp)
}

function volumeFromClientY(rail: HTMLElement, clientY: number) {
  const rect = rail.getBoundingClientRect()
  if (rect.height <= 0) return 0
  const ratio = 1 - (clientY - rect.top) / rect.height
  return Math.max(0, Math.min(1, ratio))
}

function onVolumeRailPointer(e: MouseEvent | TouchEvent, rail: HTMLElement) {
  const clientY = 'touches' in e ? e.touches[0]?.clientY : e.clientY
  if (clientY == null) return
  emit('setVolume', volumeFromClientY(rail, clientY))
}

function onVolumeDragStart(e: MouseEvent | TouchEvent) {
  const rail = (e.currentTarget as HTMLElement)
  volumeActive.value = true
  onVolumeRailPointer(e, rail)

  function onMove(ev: MouseEvent | TouchEvent) {
    if ('touches' in ev) ev.preventDefault()
    onVolumeRailPointer(ev, rail)
  }

  function onUp() {
    volumeActive.value = false
    document.removeEventListener('mousemove', onMove)
    document.removeEventListener('mouseup', onUp)
    document.removeEventListener('touchmove', onMove)
    document.removeEventListener('touchend', onUp)
  }

  document.addEventListener('mousemove', onMove)
  document.addEventListener('mouseup', onUp)
  document.addEventListener('touchmove', onMove, { passive: false })
  document.addEventListener('touchend', onUp)
}

function setActiveMenu(menu: PopupMenu | null) {
  if (activeMenu.value === menu) return
  activeMenu.value = menu
  emit('popup-menu-change', menu !== null)
}

function toggleMenu(menu: PopupMenu) {
  setActiveMenu(activeMenu.value === menu ? null : menu)
}

function closePopupMenu() {
  setActiveMenu(null)
}

function selectSpeed(rate: number) {
  emit('setPlaybackRate', rate)
  closePopupMenu()
}

function triggerScreenshot(action: ScreenshotAction) {
  emit('screenshot', action, props.screenshotSize)
  closePopupMenu()
}


function showInfo() {
  emit('toggleInfo')
  closePopupMenu()
}

onMounted(() => {
  document.addEventListener('click', closePopupMenu)
})

onBeforeUnmount(() => {
  document.removeEventListener('click', closePopupMenu)
})
</script>

<template>
  <div class="controls-bar" @dblclick.stop>
    <div class="progress-bar" @click="onProgressClick" @mousedown="onProgressDrag">
      <div class="progress-track">
        <div class="progress-filled" :style="{ width: duration ? (currentTime / duration * 100) + '%' : '0%' }" />
        <span v-if="loopStart !== null && duration" class="loop-marker start" :style="{ left: (loopStart / duration * 100) + '%' }">A</span>
        <span v-if="loopEnd !== null && duration" class="loop-marker end" :style="{ left: (loopEnd / duration * 100) + '%' }">B</span>
      </div>
    </div>

    <div class="controls-row">
      <div class="controls-left">
        <span class="time-display">{{ formattedCurrentTime }} / {{ formattedDuration }}</span>
        <button
          class="ab-loop-btn"
          :class="{ active: abLoopState !== 'none' }"
          type="button"
          :title="`${abLoopTitle}（[ 设置 A，] 设置 B，R 清除）`"
          @click="emit('cycleABLoop')"
        >
          {{ abLoopLabel }}
        </button>
      </div>

      <div class="controls-center">
        <button class="ctrl-btn" type="button" title="上一个视频" :disabled="!hasPrevious" @click="emit('previous')">
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M19 20L9 12l10-8v16zM5 19V5"/></svg>
        </button>

        <button class="ctrl-btn play-btn" type="button" :title="isPlaying ? '暂停 (Space)' : '播放 (Space)'" @click="emit('togglePlay')">
          <svg v-if="!isPlaying" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="6 3 20 12 6 21 6 3"/></svg>
          <svg v-else width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="6" y="4" width="4" height="16" rx="1"/><rect x="14" y="4" width="4" height="16" rx="1"/></svg>
        </button>

        <button class="ctrl-btn" type="button" title="下一个视频" :disabled="!hasNext" @click="emit('next')">
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 4l10 8-10 8V4zM19 5v14"/></svg>
        </button>

        <button class="loop-mode-btn" type="button" :title="loopModeTitle" @click.stop="emit('toggleLoopMode')">
          <!-- 顺序播放 -->
          <svg v-if="loopMode === 'none'" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="17 1 21 5 17 9"/><path d="M3 11V9a4 4 0 0 1 4-4h14"/><polyline points="7 23 3 19 7 15"/><path d="M21 13v2a4 4 0 0 1-4 4H3"/></svg>
          <!-- 单曲循环 -->
          <svg v-else-if="loopMode === 'single'" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="17 1 21 5 17 9"/><path d="M3 11V9a4 4 0 0 1 4-4h14"/><polyline points="7 23 3 19 7 15"/><path d="M21 13v2a4 4 0 0 1-4 4H3"/><text x="12" y="15" font-size="7" font-weight="bold" text-anchor="middle" fill="currentColor" stroke="none">1</text></svg>
          <!-- 列表循环 -->
          <svg v-else-if="loopMode === 'list'" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="17 1 21 5 17 9"/><path d="M3 11V9a4 4 0 0 1 4-4h14"/><polyline points="7 23 3 19 7 15"/><path d="M21 13v2a4 4 0 0 1-4 4H3"/></svg>
          <!-- 随机播放 -->
          <svg v-else width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M2 18h1.4c1.3 0 2.5-.6 3.3-1.7l6.1-8.6c.7-1.1 2-1.7 3.3-1.7H22"/><path d="m18 2 4 4-4 4"/><path d="M2 6h1.9c1.5 0 2.9.9 3.6 2.2"/><path d="M22 18h-5.9c-1.3 0-2.6-.7-3.3-1.8l-.5-.8"/><path d="m18 14 4 4-4 4"/></svg>
        </button>
        <div class="volume-control" :class="{ expanded: volumeActive }">
          <div class="volume-slider-wrap">
            <div class="volume-slider-panel">
              <div
                class="volume-rail"
                role="slider"
                tabindex="0"
                title="音量"
                :aria-valuemin="0"
                :aria-valuemax="100"
                :aria-valuenow="volumePercent"
                :aria-valuetext="`${volumePercent}%`"
                @mousedown.prevent="onVolumeDragStart"
                @touchstart.prevent="onVolumeDragStart"
              >
                <div class="volume-rail-track">
                  <div class="volume-rail-fill" :style="{ height: volumePercent + '%' }" />
                  <div class="volume-rail-thumb" :style="{ bottom: volumePercent + '%' }" />
                </div>
              </div>
            </div>
          </div>
          <button class="ctrl-btn" type="button" :title="isMuted ? '取消静音 (M)' : '静音 (M)'" @click="emit('toggleMute')">
            <svg v-if="isMuted || volume === 0" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><line x1="23" y1="9" x2="17" y2="15"/><line x1="17" y1="9" x2="23" y2="15"/></svg>
            <svg v-else-if="volume < 0.5" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><path d="M15.54 8.46a5 5 0 0 1 0 7.07"/></svg>
            <svg v-else width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><path d="M15.54 8.46a5 5 0 0 1 0 7.07"/><path d="M19.07 4.93a10 10 0 0 1 0 14.14"/></svg>
          </button>
        </div>
        <div class="menu-control speed-control">
          <button
            class="speed-trigger"
            type="button"
            aria-haspopup="menu"
            :aria-expanded="activeMenu === 'speed'"
            title="播放速度"
            @click.stop="toggleMenu('speed')"
          >
            <span>{{ playbackRate }}x</span>
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" :class="{ expanded: activeMenu === 'speed' }">
              <polyline points="6 15 12 9 18 15" />
            </svg>
          </button>

          <Transition name="popup-menu">
            <div v-if="activeMenu === 'speed'" class="popup-card speed-menu" role="menu" @click.stop>
              <button
                v-for="rate in speedOptions"
                :key="rate"
                class="speed-option"
                :class="{ active: rate === playbackRate }"
                type="button"
                role="menuitemradio"
                :aria-checked="rate === playbackRate"
                @click="selectSpeed(rate)"
              >
                {{ rate }}x
              </button>
            </div>
          </Transition>
        </div>
      </div>

      <div class="controls-right">
        <button class="ctrl-btn" :class="{ 'active-btn': playlistVisible }" type="button" title="播放列表" @click="emit('togglePlaylist')">
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 6h11M4 12h11M4 18h7" /><path d="m16 15 5 3-5 3v-6Z" /></svg>
        </button>

        <button class="ctrl-btn" :class="{ 'active-btn': shortcutsVisible }" type="button" title="查看快捷键" aria-label="查看快捷键" @click="emit('toggleShortcuts')">
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="6" width="18" height="12" rx="2" /><path d="M7 10h.01M10 10h.01M13 10h.01M16 10h.01M7 14h10" /></svg>
        </button>

        <div class="menu-control">
          <button class="ctrl-btn" type="button" title="截图" :aria-expanded="activeMenu === 'screenshot'" @click.stop="toggleMenu('screenshot')">
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 19V5c0-1.1-.9-2-2-2H5c-1.1 0-2 .9-2 2v14c0 1.1.9 2 2 2h14c1.1 0 2-.9 2-2z"/><circle cx="12" cy="12" r="3" fill="currentColor" stroke="none"/></svg>
          </button>

          <Transition name="popup-menu">
            <div v-if="activeMenu === 'screenshot'" class="popup-card screenshot-menu" @click.stop>
              <div class="popup-title">截图</div>
              <button type="button" class="menu-action" @click="triggerScreenshot('quick')">
                <span>快速保存</span><small>图片/Koru/Screenshots</small>
              </button>
              <button type="button" class="menu-action" @click="triggerScreenshot('copy')">复制到剪贴板</button>
              <button type="button" class="menu-action" @click="triggerScreenshot('saveAs')">另存为...</button>
              <div class="menu-separator" />
              <div class="popup-title compact">截图尺寸</div>
              <div class="size-options">
                  <button type="button" :class="{ active: screenshotSize === 'source' }" @click="emit('setScreenshotSize', 'source')">原始</button>
                  <button type="button" :class="{ active: screenshotSize === 'display' }" @click="emit('setScreenshotSize', 'display')">窗口</button>
                </div>

              </div>
            </Transition>
          </div>

        <div class="menu-control">
          <button class="ctrl-btn" :class="{ 'active-btn': activeMenu === 'settings' || infoVisible }" type="button" title="画面和窗口设置" :aria-expanded="activeMenu === 'settings'" @click.stop="toggleMenu('settings')">
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 7h10M18 7h2M4 17h2M10 17h10M14 4v6M10 14v6" /></svg>
          </button>

          <Transition name="popup-menu">
            <div v-if="activeMenu === 'settings'" class="popup-card settings-menu" @click.stop>
              <div class="popup-title">画面比例</div>
              <div class="aspect-options">
                <button v-for="option in aspectOptions" :key="option.value" type="button" :class="{ active: aspectMode === option.value }" @click="emit('setAspectMode', option.value)">
                  {{ option.label }}
                </button>
              </div>

              <div class="popup-title settings-section">旋转与翻转</div>
              <div class="transform-actions">
                <button type="button" title="逆时针旋转" @click="emit('rotate', 'left')">↶</button>
                <button type="button" title="顺时针旋转" @click="emit('rotate', 'right')">↷</button>
                <button type="button" :class="{ active: flipped }" title="水平翻转" @click="emit('toggleFlip')">↔</button>
              </div>

              <div class="menu-separator" />
              <button type="button" class="menu-action setting-action" :class="{ active: infoVisible }" @click="showInfo">
                <span>视频信息</span><small>查看详情</small>
              </button>
            </div>
          </Transition>
        </div>

        <button class="ctrl-btn" :class="{ 'active-btn': isPiP }" type="button" title="画中画" @click="emit('togglePiP')">
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="3" width="20" height="14" rx="2" /><rect x="11" y="11" width="10" height="7" rx="1" fill="currentColor" stroke="none" opacity="0.8"/></svg>
        </button>

        <button class="ctrl-btn" type="button" :title="isFullscreen ? '退出全屏 (F / Esc)' : '全屏 (F)'" @click="emit('toggleFullscreen')">
          <svg v-if="!isFullscreen" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M7 14H5v5h5v-2H7v-3zm-2-4h2V7h3V5H5v5zm12 7h-3v2h5v-5h-2v3zM14 5v2h3v3h2V5h-5z"/></svg>
          <svg v-else width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 16h3v3h2v-5H5v2zm3-8H5v2h5V5H8v3zm6 11h2v-3h3v-2h-5v5zm2-11V5h-2v5h5V8h-3z"/></svg>
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.controls-bar button:focus,
.controls-bar input:focus {
  outline: none;
  box-shadow: none;
}

/* 键盘用户必须能看到焦点位置：只消除鼠标点击的焦点环，
   :focus-visible（键盘 Tab / 方向键）保留一个可见的高对比描边。 */
.controls-bar button:focus-visible,
.controls-bar input:focus-visible {
  outline: 2px solid #5eead4;
  outline-offset: 2px;
  box-shadow: none;
}

.controls-bar {
  position: absolute;
  right: 0;
  bottom: 0;
  left: 0;
  padding: 24px 12px 8px;
  background: linear-gradient(transparent, rgba(0, 0, 0, 0.88));
  pointer-events: auto;
  z-index: 25;
}

.progress-bar {
  width: 100%;
  height: 16px;
  display: flex;
  align-items: center;
  padding: 6px 0;
  cursor: pointer;
}

.progress-track {
  position: relative;
  width: 100%;
  height: 4px;
  overflow: hidden;
  border-radius: 2px;
  background: rgba(255, 255, 255, 0.25);
  transition: height 0.15s ease;
}

.progress-bar:hover .progress-track { height: 6px; }
.progress-filled { height: 100%; border-radius: 2px; background: var(--color-progress-fill); }

.loop-marker {
  position: absolute;
  top: 50%;
  width: 2px;
  height: 10px;
  color: #22d3a6;
  background: #22d3a6;
  font-size: 0;
  transform: translate(-1px, -50%);
  z-index: 2;
}

.loop-marker.end { color: #fbbf24; background: #fbbf24; }

.controls-row {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
  align-items: center;
  gap: 8px;
  padding: 2px 0 4px;
}

.controls-left,
.controls-center,
.controls-right {
  min-width: 0;
  display: flex;
  align-items: center;
  gap: 5px;
}

.controls-left { justify-self: start; }
.controls-center {
  justify-self: center;
  gap: 4px;
}
.controls-right { justify-self: end; justify-content: flex-end; }

.ctrl-btn {
  width: 32px;
  height: 32px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  padding: 0;
  border: none;
  border-radius: 8px;
  color: #cbd5e1;
  background: none;
  cursor: pointer;
  outline: none;
  transition: background 0.2s ease, color 0.2s ease;
}

.ctrl-btn:hover:not(:disabled) { color: #e2e8f0; background: rgba(255, 255, 255, 0.08); }
.ctrl-btn:focus { outline: none; box-shadow: none; }
.ctrl-btn:focus-visible { outline: 2px solid #5eead4; outline-offset: 2px; box-shadow: none; }
.ctrl-btn:disabled { opacity: 0.35; cursor: default; }
.active-btn { color: #5eead4; background: rgba(94, 234, 212, 0.1); }

.ctrl-btn.play-btn {
  width: 38px;
  height: 38px;
}

  .loop-mode-btn {
    width: 32px;
    height: 32px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 0;
    border: none;
    border-radius: 8px;
    color: #cbd5e1;
    background: none;
    cursor: pointer;
    transition: background 0.15s ease, color 0.15s ease;
  }

  .loop-mode-btn:hover {
    color: #e2e8f0;
    background: rgba(255, 255, 255, 0.08);
  }

.time-display {
  color: #ccc;
  font-size: 12px;
  font-variant-numeric: tabular-nums;
  user-select: none;
  white-space: nowrap;
}

.ab-loop-btn {
  min-width: 40px;
  height: 28px;
  padding: 0 7px;
  border: none;
  border-radius: 8px;
  color: rgba(203, 213, 225, 0.8);
  background: transparent;
  cursor: pointer;
  font-size: 10px;
  font-weight: 600;
}

.ab-loop-btn:hover { color: #e2e8f0; background: rgba(255, 255, 255, 0.08); }
.ab-loop-btn.active { color: #5eead4; background: rgba(94, 234, 212, 0.1); }

.volume-control {
  position: relative;
  display: flex;
  align-items: center;
  flex-shrink: 0;
}

.volume-slider-wrap {
  position: absolute;
  left: 50%;
  bottom: calc(100% - 2px);
  z-index: 40;
  padding-bottom: 10px;
  opacity: 0;
  pointer-events: none;
  transform: translateX(-50%) translateY(4px);
  transition: opacity 0.16s ease, transform 0.16s ease;
}

.volume-control:hover .volume-slider-wrap,
.volume-control:focus-within .volume-slider-wrap,
.volume-control.expanded .volume-slider-wrap {
  opacity: 1;
  pointer-events: auto;
  transform: translateX(-50%) translateY(0);
}

.volume-slider-panel {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 34px;
  height: 112px;
  padding: 12px 0;
  border: 1px solid rgba(255, 255, 255, 0.14);
  border-radius: 11px;
  background: rgba(20, 20, 28, 0.97);
  box-shadow: 0 14px 38px rgba(0, 0, 0, 0.45), inset 0 1px rgba(255, 255, 255, 0.06);
  backdrop-filter: blur(18px);
}

.volume-rail {
  width: 24px;
  height: 88px;
  display: flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  outline: none;
  touch-action: none;
}

.volume-rail-track {
  position: relative;
  width: 4px;
  height: 100%;
  overflow: visible;
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.25);
}

.volume-rail-fill {
  position: absolute;
  right: 0;
  bottom: 0;
  left: 0;
  border-radius: 999px;
  background: #5eead4;
}

.volume-rail-thumb {
  position: absolute;
  left: 50%;
  width: 12px;
  height: 12px;
  border-radius: 50%;
  background: #5eead4;
  box-shadow: 0 0 0 1px rgba(0, 0, 0, 0.2);
  transform: translate(-50%, 50%);
  pointer-events: none;
}

.menu-control { position: relative; flex-shrink: 0; }

.speed-trigger {
  min-width: 32px;
  height: 32px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 1px;
  padding: 0 4px;
  border: none;
  border-radius: 8px;
  color: #cbd5e1;
  background: none;
  cursor: pointer;
  font-size: 12px;
  font-weight: 600;
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
  transition: background 0.2s ease, color 0.2s ease;
}

.speed-trigger:hover,
.speed-trigger[aria-expanded="true"] { color: #e2e8f0; background: rgba(255, 255, 255, 0.08); }
.speed-trigger svg { width: 10px; height: 10px; flex-shrink: 0; transition: transform 0.2s ease; }
.speed-trigger svg.expanded { transform: rotate(180deg); }

.popup-card {
  position: absolute;
  right: 0;
  bottom: calc(100% + 10px);
  padding: 8px 6px;
  border: 1px solid rgba(255, 255, 255, 0.14);
  border-radius: 11px;
  color: #f5f5f5;
  background: rgba(20, 20, 28, 0.97);
  box-shadow: 0 14px 38px rgba(0, 0, 0, 0.45), inset 0 1px rgba(255, 255, 255, 0.06);
  backdrop-filter: blur(18px);
  z-index: 30;
}

.popup-card::after {
  content: '';
  position: absolute;
  right: 11px;
  bottom: -5px;
  width: 10px;
  height: 10px;
  border-right: 1px solid rgba(255, 255, 255, 0.14);
  border-bottom: 1px solid rgba(255, 255, 255, 0.14);
  background: rgba(20, 20, 28, 0.97);
  transform: rotate(45deg);
}

.popup-title {
  margin: 2px 8px 6px;
  color: rgba(255, 255, 255, 0.5);
  font-size: 10px;
  font-weight: 600;
  letter-spacing: 0.04em;
}

.popup-title.compact { margin-top: 6px; }

.speed-menu {
  right: auto;
  left: 50%;
  width: 58px;
  padding: 6px 4px;
  translate: -50% 0;
}

.speed-menu::after {
  right: auto;
  left: 50%;
  translate: -50% 0;
}

.speed-menu .popup-title {
  margin: 2px 4px 4px;
  text-align: center;
}

.speed-option {
  width: 100%;
  height: 28px;
  padding: 0 4px;
  border: none;
  border-radius: 6px;
  color: rgba(255, 255, 255, 0.74);
  background: transparent;
  cursor: pointer;
  font-size: 12px;
  font-weight: 500;
  font-variant-numeric: tabular-nums;
  text-align: center;
}

.speed-option:hover { color: #fff; background: rgba(255, 255, 255, 0.09); }
.speed-option.active { color: #22d3a6; background: rgba(34, 211, 166, 0.12); font-weight: 600; }

.screenshot-menu { width: 172px; }
.settings-menu { width: 210px; padding: 9px; }

.menu-action {
  width: 100%;
  min-height: 30px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 6px 9px;
  border: none;
  border-radius: 8px;
  color: rgba(203, 213, 225, 0.82);
  background: transparent;
  cursor: pointer;
  font-size: 11px;
  text-align: left;
}

.menu-action:hover { color: #e2e8f0; background: rgba(255, 255, 255, 0.08); }
.menu-action.active { color: #5eead4; background: rgba(94, 234, 212, 0.1); }
.menu-action small { color: rgba(255, 255, 255, 0.36); font-size: 8px; }

.menu-separator { height: 1px; margin: 6px 4px; background: rgba(255, 255, 255, 0.08); }

.size-options,
.aspect-options,
.transform-actions { display: flex; gap: 4px; }

.size-options { padding: 0 6px 4px; }
.size-options button,
.aspect-options button,
.transform-actions button {
  height: 28px;
  flex: 1;
  padding: 0 5px;
  border: none;
  border-radius: 8px;
  color: rgba(203, 213, 225, 0.75);
  background: rgba(255, 255, 255, 0.055);
  cursor: pointer;
  font-size: 9px;
}

.size-options button:hover,
.aspect-options button:hover,
.transform-actions button:hover { color: #e2e8f0; background: rgba(255, 255, 255, 0.08); }

.size-options button.active,
.aspect-options button.active,
.transform-actions button.active { color: #5eead4; background: rgba(94, 234, 212, 0.1); }

.aspect-options { display: grid; grid-template-columns: repeat(3, 1fr); }
.settings-section { margin-top: 10px; }
.transform-actions button { font-size: 16px; }
.setting-action { min-height: 32px; }

.popup-menu-enter-active,
.popup-menu-leave-active { transition: opacity 0.16s ease, transform 0.16s ease; transform-origin: right bottom; }
.popup-menu-enter-from,
.popup-menu-leave-to { opacity: 0; transform: translateY(6px) scale(0.96); }

.speed-menu.popup-menu-enter-active,
.speed-menu.popup-menu-leave-active { transform-origin: center bottom; }

@media (max-width: 780px) {
  .controls-left,
  .controls-center,
  .controls-right { gap: 3px; }
  .speed-trigger { min-width: 30px; padding: 0 3px; }
}

@media (max-width: 680px) {
  .time-display { font-size: 10px; }
  .controls-row { gap: 4px; }
  .ctrl-btn { width: 30px; }
  .play-btn { width: 34px; height: 34px; }
  .ab-loop-btn { min-width: 34px; padding: 0 4px; }
}
</style>

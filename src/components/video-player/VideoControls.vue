<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'

type AspectMode = 'contain' | 'cover' | 'fill' | '16:9' | '4:3'
type ScreenshotAction = 'quick' | 'copy' | 'saveAs'
type ScreenshotSize = 'source' | 'display'
type PopupMenu = 'speed' | 'screenshot' | 'settings'
type ABLoopState = 'none' | 'start' | 'active'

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
  alwaysOnTop: boolean
  aspectMode: AspectMode
  flipped: boolean
  abLoopState: ABLoopState
  loopStart: number | null
  loopEnd: number | null
  screenshotSize: ScreenshotSize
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
  toggleAlwaysOnTop: []
  cycleABLoop: []
  setAspectMode: [mode: AspectMode]
  rotate: [direction: 'left' | 'right']
  toggleFlip: []
  screenshot: [action: ScreenshotAction, size: ScreenshotSize]
  setScreenshotSize: [size: ScreenshotSize]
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
const activeMenu = ref<PopupMenu | null>(null)

const formattedCurrentTime = computed(() => formatTime(props.currentTime))
const formattedDuration = computed(() => formatTime(props.duration))
const abLoopLabel = computed(() => props.abLoopState === 'start' ? 'A' : 'A-B')
const abLoopTitle = computed(() => {
  if (props.abLoopState === 'none') return '设置 A 点'
  if (props.abLoopState === 'start') return '设置 B 点'
  return '清除 A-B 循环'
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

function onVolumeInput(e: Event) {
  emit('setVolume', parseFloat((e.target as HTMLInputElement).value))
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
        <button class="ctrl-btn" type="button" title="上一个视频" :disabled="!hasPrevious" @click="emit('previous')">
          <svg width="18" height="18" viewBox="0 0 24 24" fill="currentColor">
            <path d="M6 5h2v14H6V5zm3.5 7L18 5v14l-8.5-7z" />
          </svg>
        </button>

        <button class="ctrl-btn" type="button" :title="isPlaying ? '暂停 (Space)' : '播放 (Space)'" @click="emit('togglePlay')">
          <svg v-if="!isPlaying" width="18" height="18" viewBox="0 0 24 24" fill="currentColor">
            <path d="M8 5v14l11-7z" />
          </svg>
          <svg v-else width="18" height="18" viewBox="0 0 24 24" fill="currentColor">
            <path d="M6 4h4v16H6zM14 4h4v16h-4z" />
          </svg>
        </button>

        <button class="ctrl-btn" type="button" title="下一个视频" :disabled="!hasNext" @click="emit('next')">
          <svg width="18" height="18" viewBox="0 0 24 24" fill="currentColor">
            <path d="M16 5h2v14h-2V5zM6 5l8.5 7L6 19V5z" />
          </svg>
        </button>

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

      <div class="controls-right">
        <button class="ctrl-btn" type="button" :title="isMuted ? '取消静音 (M)' : '静音 (M)'" @click="emit('toggleMute')">
          <svg v-if="isMuted || volume === 0" width="18" height="18" viewBox="0 0 24 24" fill="currentColor">
            <path d="M16.5 12c0-1.77-1.02-3.29-2.5-4.03v2.21l2.45 2.45c.03-.2.05-.41.05-.63zm2.5 0c0 .94-.2 1.82-.54 2.64l1.51 1.51C20.63 14.91 21 13.5 21 12c0-4.28-2.99-7.86-7-8.77v2.06c2.89.86 5 3.54 5 6.71zM4.27 3 3 4.27 7.73 9H3v6h4l5 5v-6.73l4.25 4.25c-.67.52-1.42.93-2.25 1.18v2.06c1.38-.31 2.63-.95 3.69-1.81L19.73 21 21 19.73l-9-9L4.27 3zM12 4 9.91 6.09 12 8.18V4z" />
          </svg>
          <svg v-else-if="volume < 0.5" width="18" height="18" viewBox="0 0 24 24" fill="currentColor">
            <path d="M18.5 12c0-1.77-1.02-3.29-2.5-4.03v8.05c1.48-.73 2.5-2.25 2.5-4.02zM5 9v6h4l5 5V4L9 9H5z" />
          </svg>
          <svg v-else width="18" height="18" viewBox="0 0 24 24" fill="currentColor">
            <path d="M3 9v6h4l5 5V4L7 9H3zm13.5 3c0-1.77-1.02-3.29-2.5-4.03v8.05c1.48-.73 2.5-2.25 2.5-4.02zM14 3.23v2.06c2.89.86 5 3.54 5 6.71s-2.11 5.85-5 6.71v2.06c4.01-.91 7-4.49 7-8.77s-2.99-7.86-7-8.77z" />
          </svg>
        </button>
        <input
          class="volume-slider"
          type="range"
          min="0"
          max="1"
          step="0.01"
          :value="isMuted ? 0 : volume"
          title="音量"
          @input="onVolumeInput"
        />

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
              <div class="popup-title">播放速度</div>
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

        <button class="ctrl-btn" :class="{ 'active-btn': playlistVisible }" type="button" title="播放列表" @click="emit('togglePlaylist')">
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round">
            <path d="M4 6h11M4 12h11M4 18h7" />
            <path d="m16 15 5 3-5 3v-6Z" />
          </svg>
        </button>

        <button class="ctrl-btn" :class="{ 'active-btn': shortcutsVisible }" type="button" title="查看快捷键" aria-label="查看快捷键" @click="emit('toggleShortcuts')">
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
            <rect x="3" y="6" width="18" height="12" rx="2" />
            <path d="M7 10h.01M10 10h.01M13 10h.01M16 10h.01M7 14h10" />
          </svg>
        </button>

        <div class="menu-control">
          <button class="ctrl-btn" type="button" title="截图" :aria-expanded="activeMenu === 'screenshot'" @click.stop="toggleMenu('screenshot')">
            <svg width="18" height="18" viewBox="0 0 24 24" fill="currentColor">
              <path d="M21 19V5c0-1.1-.9-2-2-2H5c-1.1 0-2 .9-2 2v14c0 1.1.9 2 2 2h14c1.1 0 2-.9 2-2zM8.5 13.5l2.5 3.01L14.5 12l4.5 6H5l3.5-4.5z" />
            </svg>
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
          <button class="ctrl-btn" :class="{ 'active-btn': activeMenu === 'settings' || alwaysOnTop || infoVisible }" type="button" title="画面和窗口设置" :aria-expanded="activeMenu === 'settings'" @click.stop="toggleMenu('settings')">
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
              <path d="M4 7h10M18 7h2M4 17h2M10 17h10M14 4v6M10 14v6" />
            </svg>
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
              <button type="button" class="menu-action setting-action" :class="{ active: alwaysOnTop }" @click="emit('toggleAlwaysOnTop')">
                <span>窗口置顶</span><small>{{ alwaysOnTop ? '已开启' : '已关闭' }}</small>
              </button>
              <button type="button" class="menu-action setting-action" :class="{ active: infoVisible }" @click="showInfo">
                <span>视频信息</span><small>查看详情</small>
              </button>
            </div>
          </Transition>
        </div>

        <button class="ctrl-btn" :class="{ 'active-btn': isPiP }" type="button" title="画中画" @click="emit('togglePiP')">
          <svg width="18" height="18" viewBox="0 0 24 24" fill="currentColor">
            <rect x="2" y="3" width="20" height="14" rx="2" stroke="currentColor" fill="none" stroke-width="2" />
            <rect x="11" y="11" width="10" height="7" rx="1" fill="currentColor" opacity="0.8" />
          </svg>
        </button>

        <button class="ctrl-btn" type="button" :title="isFullscreen ? '退出全屏 (F)' : '全屏 (F)'" @click="emit('toggleFullscreen')">
          <svg v-if="!isFullscreen" width="18" height="18" viewBox="0 0 24 24" fill="currentColor">
            <path d="M7 14H5v5h5v-2H7v-3zm-2-4h2V7h3V5H5v5zm12 7h-3v2h5v-5h-2v3zM14 5v2h3v3h2V5h-5z" />
          </svg>
          <svg v-else width="18" height="18" viewBox="0 0 24 24" fill="currentColor">
            <path d="M5 16h3v3h2v-5H5v2zm3-8H5v2h5V5H8v3zm6 11h2v-3h3v-2h-5v5zm2-11V5h-2v5h5V8h-3z" />
          </svg>
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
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
.progress-filled { height: 100%; border-radius: 2px; background: #60a5fa; }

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
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 2px 0 4px;
}

.controls-left,
.controls-right {
  min-width: 0;
  display: flex;
  align-items: center;
  gap: 5px;
}

.controls-right { justify-content: flex-end; }

.ctrl-btn {
  width: 32px;
  height: 32px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  padding: 0;
  border: none;
  border-radius: 5px;
  color: #e0e0e0;
  background: none;
  cursor: pointer;
  transition: background 0.15s ease, color 0.15s ease;
}

.ctrl-btn:hover:not(:disabled) { color: #fff; background: rgba(255, 255, 255, 0.12); }
.ctrl-btn:disabled { opacity: 0.3; cursor: default; }
.active-btn { color: #22d3a6; background: rgba(34, 211, 166, 0.12); }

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
  border-radius: 5px;
  color: rgba(255, 255, 255, 0.62);
  background: transparent;
  cursor: pointer;
  font-size: 10px;
  font-weight: 600;
}

.ab-loop-btn:hover { color: #fff; background: rgba(255, 255, 255, 0.1); }
.ab-loop-btn.active { color: #22d3a6; background: rgba(34, 211, 166, 0.12); }

.volume-slider {
  width: 68px;
  height: 4px;
  appearance: none;
  border-radius: 2px;
  outline: none;
  background: rgba(255, 255, 255, 0.25);
  cursor: pointer;
}

.volume-slider::-webkit-slider-thumb {
  width: 12px;
  height: 12px;
  appearance: none;
  border-radius: 50%;
  background: #60a5fa;
  cursor: pointer;
}

.menu-control { position: relative; flex-shrink: 0; }

.speed-trigger {
  min-width: 60px;
  height: 32px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 4px;
  padding: 0 7px;
  border: none;
  border-radius: 6px;
  color: #e0e0e0;
  background: transparent;
  cursor: pointer;
  font-size: 12px;
  font-weight: 600;
  font-variant-numeric: tabular-nums;
}

.speed-trigger:hover,
.speed-trigger[aria-expanded="true"] { color: #fff; background: rgba(255, 255, 255, 0.12); }
.speed-trigger svg { width: 12px; height: 12px; transition: transform 0.2s ease; }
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
.speed-menu { width: 84px; }
.speed-menu::after { right: 22px; }

.speed-option {
  width: 100%;
  height: 30px;
  padding: 0 12px;
  border: none;
  border-radius: 6px;
  color: rgba(255, 255, 255, 0.74);
  background: transparent;
  cursor: pointer;
  font-size: 12px;
  font-weight: 500;
  font-variant-numeric: tabular-nums;
  text-align: left;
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
  border-radius: 6px;
  color: rgba(255, 255, 255, 0.76);
  background: transparent;
  cursor: pointer;
  font-size: 11px;
  text-align: left;
}

.menu-action:hover { color: #fff; background: rgba(255, 255, 255, 0.09); }
.menu-action.active { color: #22d3a6; background: rgba(34, 211, 166, 0.1); }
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
  border-radius: 5px;
  color: rgba(255, 255, 255, 0.6);
  background: rgba(255, 255, 255, 0.055);
  cursor: pointer;
  font-size: 9px;
}

.size-options button:hover,
.aspect-options button:hover,
.transform-actions button:hover { color: #fff; background: rgba(255, 255, 255, 0.1); }

.size-options button.active,
.aspect-options button.active,
.transform-actions button.active { color: #22d3a6; background: rgba(34, 211, 166, 0.14); }

.aspect-options { display: grid; grid-template-columns: repeat(3, 1fr); }
.settings-section { margin-top: 10px; }
.transform-actions button { font-size: 16px; }
.setting-action { min-height: 32px; }

.popup-menu-enter-active,
.popup-menu-leave-active { transition: opacity 0.16s ease, transform 0.16s ease; transform-origin: right bottom; }
.popup-menu-enter-from,
.popup-menu-leave-to { opacity: 0; transform: translateY(6px) scale(0.96); }

@media (max-width: 780px) {
  .volume-slider { display: none; }
  .controls-left,
  .controls-right { gap: 3px; }
  .speed-trigger { min-width: 56px; padding: 0 5px; }
}

@media (max-width: 680px) {
  .time-display { font-size: 10px; }
  .controls-row { gap: 5px; }
  .ctrl-btn { width: 30px; }
  .ab-loop-btn { min-width: 34px; padding: 0 4px; }
}
</style>

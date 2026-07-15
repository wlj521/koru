<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'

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
}>()

const emit = defineEmits<{
  togglePlay: []
  seek: [time: number]
  setVolume: [volume: number]
  setPlaybackRate: [rate: number]
  toggleMute: []
  toggleFullscreen: []
  togglePiP: []
  toggleShortcuts: []
  screenshot: []
  'seek-start': []
  'seek-end': []
  'speed-menu-change': [open: boolean]
}>()

const speedOptions = [2.0, 1.5, 1.25, 1.0, 0.75, 0.5]
const isSeeking = ref(false)
const showSpeedMenu = ref(false)

const formattedCurrentTime = computed(() => formatTime(props.currentTime))
const formattedDuration = computed(() => formatTime(props.duration))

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
  const val = parseFloat((e.target as HTMLInputElement).value)
  emit('setVolume', val)
}

function setSpeedMenu(open: boolean) {
  if (showSpeedMenu.value === open) return
  showSpeedMenu.value = open
  emit('speed-menu-change', open)
}

function toggleSpeedMenu() {
  setSpeedMenu(!showSpeedMenu.value)
}

function selectSpeed(rate: number) {
  emit('setPlaybackRate', rate)
  setSpeedMenu(false)
}

function closeSpeedMenu() {
  setSpeedMenu(false)
}

onMounted(() => {
  document.addEventListener('click', closeSpeedMenu)
})

onBeforeUnmount(() => {
  document.removeEventListener('click', closeSpeedMenu)
})
</script>

<template>
  <div class="controls-bar" @dblclick.stop>
    <!-- Progress bar -->
    <div
      class="progress-bar"
      @click="onProgressClick"
      @mousedown="onProgressDrag"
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
        <button class="ctrl-btn" :title="isPlaying ? '暂停 (Space)' : '播放 (Space)'" @click="emit('togglePlay')">
          <svg v-if="!isPlaying" width="18" height="18" viewBox="0 0 24 24" fill="currentColor">
            <path d="M8 5v14l11-7z"/>
          </svg>
          <svg v-else width="18" height="18" viewBox="0 0 24 24" fill="currentColor">
            <path d="M6 4h4v16H6zM14 4h4v16h-4z"/>
          </svg>
        </button>

        <!-- Time display -->
        <span class="time-display">
          {{ formattedCurrentTime }} / {{ formattedDuration }}
        </span>
      </div>

      <div class="controls-right">
        <!-- Volume -->
        <button class="ctrl-btn" :title="isMuted ? '取消静音 (M)' : '静音 (M)'" @click="emit('toggleMute')">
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
          :value="isMuted ? 0 : volume"
          @input="onVolumeInput"
          title="音量"
        />

        <!-- Speed -->
        <div class="speed-control">
          <button
            class="speed-trigger"
            type="button"
            aria-haspopup="menu"
            :aria-expanded="showSpeedMenu"
            title="播放速度"
            @click.stop="toggleSpeedMenu"
          >
            <span>{{ playbackRate }}x</span>
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" :class="{ expanded: showSpeedMenu }">
              <polyline points="6 15 12 9 18 15" />
            </svg>
          </button>

          <Transition name="speed-menu">
            <div v-if="showSpeedMenu" class="speed-menu" role="menu" @click.stop>
              <div class="speed-menu-title">播放速度</div>
              <div class="speed-options">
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
            </div>
          </Transition>
        </div>

        <!-- Keyboard shortcuts -->
        <button
          class="ctrl-btn"
          :class="{ 'active-btn': shortcutsVisible }"
          title="查看快捷键"
          aria-label="查看快捷键"
          @click="emit('toggleShortcuts')"
        >
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
            <rect x="3" y="6" width="18" height="12" rx="2" />
            <path d="M7 10h.01M10 10h.01M13 10h.01M16 10h.01M7 14h10" />
          </svg>
        </button>

        <!-- Screenshot -->
        <button class="ctrl-btn" title="截图 (C)" @click="emit('screenshot')">
          <svg width="18" height="18" viewBox="0 0 24 24" fill="currentColor">
            <path d="M21 19V5c0-1.1-.9-2-2-2H5c-1.1 0-2 .9-2 2v14c0 1.1.9 2 2 2h14c1.1 0 2-.9 2-2zM8.5 13.5l2.5 3.01L14.5 12l4.5 6H5l3.5-4.5z"/>
          </svg>
        </button>

        <!-- Picture-in-Picture -->
        <button
          class="ctrl-btn"
          :class="{ 'active-btn': isPiP }"
          title="画中画"
          @click="emit('togglePiP')"
        >
          <svg width="18" height="18" viewBox="0 0 24 24" fill="currentColor">
            <rect x="2" y="3" width="20" height="14" rx="2" stroke="currentColor" fill="none" stroke-width="2" />
            <rect x="11" y="11" width="10" height="7" rx="1" fill="currentColor" opacity="0.8" />
          </svg>
        </button>

        <!-- Fullscreen -->
        <button
          class="ctrl-btn"
          :title="isFullscreen ? '退出全屏 (F)' : '全屏 (F)'"
          @click="emit('toggleFullscreen')"
        >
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
</template>

<style scoped>
.controls-bar {
  position: absolute;
  bottom: 0;
  left: 0;
  right: 0;
  background: linear-gradient(transparent, rgba(0, 0, 0, 0.85));
  padding: 24px 12px 8px;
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

/* ── Active button ── */
.active-btn {
  background: rgba(255, 255, 255, 0.15);
  color: #7c5cff;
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

/* ── Speed selector ── */
.speed-control {
  position: relative;
  flex-shrink: 0;
}

.speed-trigger {
  height: 32px;
  min-width: 64px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 4px;
  padding: 0 8px;
  border: none;
  border-radius: 6px;
  color: #e0e0e0;
  background: transparent;
  cursor: pointer;
  font-size: 12px;
  font-weight: 600;
  font-variant-numeric: tabular-nums;
  transition: background 0.15s ease, color 0.15s ease;
}

.speed-trigger:hover,
.speed-trigger[aria-expanded="true"] {
  color: #fff;
  background: rgba(255, 255, 255, 0.12);
}

.speed-trigger svg {
  width: 12px;
  height: 12px;
  transition: transform 0.2s ease;
}

.speed-trigger svg.expanded {
  transform: rotate(180deg);
}

.speed-menu {
  position: absolute;
  right: 0;
  bottom: calc(100% + 10px);
  width: 84px;
  max-width: calc(100vw - 24px);
  padding: 8px 6px;
  border: 1px solid rgba(255, 255, 255, 0.14);
  border-radius: 12px;
  color: #f5f5f5;
  background: rgba(20, 20, 28, 0.96);
  box-shadow: 0 14px 38px rgba(0, 0, 0, 0.45), inset 0 1px rgba(255, 255, 255, 0.06);
  backdrop-filter: blur(18px);
  z-index: 30;
}

.speed-menu::after {
  content: '';
  position: absolute;
  right: 22px;
  bottom: -5px;
  width: 10px;
  height: 10px;
  border-right: 1px solid rgba(255, 255, 255, 0.14);
  border-bottom: 1px solid rgba(255, 255, 255, 0.14);
  background: rgba(20, 20, 28, 0.96);
  transform: rotate(45deg);
}

.speed-menu-title {
  margin: 2px 10px 6px;
  color: rgba(255, 255, 255, 0.55);
  font-size: 11px;
  font-weight: 600;
  letter-spacing: 0.04em;
}

.speed-options {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.speed-option {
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
  transition: background 0.15s ease, color 0.15s ease;
}

.speed-option:hover {
  color: #fff;
  background: rgba(255, 255, 255, 0.09);
}

.speed-option.active {
  color: #22d3a6;
  background: rgba(34, 211, 166, 0.12);
  font-weight: 600;
}

.speed-menu-enter-active,
.speed-menu-leave-active {
  transition: opacity 0.16s ease, transform 0.16s ease;
  transform-origin: right bottom;
}

.speed-menu-enter-from,
.speed-menu-leave-to {
  opacity: 0;
  transform: translateY(6px) scale(0.96);
}
</style>

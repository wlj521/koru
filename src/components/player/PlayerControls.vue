<script setup lang="ts">
import { computed, ref } from 'vue'
import { usePlayerStore } from '../../stores/player'
const store = usePlayerStore()

const volumeActive = ref(false)

const playModeTitle = computed(() => {
  switch (store.repeatMode) {
    case 'one': return '单曲循环'
    case 'all': return '列表循环'
    case 'shuffle': return '随机播放'
    default: return '顺序播放'
  }
})

const volumePercent = computed(() => Math.round(Math.max(0, Math.min(1, store.volume)) * 100))

function volumeFromClientY(rail: HTMLElement, clientY: number) {
  const rect = rail.getBoundingClientRect()
  if (rect.height <= 0) return 0
  const ratio = 1 - (clientY - rect.top) / rect.height
  return Math.max(0, Math.min(1, ratio))
}

function onVolumeRailPointer(e: MouseEvent | TouchEvent, rail: HTMLElement) {
  const clientY = 'touches' in e ? e.touches[0]?.clientY : e.clientY
  if (clientY == null) return
  store.setVolume(volumeFromClientY(rail, clientY))
}

function onVolumeDragStart(e: MouseEvent | TouchEvent) {
  const rail = e.currentTarget as HTMLElement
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

function toggleMute() {
  store.setVolume(store.volume > 0 ? 0 : 0.75)
}
</script>

<template>
  <div class="controls">
    <div class="controls-group">
      <button class="nav-btn" @click="store.prevTrack()" title="上一首">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M19 20L9 12l10-8v16zM5 19V5"/></svg>
      </button>
      <button class="play-btn" @click="store.togglePlay()" :title="store.isPlaying ? '暂停' : '播放'">
        <svg v-if="!store.isPlaying" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"><polygon points="6 3 20 12 6 21 6 3"/></svg>
        <svg v-else viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"><rect x="6" y="4" width="4" height="16" rx="1"/><rect x="14" y="4" width="4" height="16" rx="1"/></svg>
      </button>
      <button class="nav-btn" @click="store.nextTrack()" title="下一首">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 4l10 8-10 8V4zM19 5v14"/></svg>
      </button>
      <button
        class="ctrl-btn"
        :class="{ active: store.repeatMode !== 'none' }"
        @click="store.cycleRepeat()"
        :title="playModeTitle"
      >
        <svg v-if="store.repeatMode === 'none'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="17 1 21 5 17 9"/><path d="M3 11V9a4 4 0 0 1 4-4h14"/><polyline points="7 23 3 19 7 15"/><path d="M21 13v2a4 4 0 0 1-4 4H3"/></svg>
        <svg v-else-if="store.repeatMode === 'all'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="17 1 21 5 17 9"/><path d="M3 11V9a4 4 0 0 1 4-4h14"/><polyline points="7 23 3 19 7 15"/><path d="M21 13v2a4 4 0 0 1-4 4H3"/></svg>
        <svg v-else-if="store.repeatMode === 'one'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="17 1 21 5 17 9"/><path d="M3 11V9a4 4 0 0 1 4-4h14"/><polyline points="7 23 3 19 7 15"/><path d="M21 13v2a4 4 0 0 1-4 4H3"/><text x="12" y="15" font-size="7" font-weight="bold" text-anchor="middle" fill="currentColor" stroke="none">1</text></svg>
        <svg v-else viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M2 18h1.4c1.3 0 2.5-.6 3.3-1.7l6.1-8.6c.7-1.1 2-1.7 3.3-1.7H22"/><path d="m18 2 4 4-4 4"/><path d="M2 6h1.9c1.5 0 2.9.9 3.6 2.2"/><path d="M22 18h-5.9c-1.3 0-2.6-.7-3.3-1.8l-.5-.8"/><path d="m18 14 4 4-4 4"/></svg>
      </button>
    </div>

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
      <button class="ctrl-btn vol-btn" @click="toggleMute" :title="store.volume > 0 ? '静音' : '恢复音量'">
        <svg v-if="store.volume === 0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><line x1="23" y1="9" x2="17" y2="15"/><line x1="17" y1="9" x2="23" y2="15"/></svg>
        <svg v-else-if="store.volume < 0.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><path d="M15.54 8.46a5 5 0 0 1 0 7.07"/></svg>
        <svg v-else viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><path d="M15.54 8.46a5 5 0 0 1 0 7.07"/><path d="M19.07 4.93a10 10 0 0 1 0 14.14"/></svg>
      </button>
    </div>
  </div>
</template>

<style scoped>
.controls {
  width: 100%; padding: 16px 0 20px;
  display: grid; grid-template-columns: 1fr auto 1fr; align-items: center;
}
.controls-group {
  grid-column: 2; display: flex; align-items: center; gap: 6px;
}
.volume-control {
  position: relative;
  grid-column: 3;
  justify-self: end;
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
  border: 1px solid var(--color-border-strong);
  border-radius: var(--radius-md, 11px);
  background: var(--color-dialog-bg, var(--color-panel-strong));
  box-shadow: var(--shadow-lg), inset 0 1px 0 var(--color-border);
  backdrop-filter: var(--glass-blur, blur(18px));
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
  background: var(--color-border-strong);
}
.volume-rail-fill {
  position: absolute;
  right: 0;
  bottom: 0;
  left: 0;
  border-radius: 999px;
  background: var(--color-primary-gradient);
}
.volume-rail-thumb {
  position: absolute;
  left: 50%;
  width: 12px;
  height: 12px;
  border-radius: 50%;
  background: var(--color-primary);
  border: 2px solid var(--color-primary-text, #fff);
  box-shadow: 0 1px 4px rgba(0, 0, 0, 0.2), 0 0 8px var(--color-primary-soft);
  transform: translate(-50%, 50%);
  pointer-events: none;
}
.ctrl-btn {
  width: 36px; height: 36px; border: none; background: transparent;
  color: var(--color-text-muted); border-radius: 50%; cursor: pointer;
  display: flex; align-items: center; justify-content: center;
  transition: all 0.2s ease;
  outline: none;
}
.ctrl-btn:hover { color: var(--color-text-secondary); background: var(--color-panel-hover); }
.ctrl-btn:active { transform: scale(0.92); }
.ctrl-btn.active { color: var(--color-primary); }
.ctrl-btn:focus,
.ctrl-btn:focus-visible { outline: none; box-shadow: none; }
.ctrl-btn svg { width: 16px; height: 16px; }
.nav-btn {
  width: 40px; height: 40px; border: none; background: transparent;
  color: var(--color-text-secondary); border-radius: 50%; cursor: pointer;
  display: flex; align-items: center; justify-content: center;
  transition: all 0.2s ease;
  outline: none;
}
.nav-btn:hover { color: var(--color-text); background: var(--color-panel-hover); }
.nav-btn:active { transform: scale(0.92); }
.nav-btn:focus,
.nav-btn:focus-visible { outline: none; box-shadow: none; }
.nav-btn svg { width: 18px; height: 18px; }
.play-btn {
  width: 52px; height: 52px; border: none;
  background: var(--color-primary-gradient); color: var(--color-primary-text);
  border-radius: 50%; cursor: pointer;
  display: flex; align-items: center; justify-content: center;
  transition: all 0.25s cubic-bezier(0.34, 1.56, 0.64, 1);
  box-shadow: 0 4px 16px var(--color-primary-soft), 0 1px 2px rgba(0,0,0,0.2);
  margin: 0 6px;
  outline: none;
}
.play-btn:hover { transform: scale(1.08); box-shadow: 0 6px 24px var(--color-primary-soft); }
.play-btn:active { transform: scale(0.95); }
.play-btn:focus,
.play-btn:focus-visible { outline: none; }
.play-btn svg { width: 22px; height: 22px; }
</style>

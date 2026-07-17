<script setup lang="ts">
import { usePlayerStore } from '../../stores/player'
const store = usePlayerStore()
</script>

<template>
  <div class="controls">
    <div class="controls-group">
      <button class="ctrl-btn" :class="{ active: store.shuffle }" @click="store.shuffle = !store.shuffle" title="随机播放">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M2 18h1.4c1.3 0 2.5-.6 3.3-1.7l6.1-8.6c.7-1.1 2-1.7 3.3-1.7H22"/><path d="m18 2 4 4-4 4"/><path d="M2 6h1.9c1.5 0 2.9.9 3.6 2.2"/><path d="M22 18h-5.9c-1.3 0-2.6-.7-3.3-1.8l-.5-.8"/><path d="m18 14 4 4-4 4"/></svg>
      </button>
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
      <button class="ctrl-btn" :class="{ active: store.repeatMode !== 'none' }" @click="store.cycleRepeat()" :title="store.repeatMode === 'none' ? '不循环' : store.repeatMode === 'all' ? '列表循环' : '单曲循环'">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="17 1 21 5 17 9"/><path d="M3 11V9a4 4 0 0 1 4-4h14"/><polyline points="7 23 3 19 7 15"/><path d="M21 13v2a4 4 0 0 1-4 4H3"/><text v-if="store.repeatMode === 'one'" x="12" y="15" font-size="7" font-weight="bold" text-anchor="middle" fill="currentColor" stroke="none">1</text></svg>
      </button>
    </div>
    <button class="ctrl-btn vol-btn" @click="store.setVolume(store.volume > 0 ? 0 : 0.75)" :title="store.volume > 0 ? '静音' : '恢复音量'">
      <svg v-if="store.volume === 0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><line x1="23" y1="9" x2="17" y2="15"/><line x1="17" y1="9" x2="23" y2="15"/></svg>
      <svg v-else viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><path d="M15.54 8.46a5 5 0 0 1 0 7.07"/><path d="M19.07 4.93a10 10 0 0 1 0 14.14"/></svg>
    </button>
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
.vol-btn { grid-column: 3; justify-self: end; }
.ctrl-btn {
  width: 36px; height: 36px; border: none; background: transparent;
  color: var(--color-text-muted); border-radius: 50%; cursor: pointer;
  display: flex; align-items: center; justify-content: center;
  transition: all 0.2s ease;
}
.ctrl-btn:hover { color: var(--color-text-secondary); background: var(--color-panel-hover); }
.ctrl-btn:active { transform: scale(0.92); }
.ctrl-btn.active { color: var(--color-primary); }
.ctrl-btn svg { width: 16px; height: 16px; }
.nav-btn {
  width: 40px; height: 40px; border: none; background: transparent;
  color: var(--color-text-secondary); border-radius: 50%; cursor: pointer;
  display: flex; align-items: center; justify-content: center;
  transition: all 0.2s ease;
}
.nav-btn:hover { color: var(--color-text); background: var(--color-panel-hover); }
.nav-btn:active { transform: scale(0.92); }
.nav-btn svg { width: 18px; height: 18px; }
.play-btn {
  width: 52px; height: 52px; border: none;
  background: var(--color-primary-gradient); color: var(--color-primary-text);
  border-radius: 50%; cursor: pointer;
  display: flex; align-items: center; justify-content: center;
  transition: all 0.25s cubic-bezier(0.34, 1.56, 0.64, 1);
  box-shadow: 0 4px 16px var(--color-primary-soft), 0 1px 2px rgba(0,0,0,0.2);
  margin: 0 6px;
}
.play-btn:hover { transform: scale(1.08); box-shadow: 0 6px 24px var(--color-primary-soft); }
.play-btn:active { transform: scale(0.95); }
.play-btn svg { width: 22px; height: 22px; }
</style>

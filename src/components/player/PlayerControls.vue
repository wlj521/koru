<script setup lang="ts">
import { usePlayerStore } from '../../stores/player'

const store = usePlayerStore()
</script>

<template>
  <div class="controls glass">
    <button class="speed-badge" @click="store.cycleSpeed()" :title="'倍速: ' + store.playbackRate + 'x'">
      {{ store.playbackRate }}x
    </button>

    <div class="ctrl-group">
      <button class="ctrl-btn" :class="{ active: store.shuffle }" @click="store.shuffle = !store.shuffle" title="随机播放">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="16 3 21 3 21 8"/><line x1="4" y1="20" x2="21" y2="3"/><polyline points="21 16 21 21 16 21"/><line x1="15" y1="15" x2="21" y2="21"/><line x1="4" y1="4" x2="9" y2="9"/></svg>
      </button>
      <button class="ctrl-btn" @click="store.prevTrack()" title="上一首">
        <svg viewBox="0 0 24 24" fill="currentColor"><path d="M6 6h2v12H6zm3.5 6l8.5 6V6z"/></svg>
      </button>
      <button class="play-btn" @click="store.togglePlay()" :title="store.isPlaying ? '暂停' : '播放'">
        <svg v-if="!store.isPlaying" viewBox="0 0 24 24" fill="currentColor"><path d="M8 5v14l11-7z"/></svg>
        <svg v-else viewBox="0 0 24 24" fill="currentColor"><path d="M6 19h4V5H6v14zm8-14v14h4V5h-4z"/></svg>
      </button>
      <button class="ctrl-btn" @click="store.nextTrack()" title="下一首">
        <svg viewBox="0 0 24 24" fill="currentColor"><path d="M16 6h2v12h-2zM4 18l8.5-6L4 6z"/></svg>
      </button>
      <button class="ctrl-btn" :class="{ active: store.repeatMode !== 'none' }" @click="store.cycleRepeat()" :title="store.repeatMode === 'none' ? '不循环' : store.repeatMode === 'all' ? '列表循环' : '单曲循环'">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="17 1 21 5 17 9"/><path d="M3 11V9a4 4 0 0 1 4-4h14"/><polyline points="7 23 3 19 7 15"/><path d="M21 13v2a4 4 0 0 1-4 4H3"/></svg>
      </button>
    </div>

    <div class="volume-group">
      <button class="ctrl-btn" @click="store.setVolume(store.volume > 0 ? 0 : 0.75)" title="音量">
        <svg v-if="store.volume === 0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><line x1="23" y1="9" x2="17" y2="15"/><line x1="17" y1="9" x2="23" y2="15"/></svg>
        <svg v-else viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><path d="M19.07 4.93a10 10 0 0 1 0 14.14"/><path d="M15.54 8.46a5 5 0 0 1 0 7.07"/></svg>
      </button>
      <input type="range" class="volume-slider" min="0" max="100" :value="Math.round(store.volume * 100)" @input="store.setVolume(Number(($event.target as HTMLInputElement).value) / 100)">
    </div>
  </div>
</template>

<style scoped>
.controls {
  grid-column: 1 / -1; display: flex; align-items: center;
  justify-content: center; gap: 8px; padding: 12px 24px; position: relative;
}
.ctrl-group { display: flex; align-items: center; gap: 4px; }
.ctrl-btn {
  width: 34px; height: 34px; border: none; background: transparent;
  color: var(--text-secondary, #A1A5B0); border-radius: 8px; cursor: pointer;
  display: flex; align-items: center; justify-content: center; transition: all 0.12s ease;
}
.ctrl-btn:hover { color: var(--text, #F0F1F4); background: var(--panel-hover, rgba(30,32,40,0.85)); }
.ctrl-btn:active { transform: scale(0.93); }
.ctrl-btn.active { color: var(--primary, #60A5FA); }
.ctrl-btn svg { width: 17px; height: 17px; }
.play-btn {
  width: 42px; height: 42px; border: none;
  background: linear-gradient(135deg, #60A5FA, #34D399); color: #fff;
  border-radius: 50%; cursor: pointer; display: flex; align-items: center;
  justify-content: center; transition: all 0.15s ease;
  box-shadow: 0 0 20px rgba(96,165,250,0.25); margin: 0 4px;
}
.play-btn:hover { transform: scale(1.06); box-shadow: 0 0 28px rgba(96,165,250,0.35); }
.play-btn:active { transform: scale(0.95); }
.play-btn svg { width: 20px; height: 20px; }
.volume-group {
  position: absolute; right: 24px; display: flex; align-items: center; gap: 6px;
}
.volume-slider {
  width: 80px; height: 4px; -webkit-appearance: none; appearance: none;
  background: rgba(255,255,255,0.08); border-radius: 999px; outline: none;
}
.volume-slider::-webkit-slider-thumb {
  -webkit-appearance: none; width: 12px; height: 12px; border-radius: 50%;
  background: var(--primary, #60A5FA); cursor: pointer;
  box-shadow: 0 0 6px rgba(96,165,250,0.3);
}
.speed-badge {
  position: absolute; left: 24px; font-size: 10px;
  font-family: var(--font-mono, monospace); font-weight: 600;
  color: var(--text-muted, #5A5E6E); padding: 2px 8px;
  border: 1px solid var(--border-strong, rgba(255,255,255,0.12));
  border-radius: 4px; background: transparent; cursor: pointer; transition: all 0.12s ease;
}
.speed-badge:hover { color: var(--primary, #60A5FA); border-color: rgba(96,165,250,0.3); }
</style>

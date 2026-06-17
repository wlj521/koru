<script setup lang="ts">
import { usePlayerStore } from '../../stores/player'
const store = usePlayerStore()
</script>

<template>
  <div class="playlist">
    <div class="playlist-header">
      <span class="label">播放列表</span>
      <span class="count">{{ store.playlist.length }} 首</span>
    </div>
    <div class="playlist-items">
      <div v-for="(track, idx) in store.playlist" :key="track.id" class="track-item" :class="{ active: idx === store.currentIndex }" @click="store.currentIndex = idx; store.loadCurrentTrack()">
        <div class="idx">
          <span class="idx-text">{{ idx + 1 }}</span>
          <div class="play-bars" v-if="idx === store.currentIndex && store.isPlaying">
            <span></span><span></span><span></span>
          </div>
        </div>
        <div class="info">
          <div class="name">{{ track.file_name.replace(/\.[^.]+$/, '') }}</div>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.playlist {
  width: 240px; flex-shrink: 0;
  border-left: 1px solid var(--color-border);
  display: flex; flex-direction: column; overflow: hidden;
  background: var(--color-panel);
}
.playlist-header {
  padding: 14px 16px 10px;
  display: flex; align-items: center; justify-content: space-between;
}
.playlist-header .label {
  font-size: 13px; font-weight: 600; color: var(--color-text);
  font-family: var(--font-sans, 'DM Sans', sans-serif);
}
.playlist-header .count { font-size: 10px; color: var(--color-text-muted); }
.playlist-items { flex: 1; overflow-y: auto; padding: 0 6px 6px; scrollbar-width: thin; }
.playlist-items::-webkit-scrollbar { width: 4px; }
.playlist-items::-webkit-scrollbar-track { background: transparent; }
.playlist-items::-webkit-scrollbar-thumb { background: var(--color-border-strong); border-radius: 999px; }
.track-item {
  display: flex; align-items: center; gap: 10px;
  padding: 8px 12px; border-radius: 8px; cursor: pointer;
  transition: background 0.12s ease;
}
.track-item:hover { background: var(--color-panel-hover); }
.track-item.active { background: var(--color-primary-soft); }
.idx {
  width: 20px; text-align: center; flex-shrink: 0;
  font-size: 11px; font-family: var(--font-mono, monospace); color: var(--color-text-muted);
}
.track-item.active .idx { color: var(--color-primary); }
.info { flex: 1; min-width: 0; }
.name {
  font-size: 12px; color: var(--color-text);
  white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
}
.track-item.active .name { color: var(--color-primary); font-weight: 500; }
.play-bars { display: none; gap: 2px; align-items: flex-end; height: 12px; justify-content: center; }
.track-item.active .play-bars { display: flex; }
.track-item.active .idx-text { display: none; }
.play-bars span {
  width: 3px; background: var(--color-primary); border-radius: 1px;
  animation: bar 0.8s ease-in-out infinite alternate;
}
.play-bars span:nth-child(1) { height: 35%; animation-delay: 0s; }
.play-bars span:nth-child(2) { height: 65%; animation-delay: 0.2s; }
.play-bars span:nth-child(3) { height: 45%; animation-delay: 0.4s; }
@keyframes bar { to { height: 100%; } }
</style>

<script setup lang="ts">
import { usePlayerStore } from '../../stores/player'

const store = usePlayerStore()
</script>

<template>
  <div class="playlist glass">
    <div class="playlist-header">
      <span class="label">播放列表</span>
      <span class="count">{{ store.playlist.length }} 首</span>
    </div>
    <div class="playlist-items">
      <div v-for="(track, idx) in store.playlist" :key="track.id" class="playlist-item" :class="{ active: idx === store.currentIndex }" @click="store.currentIndex = idx; store.loadCurrentTrack()">
        <div class="idx">
          <span class="idx-text">{{ idx + 1 }}</span>
          <div class="playing-indicator" v-if="idx === store.currentIndex && store.isPlaying">
            <span></span><span></span><span></span>
          </div>
        </div>
        <div class="meta">
          <div class="name">{{ track.file_name.replace(/\.[^.]+$/, '') }}</div>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.playlist {
  grid-row: 1; grid-column: 2; display: flex; flex-direction: column; overflow: hidden;
}
.playlist-header {
  padding: 14px 14px 10px; border-bottom: 1px solid var(--border, rgba(255,255,255,0.06));
  display: flex; align-items: center; justify-content: space-between; flex-shrink: 0;
}
.playlist-header .label {
  font-size: 10px; font-weight: 600; letter-spacing: 0.08em;
  text-transform: uppercase; color: var(--primary, #60A5FA);
  font-family: var(--font-mono, monospace);
}
.playlist-header .count { font-size: 10px; color: var(--text-muted, #5A5E6E); }
.playlist-items { flex: 1; overflow-y: auto; padding: 4px; }
.playlist-items::-webkit-scrollbar { width: 4px; }
.playlist-items::-webkit-scrollbar-track { background: transparent; }
.playlist-items::-webkit-scrollbar-thumb { background: rgba(255,255,255,0.08); border-radius: 999px; }
.playlist-item {
  display: flex; align-items: center; gap: 8px; padding: 7px 10px;
  border-radius: 8px; cursor: pointer; transition: background 0.12s ease;
}
.playlist-item:hover { background: var(--panel-hover, rgba(30,32,40,0.85)); }
.playlist-item.active { background: rgba(96,165,250,0.08); }
.idx {
  width: 20px; font-size: 11px; font-family: var(--font-mono, monospace);
  color: var(--text-muted, #5A5E6E); text-align: center; flex-shrink: 0;
}
.playlist-item.active .idx { color: var(--primary, #60A5FA); }
.playing-indicator {
  display: flex; gap: 2px; align-items: flex-end; height: 12px; justify-content: center;
}
.playing-indicator span {
  width: 3px; background: var(--primary, #60A5FA); border-radius: 1px;
  animation: bar 0.8s ease-in-out infinite alternate;
}
.playing-indicator span:nth-child(1) { height: 40%; animation-delay: 0s; }
.playing-indicator span:nth-child(2) { height: 70%; animation-delay: 0.2s; }
.playing-indicator span:nth-child(3) { height: 50%; animation-delay: 0.4s; }
.idx-text { display: inline; }
.playlist-item.active .idx-text { display: none; }
.playlist-item.active .playing-indicator { display: flex; }
@keyframes bar { to { height: 100%; } }
.meta { flex: 1; min-width: 0; }
.name {
  font-size: 12px; color: var(--text, #F0F1F4);
  white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
}
.playlist-item.active .name { color: var(--primary, #60A5FA); }
</style>

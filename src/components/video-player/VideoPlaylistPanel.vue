<script setup lang="ts">
import { computed } from 'vue'
interface PlaylistItem {
  id: string
  file_name: string
  file_path: string
  source: string
  created_at: string
  origin: 'download' | 'local'
}

defineProps<{
  items: PlaylistItem[]
  currentIndex: number
  isPlaying: boolean
  autoPlayNext: boolean
}>()

const emit = defineEmits<{
  select: [index: number]
  remove: [index: number]
  addFiles: []
  addFolder: []
  toggleAutoPlayNext: []
  close: []
}>()
</script>

<template>
  <aside class="playlist-panel" @click.stop @dblclick.stop>
    <div class="panel-header">
      <div>
        <div class="panel-title">播放列表</div>
        <div class="panel-count">{{ items.length }} 个视频</div>
      </div>
      <div class="header-actions">
        <button class="icon-btn" type="button" title="添加视频文件" @click="emit('addFiles')">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
            <path d="M12 5v14M5 12h14" />
          </svg>
        </button>
        <button class="icon-btn" type="button" title="添加文件夹" @click="emit('addFolder')">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
            <path d="M3 7.5h6l2 2h10v8.5a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7.5Z" />
            <path d="M3 7.5V6a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v1.5" />
          </svg>
        </button>
        <button class="icon-btn" type="button" title="关闭播放列表" @click="emit('close')">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round">
            <path d="M6 6l12 12M18 6 6 18" />
          </svg>
        </button>
      </div>
    </div>

    <button class="auto-next" type="button" @click="emit('toggleAutoPlayNext')">
      <span>播放结束后自动播放下一个</span>
      <span class="switch" :class="{ enabled: autoPlayNext }"><span /></span>
    </button>

    <div v-if="items.length" class="playlist-items">
      <div
        v-for="(item, index) in items"
        :key="item.id"
        class="playlist-item"
        :class="{ active: index === currentIndex }"
        role="button"
        tabindex="0"
        :title="item.file_path"
        @click="emit('select', index)"
        @keydown.enter.prevent="emit('select', index)"
      >
        <span class="item-index">
          <span v-if="index !== currentIndex || !isPlaying">{{ index + 1 }}</span>
          <span v-else class="playing-bars"><i /><i /><i /></span>
        </span>
        <span class="item-main">
          <span class="item-name">{{ item.file_name.replace(/\.[^.]+$/, '') }}</span>
          <span class="item-meta">{{ item.origin === 'download' ? '已下载' : '本地文件' }}</span>
        </span>
        <button
          class="remove-btn"
          type="button"
          title="从播放列表移除"
          @click.stop="emit('remove', index)"
        >
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round">
            <path d="M7 7l10 10M17 7 7 17" />
          </svg>
        </button>
      </div>
    </div>

    <div v-else class="empty-state">
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
        <rect x="3" y="5" width="18" height="14" rx="2" />
        <path d="m10 9 5 3-5 3V9Z" />
      </svg>
      <span>没有可播放的视频</span>
      <button type="button" @click="emit('addFiles')">添加视频</button>
    </div>
  </aside>
</template>

<style scoped>
.playlist-panel {
  position: absolute;
  top: 14px;
  right: 14px;
  bottom: 76px;
  width: 286px;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  border: 1px solid rgba(255, 255, 255, 0.14);
  border-radius: 12px;
  color: #e5e7eb;
  background: rgba(18, 18, 25, 0.94);
  box-shadow: 0 16px 42px rgba(0, 0, 0, 0.42);
  backdrop-filter: blur(18px);
  z-index: 18;
}

.panel-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 12px 10px 9px 14px;
  border-bottom: 1px solid rgba(255, 255, 255, 0.08);
}

.panel-title {
  color: #fff;
  font-size: 13px;
  font-weight: 600;
}

.panel-count {
  margin-top: 2px;
  color: rgba(255, 255, 255, 0.45);
  font-size: 10px;
}

.header-actions {
  display: flex;
  gap: 2px;
}

.icon-btn {
  width: 28px;
  height: 28px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  padding: 0;
  border: none;
  border-radius: 6px;
  color: rgba(255, 255, 255, 0.64);
  background: transparent;
  cursor: pointer;
}

.icon-btn:hover {
  color: #fff;
  background: rgba(255, 255, 255, 0.1);
}

.icon-btn svg {
  width: 15px;
  height: 15px;
}

.auto-next {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin: 8px 10px 6px;
  padding: 7px 8px;
  border: none;
  border-radius: 7px;
  color: rgba(255, 255, 255, 0.64);
  background: rgba(255, 255, 255, 0.045);
  cursor: pointer;
  font-size: 10px;
}

.switch {
  width: 26px;
  height: 14px;
  padding: 2px;
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.18);
  transition: background 0.15s ease;
}

.switch span {
  display: block;
  width: 10px;
  height: 10px;
  border-radius: 50%;
  background: #d1d5db;
  transition: transform 0.15s ease;
}

.switch.enabled {
  background: rgba(34, 211, 166, 0.55);
}

.switch.enabled span {
  background: #fff;
  transform: translateX(12px);
}

.playlist-items {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 2px 7px 8px;
  scrollbar-width: thin;
  scrollbar-color: rgba(255, 255, 255, 0.18) transparent;
}

.playlist-item {
  width: 100%;
  min-height: 48px;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 6px;
  border: none;
  border-radius: 8px;
  color: rgba(255, 255, 255, 0.72);
  background: transparent;
  cursor: pointer;
  text-align: left;
}

.playlist-item:hover {
  background: rgba(255, 255, 255, 0.07);
}

.playlist-item.active {
  color: #fff;
  background: rgba(34, 211, 166, 0.12);
}

.item-index {
  width: 22px;
  flex-shrink: 0;
  color: rgba(255, 255, 255, 0.42);
  font-family: monospace;
  font-size: 10px;
  text-align: center;
}

.playlist-item.active .item-index {
  color: #22d3a6;
}

.item-main {
  min-width: 0;
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 3px;
}

.item-name {
  overflow: hidden;
  color: inherit;
  font-size: 11px;
  font-weight: 500;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.item-meta {
  color: rgba(255, 255, 255, 0.36);
  font-size: 9px;
}

.remove-btn {
  width: 24px;
  height: 24px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  padding: 0;
  border: none;
  border-radius: 5px;
  color: transparent;
  background: transparent;
  cursor: pointer;
}

.playlist-item:hover .remove-btn,
.remove-btn:focus-visible {
  color: rgba(255, 255, 255, 0.45);
}

.remove-btn:hover {
  color: #fff;
  background: rgba(255, 255, 255, 0.1);
}

.remove-btn svg {
  width: 13px;
  height: 13px;
}

.playing-bars {
  height: 12px;
  display: inline-flex;
  align-items: flex-end;
  gap: 2px;
}

.playing-bars i {
  width: 2px;
  height: 45%;
  border-radius: 1px;
  background: #22d3a6;
  animation: playing 0.7s ease-in-out infinite alternate;
}

.playing-bars i:nth-child(2) { height: 85%; animation-delay: 0.15s; }
.playing-bars i:nth-child(3) { height: 60%; animation-delay: 0.3s; }

@keyframes playing {
  to { height: 100%; }
}

.empty-state {
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 9px;
  color: rgba(255, 255, 255, 0.4);
  font-size: 11px;
}

.empty-state svg {
  width: 34px;
  height: 34px;
}

.empty-state button {
  padding: 5px 10px;
  border: 1px solid rgba(255, 255, 255, 0.14);
  border-radius: 6px;
  color: rgba(255, 255, 255, 0.76);
  background: rgba(255, 255, 255, 0.08);
  cursor: pointer;
  font-size: 10px;
}
</style>

<script setup lang="ts">
defineProps<{
  title: string
  alwaysOnTop: boolean
  isMaximized: boolean
}>()

const emit = defineEmits<{
  toggleAlwaysOnTop: []
  minimize: []
  toggleMaximize: []
  close: []
}>()
</script>

<template>
  <header class="video-titlebar" data-tauri-drag-region @dblclick.stop="emit('toggleMaximize')">
    <div class="window-title" data-tauri-drag-region :title="title">{{ title }}</div>
    <div class="window-actions" @dblclick.stop>
      <button
        class="window-btn pin-btn"
        :class="{ active: alwaysOnTop }"
        type="button"
        :title="alwaysOnTop ? '取消置顶' : '窗口置顶'"
        :aria-pressed="alwaysOnTop"
        @click="emit('toggleAlwaysOnTop')"
      >
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
          <path d="M9 3h6l-1 5 3 3v2H7v-2l3-3-1-5Z" />
          <path d="M12 13v8" />
        </svg>
      </button>
      <span class="action-divider" />
      <button class="window-btn" type="button" title="最小化" @click="emit('minimize')">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round">
          <path d="M6 12h12" />
        </svg>
      </button>
      <button class="window-btn" type="button" :title="isMaximized ? '还原' : '最大化'" @click="emit('toggleMaximize')">
        <svg v-if="!isMaximized" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.4">
          <rect x="6.5" y="6.5" width="11" height="11" />
        </svg>
        <svg v-else viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.4">
          <path d="M9 8V6.5h8.5V15H16" />
          <rect x="6.5" y="9" width="8.5" height="8.5" />
        </svg>
      </button>
      <button class="window-btn close-btn" type="button" title="关闭" @click="emit('close')">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round">
          <path d="M7 7l10 10M17 7 7 17" />
        </svg>
      </button>
    </div>
  </header>
</template>

<style scoped>
.video-titlebar {
  position: absolute;
  top: 0;
  right: 0;
  left: 0;
  height: 36px;
  display: flex;
  align-items: stretch;
  justify-content: space-between;
  color: rgba(255, 255, 255, 0.78);
  background: linear-gradient(180deg, rgba(12, 12, 16, 0.9), rgba(12, 12, 16, 0.5));
  user-select: none;
  z-index: 50;
}

.window-title {
  min-width: 0;
  flex: 1;
  display: flex;
  align-items: center;
  padding-left: 13px;
  overflow: hidden;
  font-size: 11px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.window-actions {
  height: 36px;
  display: flex;
  align-items: stretch;
  flex-shrink: 0;
}

.window-btn {
  width: 44px;
  height: 36px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  padding: 0;
  border: none;
  color: rgba(203, 213, 225, 0.7);
  background: transparent;
  cursor: pointer;
}

.window-btn:hover {
  color: #e2e8f0;
  background: rgba(255, 255, 255, 0.08);
}

.window-btn svg {
  width: 15px;
  height: 15px;
  pointer-events: none;
}

.pin-btn {
  width: 38px;
}

.pin-btn svg {
  width: 16px;
  height: 16px;
  transition: transform 0.16s ease;
}

.pin-btn.active {
  color: #22d3a6;
  background: rgba(34, 211, 166, 0.13);
}

.pin-btn.active svg {
  transform: rotate(35deg);
}

.action-divider {
  width: 1px;
  height: 16px;
  align-self: center;
  margin-right: 2px;
  background: rgba(255, 255, 255, 0.1);
}

.close-btn:hover {
  color: #fff;
  background: #e81123;
}
</style>

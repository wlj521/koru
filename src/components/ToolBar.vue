<script setup lang="ts">
import { ref } from 'vue'
import AddDownloadDialog from './AddDownloadDialog.vue'
import OptionsDialog from './OptionsDialog.vue'

const showAddDialog = ref(false)
const showOptionsDialog = ref(false)
</script>

<template>
  <div class="toolbar">
    <div class="toolbar-group">
      <button class="toolbar-btn primary" @click="showAddDialog = true">
        <svg class="toolbar-btn-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <circle cx="12" cy="12" r="10"/><line x1="12" y1="8" x2="12" y2="16"/><line x1="8" y1="12" x2="16" y2="12"/>
        </svg>
        <span class="toolbar-btn-label">新建任务</span>
      </button>
      <button class="toolbar-btn">
        <svg class="toolbar-btn-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <polygon points="5,3 19,12 5,21"/>
        </svg>
        <span class="toolbar-btn-label">继续</span>
      </button>
      <button class="toolbar-btn">
        <svg class="toolbar-btn-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <rect x="6" y="4" width="4" height="16"/><rect x="14" y="4" width="4" height="16"/>
        </svg>
        <span class="toolbar-btn-label">停止</span>
      </button>
      <button class="toolbar-btn">
        <svg class="toolbar-btn-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <rect x="3" y="3" width="7" height="7"/><rect x="14" y="3" width="7" height="7"/>
          <rect x="3" y="14" width="7" height="7"/><rect x="14" y="14" width="7" height="7"/>
        </svg>
        <span class="toolbar-btn-label">全部停止</span>
      </button>
    </div>
    <div class="toolbar-sep"></div>
    <div class="toolbar-group">
      <button class="toolbar-btn">
        <svg class="toolbar-btn-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <polyline points="3,6 5,6 21,6"/><path d="M19,6v14a2,2,0,0,1-2,2H7a2,2,0,0,1-2-2V6m3,0V4a2,2,0,0,1,2-2h4a2,2,0,0,1,2,2v2"/>
        </svg>
        <span class="toolbar-btn-label">删除任务</span>
      </button>
      <button class="toolbar-btn">
        <svg class="toolbar-btn-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <polyline points="3,6 5,6 21,6"/><path d="M19,6v14a2,2,0,0,1-2,2H7a2,2,0,0,1-2-2V6m3,0V4a2,2,0,0,1,2-2h4a2,2,0,0,1,2,2v2"/>
          <line x1="10" y1="11" x2="10" y2="17"/><line x1="14" y1="11" x2="14" y2="17"/>
        </svg>
        <span class="toolbar-btn-label">全部删除</span>
      </button>
    </div>
    <div class="toolbar-sep"></div>
    <div class="toolbar-group">
      <button class="toolbar-btn" @click="showOptionsDialog = true">
        <svg class="toolbar-btn-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <circle cx="12" cy="12" r="3"/><path d="M19.4,15a1.65,1.65,0,0,0,.33,1.82l.06.06a2,2,0,1,1-2.83,2.83l-.06-.06a1.65,1.65,0,0,0-1.82-.33,1.65,1.65,0,0,0-1,1.51V21a2,2,0,0,1-4,0v-.09A1.65,1.65,0,0,0,9,19.4a1.65,1.65,0,0,0-1.82.33l-.06.06a2,2,0,1,1-2.83-2.83l.06-.06A1.65,1.65,0,0,0,4.68,15a1.65,1.65,0,0,0-1.51-1H3a2,2,0,0,1,0-4h.09A1.65,1.65,0,0,0,4.6,9a1.65,1.65,0,0,0-.33-1.82l-.06-.06a2,2,0,1,1,2.83-2.83l.06.06A1.65,1.65,0,0,0,9,4.68a1.65,1.65,0,0,0,1-1.51V3a2,2,0,0,1,4,0v.09a1.65,1.65,0,0,0,1,1.51,1.65,1.65,0,0,0,1.82-.33l.06-.06a2,2,0,1,1,2.83,2.83l-.06.06A1.65,1.65,0,0,0,19.4,9a1.65,1.65,0,0,0,1.51,1H21a2,2,0,0,1,0,4h-.09a1.65,1.65,0,0,0-1.51,1z"/>
        </svg>
        <span class="toolbar-btn-label">选项</span>
      </button>
    </div>
    <AddDownloadDialog v-if="showAddDialog" @close="showAddDialog = false" />
    <OptionsDialog v-if="showOptionsDialog" @close="showOptionsDialog = false" />
  </div>
</template>

<style scoped>
.toolbar {
  height: 100%;
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 var(--spacing-4);
  gap: var(--spacing-1);
}
.toolbar-group {
  display: flex;
  align-items: center;
  gap: 2px;
}
.toolbar-sep {
  width: 1px;
  height: 28px;
  background: var(--color-border);
  margin: 0 var(--spacing-2);
}
.toolbar-btn {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  padding: 8px 14px;
  border: none;
  background: transparent;
  border-radius: var(--radius-sm);
  cursor: pointer;
  color: var(--color-text-secondary);
  gap: 4px;
  min-width: 52px;
  transition: all 0.2s ease;
}
.toolbar-btn:hover {
  background: rgba(255, 255, 255, 0.08);
  color: var(--color-text);
}
.toolbar-btn:active {
  background: rgba(255, 255, 255, 0.12);
}
.toolbar-btn.primary {
  background: linear-gradient(135deg, var(--color-primary), var(--color-primary-hover));
  color: white;
  box-shadow: 0 4px 16px var(--color-primary-glow);
}
.toolbar-btn.primary:hover {
  background: linear-gradient(135deg, var(--color-primary-hover), #ea580c);
  box-shadow: 0 6px 24px var(--color-primary-glow);
}
.toolbar-btn-icon {
  width: 18px;
  height: 18px;
}
.toolbar-btn-label {
  font-size: var(--font-size-xs);
  white-space: nowrap;
  line-height: 1;
  font-weight: 500;
}
</style>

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
      <button class="toolbar-btn" @click="showAddDialog = true">
        <svg class="toolbar-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <circle cx="12" cy="12" r="10"/><line x1="12" y1="8" x2="12" y2="16"/><line x1="8" y1="12" x2="16" y2="12"/>
        </svg>
        <span class="toolbar-label">新建任务</span>
      </button>
      <button class="toolbar-btn" title="继续">
        <svg class="toolbar-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <polygon points="5,3 19,12 5,21"/>
        </svg>
        <span class="toolbar-label">继续</span>
      </button>
      <button class="toolbar-btn" title="停止">
        <svg class="toolbar-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <rect x="6" y="6" width="12" height="12" rx="1"/>
        </svg>
        <span class="toolbar-label">停止</span>
      </button>
      <button class="toolbar-btn" title="全部停止">
        <svg class="toolbar-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <rect x="3" y="5" width="7" height="7" rx="1"/><rect x="14" y="5" width="7" height="7" rx="1"/>
          <rect x="3" y="12" width="7" height="7" rx="1"/><rect x="14" y="12" width="7" height="7" rx="1"/>
        </svg>
        <span class="toolbar-label">全部停止</span>
      </button>
    </div>
    <div class="toolbar-divider"></div>
    <div class="toolbar-group">
      <button class="toolbar-btn" title="删除任务">
        <svg class="toolbar-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <polyline points="3,6 5,6 21,6"/><path d="M19,6v14a2,2,0,0,1-2,2H7a2,2,0,0,1-2-2V6m3,0V4a2,2,0,0,1,2-2h4a2,2,0,0,1,2,2v2"/>
        </svg>
        <span class="toolbar-label">删除任务</span>
      </button>
      <button class="toolbar-btn" title="全部删除">
        <svg class="toolbar-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <polyline points="3,6 5,6 21,6"/><path d="M19,6v14a2,2,0,0,1-2,2H7a2,2,0,0,1-2-2V6m3,0V4a2,2,0,0,1,2-2h4a2,2,0,0,1,2,2v2"/>
          <line x1="9" y1="12" x2="15" y2="12"/><line x1="9" y1="16" x2="15" y2="16"/>
        </svg>
        <span class="toolbar-label">全部删除</span>
      </button>
    </div>
    <div class="toolbar-divider"></div>
    <div class="toolbar-group">
      <button class="toolbar-btn" @click="showOptionsDialog = true">
        <svg class="toolbar-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <circle cx="12" cy="12" r="3"/><path d="M19.4,15a1.65,1.65,0,0,0,.33,1.82l.06.06a2,2,0,1,1-2.83,2.83l-.06-.06a1.65,1.65,0,0,0-1.82-.33,1.65,1.65,0,0,0-1,1.51V21a2,2,0,0,1-4,0v-.09A1.65,1.65,0,0,0,9,19.4a1.65,1.65,0,0,0-1.82.33l-.06.06a2,2,0,1,1-2.83-2.83l.06-.06A1.65,1.65,0,0,0,4.68,15a1.65,1.65,0,0,0-1.51-1H3a2,2,0,0,1,0-4h.09A1.65,1.65,0,0,0,4.6,9a1.65,1.65,0,0,0-.33-1.82l-.06-.06a2,2,0,1,1,2.83-2.83l.06.06A1.65,1.65,0,0,0,9,4.68a1.65,1.65,0,0,0,1-1.51V3a2,2,0,0,1,4,0v.09a1.65,1.65,0,0,0,1,1.51,1.65,1.65,0,0,0,1.82-.33l.06-.06a2,2,0,1,1,2.83,2.83l-.06.06A1.65,1.65,0,0,0,19.4,9a1.65,1.65,0,0,0,1.51,1H21a2,2,0,0,1,0,4h-.09a1.65,1.65,0,0,0-1.51,1z"/>
        </svg>
        <span class="toolbar-label">选项</span>
      </button>
    </div>
    <AddDownloadDialog v-if="showAddDialog" @close="showAddDialog = false" />
    <OptionsDialog v-if="showOptionsDialog" @close="showOptionsDialog = false" />
  </div>
</template>

<style scoped>
.toolbar { height: 56px; background: #f8f8f8; border-bottom: 1px solid #d4d4d4; display: flex; align-items: center; padding: 0 8px; gap: 4px; }
.toolbar-group { display: flex; align-items: center; gap: 2px; }
.toolbar-divider { width: 1px; height: 32px; background: #d4d4d4; margin: 0 4px; }
.toolbar-btn { display: flex; flex-direction: column; align-items: center; justify-content: center; padding: 4px 10px; border: 1px solid transparent; background: transparent; border-radius: 4px; cursor: pointer; color: #333; gap: 2px; min-width: 56px; }
.toolbar-btn:hover { background: #e8e8e8; border-color: #d4d4d4; }
.toolbar-btn:active { background: #ddd; }
.toolbar-icon { width: 20px; height: 20px; }
.toolbar-label { font-size: 11px; color: #555; white-space: nowrap; }
</style>

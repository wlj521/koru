<script setup lang="ts">
import { ref } from 'vue'
import AddDownloadDialog from './AddDownloadDialog.vue'

const showAddDialog = ref(false)
</script>

<template>
  <div class="toolbar-left">
    <button class="tool-btn primary" @click="showAddDialog = true">
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
        <path d="M21,15v4a2,2,0,0,1-2,2H5a2,2,0,0,1-2-2V15"/>
        <polyline points="7,10 12,15 17,10"/>
        <line x1="12" y1="15" x2="12" y2="3"/>
      </svg>
      <span>新建任务</span>
    </button>
    <div class="toolbar-divider"></div>
    <button class="tool-btn">
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
        <polygon points="5,3 19,12 5,21"/>
      </svg>
      <span>继续</span>
    </button>
    <button class="tool-btn">
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
        <rect x="6" y="4" width="4" height="16"/><rect x="14" y="4" width="4" height="16"/>
      </svg>
      <span>停止</span>
    </button>
    <button class="tool-btn">
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
        <rect x="3" y="3" width="7" height="7"/><rect x="14" y="3" width="7" height="7"/>
        <rect x="3" y="14" width="7" height="7"/><rect x="14" y="14" width="7" height="7"/>
      </svg>
      <span>全部停止</span>
    </button>
    <div class="toolbar-divider"></div>
    <button class="tool-btn">
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
        <polyline points="3,6 5,6 21,6"/><path d="M19,6v14a2,2,0,0,1-2,2H7a2,2,0,0,1-2-2V6m3,0V4a2,2,0,0,1,2-2h4a2,2,0,0,1,2,2v2"/>
      </svg>
      <span>删除</span>
    </button>
  </div>
  <AddDownloadDialog v-if="showAddDialog" @close="showAddDialog = false" />
</template>

<style scoped>
.toolbar-left {
  display: flex;
  align-items: center;
  gap: 4px;
}
.tool-btn {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  padding: 8px 16px;
  border: none;
  background: transparent;
  border-radius: 10px;
  cursor: pointer;
  color: rgba(255, 255, 255, 0.6);
  font-size: 11px;
  font-weight: 500;
  gap: 4px;
  transition: all 0.2s ease;
}
.tool-btn:hover {
  background: rgba(255, 255, 255, 0.1);
  color: #ffffff;
}
.tool-btn svg {
  width: 20px;
  height: 20px;
}
.tool-btn.primary {
  background: linear-gradient(135deg, #ff8a3d, #f97316);
  color: white;
  box-shadow: 0 4px 16px rgba(255, 138, 61, 0.3);
}
.tool-btn.primary:hover {
  background: linear-gradient(135deg, #f97316, #ea580c);
  box-shadow: 0 6px 24px rgba(255, 138, 61, 0.4);
}
.toolbar-divider {
  width: 1px;
  height: 32px;
  background: rgba(255, 255, 255, 0.1);
  margin: 0 6px;
}
</style>

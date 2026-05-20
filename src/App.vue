<script setup lang="ts">
import { onMounted } from 'vue'
import { useDownloadStore } from './stores/download'
import ToolBar from './components/ToolBar.vue'
import CategoryTree from './components/CategoryTree.vue'
import DownloadTable from './components/DownloadTable.vue'
import StatusBar from './components/StatusBar.vue'

const store = useDownloadStore()
onMounted(() => { store.loadTasks() })
</script>

<template>
  <div class="orb orb-1"></div>
  <div class="orb orb-2"></div>
  <div class="orb orb-3"></div>

  <div class="title-bar" data-tauri-drag-region>
    <div class="title-bar-left">
      <div class="logo">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round">
          <path d="M21,15v4a2,2,0,0,1-2,2H5a2,2,0,0,1-2-2V15"/>
          <polyline points="7,10 12,15 17,10"/>
        </svg>
      </div>
      <span class="title-text">VideoTool</span>
    </div>
  </div>

  <div class="app">
    <div class="toolbar glass">
      <ToolBar />
    </div>

    <div class="main-area">
      <div class="sidebar glass">
        <CategoryTree />
      </div>

      <div class="content">
        <DownloadTable />
      </div>
    </div>

    <div class="status-bar glass">
      <StatusBar />
    </div>
  </div>
</template>

<style scoped>
.title-bar {
  height: 40px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 20px;
  position: relative;
  z-index: 10;
}
.title-bar-left {
  display: flex;
  align-items: center;
}
.logo {
  width: 20px;
  height: 20px;
  border-radius: 6px;
  background: linear-gradient(135deg, #ff8a3d, #8b5cf6);
  display: flex;
  align-items: center;
  justify-content: center;
  margin-right: 10px;
}
.logo svg {
  width: 12px;
  height: 12px;
  color: white;
}
.title-text {
  font-size: 13px;
  font-weight: 500;
  color: rgba(255, 255, 255, 0.7);
  letter-spacing: 0.3px;
}

.app {
  display: flex;
  flex-direction: column;
  height: calc(100vh - 40px);
  padding: 16px;
  gap: 16px;
  position: relative;
  z-index: 10;
}

.toolbar {
  height: 56px;
  border-radius: 16px;
}

.main-area {
  display: flex;
  flex: 1;
  gap: 16px;
  overflow: hidden;
}

.sidebar {
  width: 180px;
  border-radius: 16px;
}

.content {
  flex: 1;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.status-bar {
  height: 40px;
  border-radius: 12px;
}
</style>

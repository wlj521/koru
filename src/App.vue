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
  <div class="noise-overlay"></div>
  <div class="orb-1"></div>
  <div class="orb-2"></div>
  <div class="orb-3"></div>
  <div class="app-container">
    <div class="toolbar-wrapper glass">
      <ToolBar />
    </div>
    <div class="main-area">
      <div class="glass sidebar-wrapper">
        <CategoryTree />
      </div>
      <div class="glass content-wrapper">
        <DownloadTable />
      </div>
    </div>
    <div class="statusbar-wrapper glass">
      <StatusBar />
    </div>
  </div>
</template>

<style scoped>
.noise-overlay {
  position: fixed;
  inset: 0;
  z-index: 1;
  pointer-events: none;
  background-image: url("data:image/svg+xml,%3Csvg viewBox='0 0 256 256' xmlns='http://www.w3.org/2000/svg'%3E%3Cfilter id='noise'%3E%3CfeTurbulence type='fractalNoise' baseFrequency='0.9' numOctaves='4' stitchTiles='stitch'/%3E%3C/filter%3E%3Crect width='100%25' height='100%25' filter='url(%23noise)' opacity='0.04'/%3E%3C/svg%3E");
  background-size: 128px;
}
.app-container {
  height: 100vh;
  display: flex;
  flex-direction: column;
  padding: 12px;
  gap: 12px;
  position: relative;
  z-index: 10;
}
.statusbar-wrapper {
  height: var(--statusbar-height);
  border-radius: var(--radius-lg);
}
.toolbar-wrapper {
  height: var(--toolbar-height);
  border-radius: var(--radius-lg);
}
.sidebar-wrapper {
  border-radius: var(--radius-lg);
}
.content-wrapper {
  flex: 1;
  border-radius: var(--radius-lg);
  display: flex;
  flex-direction: column;
  overflow: hidden;
}
.main-area {
  flex: 1;
  display: flex;
  gap: 12px;
  overflow: hidden;
}
</style>

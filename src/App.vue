<script setup lang="ts">
import { onMounted } from 'vue'
import { useDownloadStore } from './stores/download'
import ToolBar from './components/ToolBar.vue'
import CategoryTree from './components/CategoryTree.vue'
import DownloadTable from './components/DownloadTable.vue'

const store = useDownloadStore()
onMounted(() => { store.loadTasks() })
</script>

<template>
  <div class="app-container">
    <ToolBar />
    <div class="main-area">
      <CategoryTree />
      <DownloadTable />
    </div>
  </div>
</template>

<style scoped>
.app-container {
  height: 100vh;
  display: flex;
  flex-direction: column;
  background: var(--color-bg);
}
.main-area {
  flex: 1;
  display: flex;
  overflow: hidden;
}
</style>

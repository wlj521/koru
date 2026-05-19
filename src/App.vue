<script setup lang="ts">
import { onMounted } from 'vue'
import { useDownloadStore } from './stores/download'
import ToolBar from './components/ToolBar.vue'
import CategoryTree from './components/CategoryTree.vue'
import DownloadTable from './components/DownloadTable.vue'
import DetailPanel from './components/DetailPanel.vue'
import StatusBar from './components/StatusBar.vue'
import AddDownloadDialog from './components/AddDownloadDialog.vue'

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
    <DetailPanel />
    <StatusBar />
    <AddDownloadDialog />
  </div>
</template>

<style scoped>
.app-container { height: 100vh; display: flex; flex-direction: column; }
.main-area { flex: 1; display: flex; overflow: hidden; }
</style>

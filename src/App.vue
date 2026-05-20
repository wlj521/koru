<script setup lang="ts">
import { onMounted } from 'vue'
import { useDownloadStore } from './stores/download'
import ToolBar from './components/ToolBar.vue'
import CategoryTree from './components/CategoryTree.vue'
import DownloadTable from './components/DownloadTable.vue'

const store = useDownloadStore()

onMounted(() => {
  store.loadTasks()
})
</script>

<template>
  <main class="app-shell">
    <section class="toolbar glass" aria-label="下载工具栏">
      <ToolBar />
    </section>

    <section class="main-area">
      <aside class="sidebar glass" aria-label="任务分类">
        <CategoryTree />
      </aside>

      <section class="content" aria-label="下载任务列表">
        <DownloadTable />
      </section>
    </section>
  </main>
</template>

<style scoped>
.app-shell {
  position: relative;
  z-index: 2;
  height: 100vh;
  min-width: 860px;
  display: flex;
  flex-direction: column;
  gap: 16px;
  padding: 16px 18px 18px;
}

.toolbar {
  min-height: var(--toolbar-height);
  border-radius: var(--radius-md);
  overflow: visible;
}

.main-area {
  min-height: 0;
  flex: 1;
  display: grid;
  grid-template-columns: var(--sidebar-width) minmax(540px, 1fr);
  gap: 22px;
}

.sidebar {
  min-height: 0;
  border-radius: var(--radius-md);
  overflow: hidden;
}

.content {
  min-height: 0;
  display: flex;
  overflow: hidden;
}

@media (max-width: 980px) {
  .app-shell {
    min-width: 760px;
  }

  .main-area {
    grid-template-columns: 190px minmax(520px, 1fr);
  }
}
</style>

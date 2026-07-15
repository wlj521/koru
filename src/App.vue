<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { useDownloadStore } from './stores/download'
import ToolBar from './components/ToolBar.vue'
import CategoryTree from './components/CategoryTree.vue'
import DownloadTable from './components/DownloadTable.vue'
import DetailPanel from './components/DetailPanel.vue'
import DownloadInfoWindow from './components/DownloadInfoWindow.vue'
import DownloadProgressWindow from './components/DownloadProgressWindow.vue'
import DownloadCompleteWindow from './components/DownloadCompleteWindow.vue'
import MediaToolDialog from './components/MediaToolDialog.vue'
import PlayerWindow from './components/player/PlayerWindow.vue'
import VideoPlayerWindow from './components/video-player/VideoPlayerWindow.vue'

const store = useDownloadStore()
const currentLabel = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
  ? getCurrentWindow().label
  : 'main'

const windowMode = computed(() => {
  if (currentLabel.startsWith('download-request-')) return 'request'
  if (currentLabel.startsWith('download-progress-')) return 'progress'
  if (currentLabel.startsWith('download-complete-')) return 'complete'
  if (currentLabel === 'player') return 'player'
  if (currentLabel === 'video-player') return 'video-player'
  return 'main'
})

onMounted(async () => {
  if (windowMode.value !== 'main') return
  await store.loadTasks()
  store.startAutoRefresh()
})

onBeforeUnmount(() => {
  if (windowMode.value !== 'main') return
  store.stopAutoRefresh()
})
</script>

<template>
  <DownloadInfoWindow v-if="windowMode === 'request'" />
  <DownloadProgressWindow v-else-if="windowMode === 'progress'" />
  <DownloadCompleteWindow v-else-if="windowMode === 'complete'" />
  <PlayerWindow v-else-if="windowMode === 'player'" />
  <VideoPlayerWindow v-else-if="windowMode === 'video-player'" />
  <template v-else>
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

      <aside class="details glass" aria-label="任务详情">
        <DetailPanel />
      </aside>
    </section>

    <MediaToolDialog />
  </main>
  </template>
</template>

<style scoped>
.app-shell {
  position: relative;
  z-index: 2;
  height: 100vh;
  min-width: 860px;
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 6px;
}

.toolbar {
  min-height: var(--toolbar-height);
  border-radius: var(--radius-lg);
  overflow: visible;
}

.main-area {
  min-height: 0;
  flex: 1;
  display: grid;
  grid-template-columns: var(--sidebar-width) 1fr 280px;
  gap: 6px;
}

.sidebar {
  min-height: 0;
  border-radius: var(--radius-lg);
  overflow: hidden;
  display: flex;
  flex-direction: column;
}

.content {
  min-height: 0;
  display: flex;
  overflow: hidden;
  border-radius: var(--radius-lg);
}

.details {
  min-height: 0;
  border-radius: var(--radius-lg);
  overflow: hidden;
  display: flex;
  flex-direction: column;
}

@media (max-width: 1220px) {
  .app-shell {
    min-width: 760px;
  }

  .main-area {
    grid-template-columns: 190px 1fr;
  }

  .details {
    display: none;
  }
}
</style>

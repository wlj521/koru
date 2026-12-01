<script setup lang="ts">
import { computed, defineAsyncComponent, onBeforeUnmount, onMounted, ref } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { useDownloadStore } from './stores/download'
import type { IpcToastDetail } from './utils/ipcAlert'
import ToolBar from './components/ToolBar.vue'
import CategoryTree from './components/CategoryTree.vue'
import DownloadTable from './components/DownloadTable.vue'
import DetailPanel from './components/DetailPanel.vue'
import MediaToolDialog from './components/MediaToolDialog.vue'

// 非主窗口组件按需加载：所有窗口共享同一份 index.html/bundle，静态 import 会让
// 主下载窗口白白解析 jsmediatags、plugin-fs/dialog/clipboard 和整个播放器。
const DownloadInfoWindow = defineAsyncComponent(() => import('./components/DownloadInfoWindow.vue'))
const DownloadProgressWindow = defineAsyncComponent(() => import('./components/DownloadProgressWindow.vue'))
const DownloadCompleteWindow = defineAsyncComponent(() => import('./components/DownloadCompleteWindow.vue'))
const PlayerWindow = defineAsyncComponent(() => import('./components/player/PlayerWindow.vue'))
const VideoPlayerWindow = defineAsyncComponent(() => import('./components/video-player/VideoPlayerWindow.vue'))
const EditorWindow = defineAsyncComponent(() => import('./components/editor/EditorWindow.vue'))

const store = useDownloadStore()
const currentLabel = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
  ? getCurrentWindow().label
  : 'main'

/** IPC 失败的统一提示（见 utils/ipcAlert.ts）。 */
const toast = ref<{ text: string; kind: 'error' | 'info' } | null>(null)
let toastTimer: number | null = null

function onIpcToast(event: Event) {
  const detail = (event as CustomEvent<IpcToastDetail>).detail
  toast.value = detail.kind === 'info'
    ? { text: detail.message, kind: 'info' }
    : { text: `${detail.action}失败：${detail.message || '未知错误'}`, kind: 'error' }
  if (toastTimer !== null) window.clearTimeout(toastTimer)
  toastTimer = window.setTimeout(() => {
    toast.value = null
    toastTimer = null
  }, 5000)
}

const windowMode = computed(() => {
  if (currentLabel.startsWith('download-request-')) return 'request'
  if (currentLabel.startsWith('download-progress-')) return 'progress'
  if (currentLabel.startsWith('download-complete-')) return 'complete'
  if (currentLabel === 'player') return 'player'
  if (currentLabel === 'video-player') return 'video-player'
  if (currentLabel === 'editor') return 'editor'
  return 'main'
})

onMounted(async () => {
  window.addEventListener('koru-toast', onIpcToast)
  if (windowMode.value !== 'main') return
  try {
    await store.loadTasks()
  } catch (error) {
    console.error('[koru] 加载任务列表失败:', error)
  }
  store.startAutoRefresh()
})

onBeforeUnmount(() => {
  window.removeEventListener('koru-toast', onIpcToast)
  if (toastTimer !== null) window.clearTimeout(toastTimer)
  toastTimer = null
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
  <EditorWindow v-else-if="windowMode === 'editor'" />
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

  <div v-if="toast && windowMode === 'main'" class="ipc-toast" :class="toast.kind" role="alert">{{ toast.text }}</div>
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

.ipc-toast {
  position: fixed;
  left: 50%;
  bottom: 26px;
  transform: translateX(-50%);
  z-index: 400;
  max-width: min(70vw, 560px);
  max-height: 40vh;
  overflow-y: auto;
  overflow-wrap: anywhere;
  padding: 9px 14px;
  border-radius: var(--radius-md, 8px);
  border: 1px solid var(--color-status-failed-border);
  background: var(--color-status-failed-bg);
  color: var(--color-status-failed);
  font-size: var(--font-size-sm, 12px);
  line-height: 1.5;
  white-space: pre-wrap;
  box-shadow: var(--shadow-md);
}

.ipc-toast.info {
  border-color: var(--color-border);
  background: var(--color-contextmenu-bg);
  color: var(--color-text);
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

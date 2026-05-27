<script setup lang="ts">
import { computed, ref } from 'vue'
import { useDownloadStore } from '../stores/download'
import AddDownloadDialog from './AddDownloadDialog.vue'
import OptionsDialog from './OptionsDialog.vue'
import ThemeSwitcher from './ThemeSwitcher.vue'

const store = useDownloadStore()
const showAddDialog = ref(false)
const showOptionsDialog = ref(false)
const showThemeSwitcher = ref(false)
const busyDeleting = ref(false)

const hasSelection = computed(() => Boolean(store.selectedTask))
const selectedStatus = computed(() => store.selectedTask?.status.toLowerCase() || '')
const canResume = computed(() => hasSelection.value && ['pending', 'paused', 'failed'].includes(selectedStatus.value))
const canPause = computed(() => hasSelection.value && selectedStatus.value === 'downloading')

async function deleteSelected() {
  if (!store.selectedTask || busyDeleting.value) return
  busyDeleting.value = true
  try {
    await store.deleteSelectedTask()
  } finally {
    busyDeleting.value = false
  }
}

const busyDeletingAll = ref(false)

const themeFloatPos = computed(() => {
  // Position below toolbar on the right side
  return {
    position: 'fixed' as const,
    top: '68px',
    right: '12px',
  }
})

async function deleteAll() {
  if (store.tasks.length === 0 || busyDeletingAll.value) return
  busyDeletingAll.value = true
  try {
    const taskIds = store.tasks.map(task => task.id)
    for (const id of taskIds) {
      await store.deleteTask(id)
    }
  } finally {
    busyDeletingAll.value = false
  }
}

</script>

<template>
  <div class="toolbar-inner">
    <button class="tool-btn" type="button" title="新建下载任务" @click="showAddDialog = true">
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.15" stroke-linecap="round" stroke-linejoin="round">
        <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/>
        <path d="M7 10l5 5 5-5"/>
        <path d="M12 15V3"/>
      </svg>
      <span>新建任务</span>
    </button>

    <button
      class="tool-btn"
      type="button"
      :disabled="!canResume"
      title="继续下载选中的任务"
      @click="store.resumeSelectedTask"
    >
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">
        <path d="M7 4l12 8-12 8V4z"/>
      </svg>
      <span>继续</span>
    </button>

    <button
      class="tool-btn"
      type="button"
      :disabled="!canPause"
      title="暂停选中的下载任务"
      @click="store.pauseSelectedTask"
    >
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">
        <rect x="6" y="5" width="4" height="14" rx="1"/>
        <rect x="14" y="5" width="4" height="14" rx="1"/>
      </svg>
      <span>停止</span>
    </button>

    <button class="tool-btn" type="button" :disabled="!store.stats.downloading" title="暂停全部下载任务" @click="store.pauseAllTasks">
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">
        <path d="M5 5h14v14H5z"/>
        <path d="M9 9h6v6H9z"/>
      </svg>
      <span>全部停止</span>
    </button>

    <button
      class="tool-btn danger"
      type="button"
      :disabled="!hasSelection || busyDeleting"
      title="删除选中的下载任务"
      @click="deleteSelected"
    >
      <svg v-if="!busyDeleting" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">
        <path d="M3 6h18"/>
        <path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/>
        <path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>
      </svg>
      <svg v-else class="spinner" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
        <path d="M21 12a9 9 0 1 1-6.22-8.56"/>
      </svg>
      <span>删除</span>
    </button>

    <button
      class="tool-btn danger"
      type="button"
      :disabled="store.tasks.length === 0 || busyDeletingAll"
      title="删除所有下载任务"
      @click="deleteAll"
    >
      <svg v-if="!busyDeletingAll" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">
        <path d="M3 6h18"/>
        <path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/>
        <path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>
        <path d="M10 11v6"/>
        <path d="M14 11v6"/>
      </svg>
      <svg v-else class="spinner" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
        <path d="M21 12a9 9 0 1 1-6.22-8.56"/>
      </svg>
      <span>全部删除</span>
    </button>

    <button class="tool-btn" type="button" title="选项" @click="showOptionsDialog = true">
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">
        <circle cx="12" cy="12" r="3"/>
        <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06A1.65 1.65 0 0 0 4.6 15a1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06A1.65 1.65 0 0 0 9 4.6a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06A1.65 1.65 0 0 0 19.4 9c.2.37.31.78.31 1.09H21a2 2 0 0 1 0 4h-.09A1.65 1.65 0 0 0 19.4 15z"/>
      </svg>
      <span>选项</span>
    </button>

    <div class="toolbar-spacer"></div>

    <div class="theme-popover-wrapper">
      <button class="tool-btn" type="button" title="切换主题" @click="showThemeSwitcher = !showThemeSwitcher">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">
          <circle cx="12" cy="12" r="4"/>
          <path d="M12 2v2"/>
          <path d="M12 20v2"/>
          <path d="M4.93 4.93l1.41 1.41"/>
          <path d="M17.66 17.66l1.41 1.41"/>
          <path d="M2 12h2"/>
          <path d="M20 12h2"/>
          <path d="M6.34 17.66l-1.41 1.41"/>
          <path d="M19.07 4.93l-1.41 1.41"/>
        </svg>
        <span>主题</span>
      </button>
      <Teleport to="body">
        <div v-if="showThemeSwitcher" class="theme-overlay" @click.self="showThemeSwitcher = false">
          <div class="theme-float" :style="themeFloatPos">
            <ThemeSwitcher />
          </div>
        </div>
      </Teleport>
    </div>
  </div>

  <AddDownloadDialog v-if="showAddDialog" @close="showAddDialog = false" />
  <OptionsDialog v-if="showOptionsDialog" @close="showOptionsDialog = false" />
</template>

<style scoped>
.toolbar-inner {
  height: 100%;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 1px 10px;
}

.tool-btn {
  min-width: 72px;
  height: 48px;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 1px;
  padding: 3px 10px;
  border: 1px solid transparent;
  border-radius: var(--radius-sm);
  color: var(--color-text-secondary);
  background: transparent;
  cursor: pointer;
  font-size: 11px;
  font-weight: 400;
  transition: transform 0.16s ease, color 0.16s ease, background 0.16s ease, border-color 0.16s ease, box-shadow 0.16s ease;
}

.tool-btn svg {
  width: 20px;
  height: 20px;
  flex-shrink: 0;
}

.tool-btn:hover:not(:disabled) {
  background: var(--color-panel-hover);
  border-color: var(--color-border);
  color: var(--color-text);
  transform: translateY(-1px);
}

.tool-btn:disabled {
  color: var(--color-text-disabled);
  cursor: not-allowed;
}

.tool-btn.primary {
  color: var(--color-text);
  background: var(--color-primary);
  border-color: var(--color-border-strong);
  box-shadow: var(--shadow-glow-primary);
}

.tool-btn.danger:not(:disabled):hover {
  color: #fecaca;
}

.tool-btn.danger:not(:disabled):hover {
  border-color: rgba(239, 68, 68, 0.28);
  background: rgba(239, 68, 68, 0.13);
}

.toolbar-spacer {
  flex: 1;
}

.spinner {
  animation: spin 1s linear infinite;
}

@keyframes spin {
  to {
    transform: rotate(360deg);
  }
}

.theme-popover-wrapper {
  position: relative;
}

.theme-overlay {
  position: fixed;
  inset: 0;
  z-index: 90;
}

.theme-float {
  z-index: 91;
  border-radius: var(--radius-lg);
  background: var(--glass-bg);
  backdrop-filter: var(--glass-blur);
  -webkit-backdrop-filter: var(--glass-blur);
  border: 1px solid var(--glass-border);
  box-shadow: var(--shadow-md);
}
</style>

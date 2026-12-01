<script setup lang="ts">
import { computed, ref } from 'vue'
import { useDownloadStore } from '../stores/download'
import { invoke } from '@tauri-apps/api/core'
import { notifyImportResult, reportIpcError, runIpcAction } from '../utils/ipcAlert'
import AddDownloadDialog from './AddDownloadDialog.vue'
import OptionsDialog from './OptionsDialog.vue'
import ThemeSwitcher from './ThemeSwitcher.vue'
import ConfirmDeleteDialog from './ConfirmDeleteDialog.vue'

const store = useDownloadStore()
const showAddDialog = ref(false)
const showOptionsDialog = ref(false)
const showThemeSwitcher = ref(false)
const busyDeleting = ref(false)
// 单删确认
const showDeleteDialog = ref(false)
// 全部删除确认(批量)
const showDeleteAllDialog = ref(false)

const hasSelection = computed(() => Boolean(store.selectedTask))
const selectedStatus = computed(() => store.selectedTask?.status || '')
const canResume = computed(() => hasSelection.value && ['pending', 'paused', 'failed'].includes(selectedStatus.value))
const canPause = computed(() => hasSelection.value && selectedStatus.value === 'downloading')

async function deleteSelected() {
  if (!store.selectedTask || busyDeleting.value) return
  showDeleteDialog.value = true
}

async function confirmDeleteSelected(deleteFiles: boolean) {
  showDeleteDialog.value = false
  if (!store.selectedTask || busyDeleting.value) return
  busyDeleting.value = true
  try {
    await store.deleteSelectedTask(deleteFiles)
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
  showDeleteAllDialog.value = true
}

async function confirmDeleteAll(deleteFiles: boolean) {
  showDeleteAllDialog.value = false
  if (store.tasks.length === 0 || busyDeletingAll.value) return
  busyDeletingAll.value = true
  try {
    const taskIds = store.tasks.map(task => task.id)
    const failed = await store.deleteTasks(taskIds, deleteFiles)
    if (failed.length > 0) {
      // 文件仍被占用（下载刚被取消、ffmpeg 还没退出）时后端会拒绝删除，
      // 这些任务留在列表里，提示用户稍后重试。
      reportIpcError('删除部分任务', `${failed.length} 个任务正在停止中，请稍后重试`)
    }
  } finally {
    busyDeletingAll.value = false
  }
}

async function openGuide() {
  try {
    await invoke('open_user_guide')
  } catch (error) {
    reportIpcError('打开使用指南', error)
  }
}

async function importVideos() {
  try {
    const summary = await store.pickAndImportLocalVideos()
    if (summary) notifyImportResult(summary.imported, summary.skipped.length)
  } catch (error) {
    reportIpcError('导入视频', error)
  }
}

</script>

<template>
  <div class="toolbar-inner">
    <div class="toolbar-group">
      <button class="tb-btn tb-btn-add" type="button" title="新建下载任务" @click="showAddDialog = true">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <path d="M12 5v14"/><path d="M5 12h14"/>
        </svg>
        <span>新建任务</span>
      </button>

      <button class="tb-btn" type="button" title="导入本地视频" @click="importVideos">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/>
          <polyline points="7 10 12 5 17 10"/>
          <line x1="12" y1="5" x2="12" y2="16"/>
        </svg>
        <span class="tb-import-label">导入</span>
      </button>
    </div>

    <div class="toolbar-divider"></div>

    <div class="toolbar-group">
      <button
        class="tb-btn"
        type="button"
        :disabled="!canResume"
        title="继续下载选中的任务"
        @click="runIpcAction('继续下载', store.resumeSelectedTask)"
      >
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <polygon points="5 3 19 12 5 21 5 3"/>
        </svg>
        <span>继续</span>
      </button>

      <button
        class="tb-btn"
        type="button"
        :disabled="!canPause"
        title="暂停选中的下载任务"
        @click="runIpcAction('暂停下载', store.pauseSelectedTask)"
      >
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <rect x="6" y="6" width="12" height="12" rx="1"/>
        </svg>
        <span>暂停</span>
      </button>

      <button class="tb-btn" type="button" :disabled="!store.stats.downloading" title="暂停全部下载任务" @click="runIpcAction('暂停全部', store.pauseAllTasks)">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <rect x="3" y="3" width="18" height="18" rx="2"/>
          <rect x="8" y="8" width="8" height="8" rx="1"/>
        </svg>
        <span>全部停止</span>
      </button>
    </div>

    <div class="toolbar-divider"></div>

    <div class="toolbar-group">
      <button
        class="tb-btn danger"
        type="button"
        :disabled="!hasSelection || busyDeleting"
        title="删除选中的下载任务"
        @click="deleteSelected"
      >
        <svg v-if="!busyDeleting" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <path d="M3 6h18"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/><path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>
        </svg>
        <svg v-else class="spinner" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <path d="M21 12a9 9 0 1 1-6.22-8.56"/>
        </svg>
        <span>删除</span>
      </button>

      <button
        class="tb-btn danger"
        type="button"
        :disabled="store.tasks.length === 0 || busyDeletingAll"
        title="删除所有下载任务"
        @click="deleteAll"
      >
        <svg v-if="!busyDeletingAll" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <path d="M3 6h18"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/><path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/><path d="M10 11v6"/><path d="M14 11v6"/>
        </svg>
        <svg v-else class="spinner" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <path d="M21 12a9 9 0 1 1-6.22-8.56"/>
        </svg>
        <span>全部删除</span>
      </button>
    </div>

    <div class="toolbar-spacer"></div>

    <div class="toolbar-group">
      <button class="tb-btn accent" type="button" title="选项" @click="showOptionsDialog = true">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <circle cx="12" cy="12" r="3"/>
          <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06A1.65 1.65 0 0 0 4.6 15a1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06A1.65 1.65 0 0 0 9 4.6a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06A1.65 1.65 0 0 0 19.4 9c.2.37.31.78.31 1.09H21a2 2 0 0 1 0 4h-.09A1.65 1.65 0 0 0 19.4 15z"/>
        </svg>
        <span>选项</span>
      </button>

      <button class="tb-btn accent" type="button" title="使用指南" @click="openGuide">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <path d="M2 3h6a4 4 0 0 1 4 4v14a3 3 0 0 0-3-3H2z"/>
          <path d="M22 3h-6a4 4 0 0 0-4 4v14a3 3 0 0 1 3-3h7z"/>
        </svg>
        <span>指南</span>
      </button>

      <div class="theme-popover-wrapper">
        <button class="tb-btn accent" type="button" title="切换主题" @click="showThemeSwitcher = !showThemeSwitcher">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <circle cx="12" cy="12" r="5"/><line x1="12" y1="1" x2="12" y2="3"/><line x1="12" y1="21" x2="12" y2="23"/><line x1="4.22" y1="4.22" x2="5.64" y2="5.64"/><line x1="18.36" y1="18.36" x2="19.78" y2="19.78"/><line x1="1" y1="12" x2="3" y2="12"/><line x1="21" y1="12" x2="23" y2="12"/><line x1="4.22" y1="19.78" x2="5.64" y2="18.36"/><line x1="18.36" y1="5.64" x2="19.78" y2="4.22"/>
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
  </div>

  <AddDownloadDialog v-if="showAddDialog" @close="showAddDialog = false" />
  <OptionsDialog v-if="showOptionsDialog" @close="showOptionsDialog = false" />
  <ConfirmDeleteDialog
    v-if="showDeleteDialog"
    :filename="store.selectedTask?.filename"
    :has-local-source="store.selectedTask?.source === 'local'"
    @close="showDeleteDialog = false"
    @confirm="confirmDeleteSelected"
  />
  <ConfirmDeleteDialog
    v-if="showDeleteAllDialog"
    :count="store.tasks.length"
    :has-local-source="store.tasks.some(task => task.source === 'local')"
    @close="showDeleteAllDialog = false"
    @confirm="confirmDeleteAll"
  />
</template>

<style scoped>
.toolbar-inner {
  height: 100%;
  display: flex;
  align-items: center;
  gap: 2px;
  padding: 0 8px;
}

.toolbar-group {
  display: flex;
  align-items: center;
  gap: 2px;
}

.toolbar-divider {
  width: 1px;
  height: 24px;
  margin: 0 6px;
  background: var(--color-border);
}

.toolbar-spacer {
  flex: 1;
}

.tb-btn {
  height: 36px;
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 0 10px;
  border: none;
  border-radius: var(--radius-sm);
  color: var(--color-text-secondary);
  background: transparent;
  cursor: pointer;
  font-size: var(--font-size-xs);
  font-weight: 500;
  letter-spacing: 0.01em;
  transition: all 0.15s cubic-bezier(0.4, 0, 0.2, 1);
  white-space: nowrap;
}

.tb-btn svg {
  width: 16px;
  height: 16px;
  flex-shrink: 0;
  opacity: 0.7;
  transition: opacity 0.15s;
}

.tb-btn:hover:not(:disabled) {
  color: var(--color-text);
  background: var(--color-panel-hover);
}

.tb-btn:hover:not(:disabled) svg { opacity: 1; }

.tb-btn.tb-btn-add:hover:not(:disabled),
.tb-btn.accent:hover:not(:disabled) {
  color: #01c2c3;
  background: rgba(1, 194, 195, 0.06);
}

.tb-btn:active:not(:disabled) {
  background: var(--color-panel-active);
  transform: scale(0.97);
}

.tb-btn:disabled {
  color: var(--color-text-disabled);
  pointer-events: none;
}

.tb-btn.primary {
  color: #ffffff;
  background: #01c2c3;
  font-weight: 600;
}

.tb-btn.primary svg { opacity: 1; }

.tb-btn.primary:hover {
  background: var(--color-primary-hover);
  box-shadow: var(--shadow-glow-primary);
}

.tb-btn.danger:not(:disabled):hover {
  color: var(--color-error-light);
  background: var(--color-error-btn-bg);
}

.spinner {
  animation: spin 1s linear infinite;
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
  border: var(--glass-border-width) solid var(--glass-border);
  box-shadow: var(--shadow-md);
}

@media (max-width: 900px) {
  .tb-import-label {
    display: none;
  }
}
</style>

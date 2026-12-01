<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { isAudioFilename, isVideoFilename, useDownloadStore, type TaskRow } from '../stores/download'
import { useMediaTool } from '../composables/useMediaTool'
import { copyText } from '../utils/clipboard'
import { notifyImportResult, reportIpcError } from '../utils/ipcAlert'
import DownloadRow from './DownloadRow.vue'
import ConfirmDeleteDialog from './ConfirmDeleteDialog.vue'
import DownloadErrorDialog from './DownloadErrorDialog.vue'

const store = useDownloadStore()
const { startTranscode } = useMediaTool()
const contextMenu = ref<{ visible: boolean; x: number; y: number; task: TaskRow | null; error: string }>({
  visible: false,
  x: 0,
  y: 0,
  task: null,
  error: '',
})

// 删除确认弹窗:记录待删任务
const pendingDelete = ref<TaskRow | null>(null)
const errorTask = ref<TaskRow | null>(null)

const contextMenuStyle = computed(() => ({
  left: `${contextMenu.value.x}px`,
  top: `${contextMenu.value.y}px`,
}))

const contextTaskStatus = computed(() => contextMenu.value.task?.status || '')
const canOpenContextTask = computed(() => contextTaskStatus.value === 'completed')
const canResumeContextTask = computed(() => ['pending', 'paused', 'failed'].includes(contextTaskStatus.value))
const canPauseContextTask = computed(() => contextTaskStatus.value === 'downloading')
const canRestartContextTask = computed(() => contextTaskStatus.value !== 'downloading')
const isContextNonDownload = computed(() =>
  ['local', 'generated'].includes(contextMenu.value.task?.source || ''),
)

// 转换/提取音频：仅对已完成的视频文件开放（预览模式下无后端，不显示）
const TRANSCODABLE_VIDEO_EXTENSIONS = ['mp4', 'mkv', 'avi', 'mov', 'wmv', 'flv', 'webm', 'ts', 'm4v']
const contextExt = computed(() => contextMenu.value.task?.filename.split('.').pop()?.toLowerCase() || '')
const isContextVideo = computed(() =>
  !store.isPreviewMode
    && contextTaskStatus.value === 'completed'
    && TRANSCODABLE_VIDEO_EXTENSIONS.includes(contextExt.value),
)
// 已是 MP4 就不用转
const canConvertContextTask = computed(() => isContextVideo.value && contextExt.value !== 'mp4')
const canExtractAudioContextTask = computed(() => isContextVideo.value)

function showContextMenu(task: TaskRow, event: MouseEvent) {
  store.selectTask(task.id)
  contextMenu.value = {
    visible: true,
    x: Math.min(event.clientX, window.innerWidth - 228),
    y: Math.min(event.clientY, window.innerHeight - 260),
    task,
    error: '',
  }
}

function closeContextMenu() {
  contextMenu.value.visible = false
}

async function runAction(action: 'open' | 'reveal' | 'resume' | 'pause' | 'restart' | 'delete' | 'copy' | 'play' | 'play-video' | 'edit') {
  const task = contextMenu.value.task
  if (!task) return
  contextMenu.value.error = ''

  try {
    if (action === 'open') await openCompletedTask(task)
    if (action === 'reveal') await store.revealTaskFile(task.id)
    if (action === 'resume') await store.resumeTask(task.id)
    if (action === 'pause') await store.pauseTask(task.id)
    if (action === 'restart') await store.restartTask(task.id)
    if (action === 'delete') {
      // 先关右键菜单,再弹确认框
      closeContextMenu()
      pendingDelete.value = task
      return
    }
    if (action === 'copy') await copyText(task.url)
    if (action === 'play') await store.openPlayerWindow(task.id)
    if (action === 'play-video') await store.openVideoPlayerWindow(task.id)
    if (action === 'edit') await store.openEditorWindow(task.id)
    closeContextMenu()
  } catch (error) {
    contextMenu.value.error = String(error)
  }
}

function runMediaTool(mode: 'convert' | 'extract_audio') {
  const task = contextMenu.value.task
  if (!task) return
  closeContextMenu()
  void startTranscode(task, mode)
}

async function confirmDelete(deleteFiles: boolean) {
  const task = pendingDelete.value
  pendingDelete.value = null
  if (!task) return
  try {
    await store.deleteTask(task.id, deleteFiles)
  } catch (error) {
    contextMenu.value.error = String(error)
  }
}

async function openCompletedTask(task: TaskRow) {
  if (isAudioFilename(task.filename)) {
    await store.openPlayerWindow(task.id)
  } else if (isVideoFilename(task.filename)) {
    await store.openVideoPlayerWindow(task.id)
  } else {
    await store.openTaskFile(task.id)
  }
}

async function openRow(task: TaskRow) {
  try {
    if (task.status === 'completed') {
      await openCompletedTask(task)
    } else {
      await store.revealTaskFile(task.id)
    }
  } catch {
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

// ── 虚拟滚动 ────────────────────────────────────────────────
// 行高固定（单行截断 + 固定 grid），任务多时只挂载可视区附近的行，
// 避免 500 行 × 每行 6 次 fileKind()/SVG 的整表 patch。
const bodyRef = ref<HTMLElement | null>(null)
const scrollTop = ref(0)
const viewportHeight = ref(520)
const rowHeight = ref(46)
const OVERSCAN = 6
const VIRTUAL_THRESHOLD = 80
const isVirtual = computed(() => store.filteredTasks.length > VIRTUAL_THRESHOLD)
const startIndex = computed(() =>
  isVirtual.value ? Math.max(0, Math.floor(scrollTop.value / rowHeight.value) - OVERSCAN) : 0,
)
const endIndex = computed(() => {
  if (!isVirtual.value) return store.filteredTasks.length
  const visible = Math.ceil(viewportHeight.value / rowHeight.value)
  return Math.min(store.filteredTasks.length, startIndex.value + visible + OVERSCAN * 2)
})
const visibleTasks = computed(() => store.filteredTasks.slice(startIndex.value, endIndex.value))
const paddingTop = computed(() => startIndex.value * rowHeight.value)
const paddingBottom = computed(() =>
  Math.max(0, (store.filteredTasks.length - endIndex.value) * rowHeight.value),
)

function onTableScroll(event: Event) {
  scrollTop.value = (event.target as HTMLElement).scrollTop
}

let resizeObserver: ResizeObserver | null = null
watch(() => store.filter, () => {
  bodyRef.value?.scrollTo({ top: 0 })
  scrollTop.value = 0
})

onMounted(() => {
  document.addEventListener('click', closeContextMenu)
  window.addEventListener('blur', closeContextMenu)
  if (bodyRef.value) {
    viewportHeight.value = bodyRef.value.clientHeight
    resizeObserver = new ResizeObserver(() => {
      if (!bodyRef.value) return
      viewportHeight.value = bodyRef.value.clientHeight
      const row = bodyRef.value.querySelector<HTMLElement>('.table-row')
      // 行之间有 2px margin；量到一次后沿用（行高在一套主题内是固定的）
      if (row) {
        const measured = row.getBoundingClientRect().height + 2
        if (measured > 1) rowHeight.value = measured
      }
    })
    resizeObserver.observe(bodyRef.value)
  }
})

onBeforeUnmount(() => {
  document.removeEventListener('click', closeContextMenu)
  window.removeEventListener('blur', closeContextMenu)
  resizeObserver?.disconnect()
  resizeObserver = null
})
</script>

<template>
  <div class="download-table">
    <div class="table-header" aria-hidden="true">
      <span class="th-name">文件名</span>
      <span class="th-time">时间</span>
      <span class="th-size">大小</span>
      <span class="th-status">状态</span>
      <span class="th-source">来源</span>
    </div>

    <div
      ref="bodyRef"
      class="table-body"
      :class="{ 'is-virtual': isVirtual }"
      @scroll.passive="onTableScroll"
    >
      <div :style="{ paddingTop: paddingTop + 'px', paddingBottom: paddingBottom + 'px' }">
        <DownloadRow
          v-for="(task, i) in visibleTasks"
          :key="task.id"
          :task="task"
          :index="startIndex + i"
          :selected="store.selectedTaskId === task.id"
          @select="store.selectTask(task.id)"
          @open="openRow(task)"
          @context="showContextMenu(task, $event)"
          @show-error="errorTask = task"
        />
      </div>

      <div v-if="store.filteredTasks.length === 0" class="empty">
        <span>当前分类没有内容</span>
        <button type="button" class="empty-import" @click="importVideos">导入本地视频</button>
      </div>
    </div>

    <Teleport to="body">
      <div
        v-if="contextMenu.visible && contextMenu.task"
        class="task-menu"
        :style="contextMenuStyle"
        role="menu"
        @click.stop
      >
        <button
          type="button"
          role="menuitem"
          :disabled="!canOpenContextTask"
          @click="runAction('open')"
        >
          打开文件
        </button>
        <button type="button" role="menuitem" @click="runAction('reveal')">打开文件位置</button>
        <button v-if="contextMenu.task && canOpenContextTask && isAudioFilename(contextMenu.task.filename)" type="button" role="menuitem" @click="runAction('play')">
          播放
        </button>
        <button v-if="contextMenu.task && isContextVideo" type="button" role="menuitem" @click="runAction('play-video')">
          播放视频
        </button>
        <button v-if="contextMenu.task && isContextVideo" type="button" role="menuitem" @click="runAction('edit')">
          剪辑视频
        </button>
        <template v-if="canConvertContextTask || canExtractAudioContextTask">
          <span class="menu-separator"></span>
          <button
            v-if="canConvertContextTask"
            type="button"
            role="menuitem"
            @click="runMediaTool('convert')"
          >
            转换为 MP4
          </button>
          <button
            v-if="canExtractAudioContextTask"
            type="button"
            role="menuitem"
            @click="runMediaTool('extract_audio')"
          >
            提取音频 (MP3)
          </button>
        </template>
        <template v-if="!isContextNonDownload">
          <span class="menu-separator"></span>
          <button
            type="button"
            role="menuitem"
            :disabled="!canResumeContextTask"
            @click="runAction('resume')"
          >
            继续下载
          </button>
          <button
            type="button"
            role="menuitem"
            :disabled="!canPauseContextTask"
            @click="runAction('pause')"
          >
            暂停下载
          </button>
          <button
            type="button"
            role="menuitem"
            :disabled="!canRestartContextTask"
            @click="runAction('restart')"
          >
            重新下载
          </button>
        </template>
        <span class="menu-separator"></span>
        <button type="button" role="menuitem" @click="runAction('copy')">
          {{ isContextNonDownload ? '复制文件路径' : '复制下载地址' }}
        </button>
        <button type="button" role="menuitem" class="danger" @click="runAction('delete')">删除记录</button>
        <div v-if="contextMenu.error" class="menu-error">{{ contextMenu.error }}</div>
      </div>
    </Teleport>

    <ConfirmDeleteDialog
      v-if="pendingDelete"
      :filename="pendingDelete.filename"
      :has-local-source="pendingDelete.source === 'local'"
      @close="pendingDelete = null"
      @confirm="confirmDelete"
    />

    <DownloadErrorDialog
      v-if="errorTask"
      :filename="errorTask.filename"
      :message="errorTask.error_message || ''"
      @close="errorTask = null"
    />
  </div>
</template>

<style scoped>
.download-table {
  min-width: 0;
  flex: 1;
  display: flex;
  flex-direction: column;
  border-radius: var(--radius-lg);
}

.table-header {
  display: grid;
  grid-template-columns: minmax(180px, 1fr) 100px 80px 90px 80px;
  gap: 8px;
  padding: 0 20px;
  height: 34px;
  align-items: center;
  border-bottom: 1px solid var(--color-border);
  color: var(--color-text-muted);
  font-size: 11px;
  font-weight: 400;
  letter-spacing: 0.02em;
}

.th-time {
  text-align: left;
}

.th-size,
.th-source {
  text-align: right;
}

.table-body {
  min-height: 0;
  flex: 1;
  overflow-y: auto;
  padding: 8px 8px;
}

.empty {
  min-height: 260px;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 12px;
  color: var(--color-text-muted);
  font-size: var(--font-size-sm);
}

.empty-import {
  height: 32px;
  padding: 0 14px;
  border: 1px solid rgba(1, 194, 195, 0.3);
  border-radius: var(--radius-sm);
  color: var(--color-primary);
  background: rgba(1, 194, 195, 0.06);
  cursor: pointer;
  font-size: var(--font-size-xs);
  font-weight: 500;
  transition: all 0.15s ease;
}

.empty-import:hover {
  border-color: rgba(1, 194, 195, 0.5);
  background: rgba(1, 194, 195, 0.12);
}

/* 虚拟滚动时行会被反复创建/销毁，入场动画会在每次滚动时重播，必须关掉。 */
.table-body.is-virtual :deep(.table-row) {
  animation: none;
  opacity: 1;
  transform: none;
}

.task-menu {
  position: fixed;
  z-index: 220;
  width: 214px;
  padding: 6px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-md);
  background: var(--color-contextmenu-bg);
  box-shadow: var(--shadow-md), inset 0 1px 0 var(--color-panel-strong);
  backdrop-filter: blur(18px);
  -webkit-backdrop-filter: blur(18px);
}

.task-menu button {
  width: 100%;
  min-height: 30px;
  display: flex;
  align-items: center;
  padding: 0 10px;
  border: 0;
  border-radius: var(--radius-xs, 6px);
  color: var(--color-text-secondary);
  background: transparent;
  cursor: pointer;
  font-size: var(--font-size-base);
  font-weight: 500;
  text-align: left;
  transition: all 0.12s ease;
}

.task-menu button:hover:not(:disabled) {
  color: var(--color-text);
  background: var(--color-panel-hover);
}

.task-menu button:disabled {
  color: var(--color-text-disabled);
  cursor: not-allowed;
}

.task-menu button.danger:hover {
  color: var(--color-error-light);
  background: var(--color-error-btn-bg);
}

.menu-separator {
  display: block;
  height: 1px;
  margin: 5px 4px;
  background: var(--color-border);
}

.menu-error {
  max-height: 120px;
  overflow-y: auto;
  overflow-wrap: anywhere;
  margin: 6px 4px 2px;
  padding: 7px 8px;
  border-radius: var(--radius-sm);
  color: var(--color-error-light);
  background: var(--color-error-btn-bg);
  font-size: var(--font-size-xs);
  line-height: 1.35;
  white-space: pre-wrap;
}

@media (max-width: 1180px) {
  .table-header {
    grid-template-columns: minmax(180px, 1fr) 100px 80px 90px;
  }

  .th-source {
    display: none;
  }
}
</style>

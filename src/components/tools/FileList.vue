<script setup lang="ts">
import { ref, onMounted, onBeforeUnmount } from 'vue'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import type { ToolTask } from './types'

defineProps<{ tasks: ToolTask[] }>()
const emit = defineEmits<{
  start: [taskId: number]
  cancel: [taskId: number]
  delete: [task: ToolTask]
  'files-dropped': [paths: string[]]
}>()

const isDragOver = ref(false)
let unlistenDrag: (() => void) | null = null

onMounted(async () => {
  const webview = getCurrentWebview()
  unlistenDrag = await webview.onDragDropEvent((event) => {
    if (event.payload.type === 'drop') {
      isDragOver.value = false
      emit('files-dropped', event.payload.paths)
    } else if (event.payload.type === 'enter') {
      isDragOver.value = true
    } else if (event.payload.type === 'leave') {
      isDragOver.value = false
    }
  })
})

onBeforeUnmount(() => {
  unlistenDrag?.()
})

function formatSize(bytes: number) {
  if (!bytes || bytes <= 0) return '-'
  const units = ['B', 'KB', 'MB', 'GB', 'TB']
  let size = bytes; let i = 0
  while (size >= 1024 && i < units.length - 1) { size /= 1024; i++ }
  return `${size.toFixed(size >= 100 || i === 0 ? 0 : 1)} ${units[i]}`
}

function progressClass(task: ToolTask) {
  if (task.status === 'processing') return 'fill fill-active'
  if (task.status === 'completed') return 'fill fill-done'
  if (task.status === 'failed') return 'fill fill-failed'
  return 'fill'
}

function statusLabel(task: ToolTask) {
  const s = task.status
  const m = task.params?.mode
  if (s === 'pending') return '等待中'
  if (s === 'processing') return m === 'convert' ? '转换中' : '提取中'
  if (s === 'completed') return m === 'convert' ? '已转换' : '已提取'
  if (s === 'failed') return task.error_message || '失败'
  return s
}

function badgeClass(status: string) {
  if (status === 'processing') return 'processing'
  if (status === 'completed') return 'completed'
  if (status === 'failed') return 'failed'
  return ''
}
</script>

<template>
  <div class="file-list">
    <div v-if="isDragOver" class="drop-overlay">
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5">
        <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/>
        <polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/>
      </svg>
      <span>松开以添加文件</span>
    </div>
    <div v-if="tasks.length === 0" class="empty-state">
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5">
        <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/>
        <polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/>
      </svg>
      <span>拖拽文件到此处，或点击「选择文件」添加</span>
    </div>
    <div v-else class="task-table">
      <div class="table-header">
        <span class="col-name">文件名</span>
        <span class="col-size">大小</span>
        <span class="col-progress">进度</span>
        <span class="col-status">状态</span>
        <span class="col-action"></span>
      </div>
      <div v-for="task in tasks" :key="task.id" class="table-row">
        <span class="col-name" :title="task.filename">{{ task.filename }}</span>
        <span class="col-size">{{ formatSize(task.file_size) }}</span>
        <span class="col-progress">
          <div class="progress-bar"><span :class="progressClass(task)" :style="{ width: `${task.progress}%` }"></span></div>
          <span class="progress-text">{{ Math.round(task.progress) }}%</span>
        </span>
        <span class="col-status"><span class="status-badge" :class="badgeClass(task.status)" :title="task.error_message || ''">{{ statusLabel(task) }}</span></span>
        <span class="col-action">
          <button v-if="task.status==='pending'" class="icon-btn success" title="开始" @click="emit('start', task.id)">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><polygon points="5 3 19 12 5 21 5 3"/></svg>
          </button>
          <button v-if="task.status==='processing'" class="icon-btn warning" title="取消" @click="emit('cancel', task.id)">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="6" y="6" width="12" height="12" rx="1"/></svg>
          </button>
          <button class="icon-btn danger" title="删除" @click="emit('delete', task)">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><line x1="18" y1="6" x2="6" y2="18"/><line x1="6" y1="6" x2="18" y2="18"/></svg>
          </button>
        </span>
      </div>
    </div>
  </div>
</template>

<style scoped>
.file-list { flex: 1; min-height: 0; overflow: auto; position: relative; }
.drop-overlay {
  position: absolute; inset: 0;
  display: flex; flex-direction: column; align-items: center; justify-content: center;
  gap: 12px; background: rgba(99, 102, 241, 0.08);
  border: 2px dashed var(--color-primary); border-radius: var(--radius-lg);
  color: var(--color-primary); font-size: var(--font-size-sm); font-weight: 500;
  z-index: 10; pointer-events: none;
}
.drop-overlay svg { width: 36px; height: 36px; opacity: 0.7; }
.empty-state {
  display: flex; flex-direction: column; align-items: center; justify-content: center;
  height: 100%; gap: 12px; color: var(--color-text-muted); font-size: var(--font-size-sm);
}
.empty-state svg { width: 40px; height: 40px; opacity: 0.3; }
.task-table { display: flex; flex-direction: column; }
.table-header {
  display: flex; align-items: center; padding: 6px 14px;
  border-bottom: 1px solid var(--color-border); background: var(--color-dialog-header-bg);
  font-size: var(--font-size-xs); font-weight: 600; color: var(--color-text-secondary);
}
.table-row {
  display: flex; align-items: center; padding: 8px 14px;
  border-bottom: 1px solid var(--color-border); transition: background 0.12s;
}
.table-row:hover { background: var(--color-panel-hover); }
.col-name { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: var(--font-size-xs); }
.col-size { flex: 0 0 80px; text-align: right; font-size: var(--font-size-xs); font-family: var(--font-mono); color: var(--color-text-secondary); }
.col-progress { flex: 0 0 160px; display: flex; align-items: center; gap: 8px; padding: 0 12px; }
.progress-bar { flex: 1; height: 8px; border-radius: 999px; background: var(--color-panel-active); overflow: hidden; }
.fill { display: block; height: 100%; border-radius: inherit; transition: width 0.3s ease; }
.fill-active { background: var(--color-progress-fill); background-size: 200% 100%; animation: shimmer 2s ease-in-out infinite; }
@keyframes shimmer { 0%{background-position:0% 50%} 50%{background-position:100% 50%} 100%{background-position:0% 50%} }
.fill-done { background: var(--color-progress-fill); }
.fill-failed { background: var(--color-status-failed); }
.progress-text { flex: 0 0 36px; font-family: var(--font-mono); font-size: 11px; color: var(--color-text-secondary); text-align: right; }
.col-status { flex: 0 0 90px; }
.status-badge {
  display: inline-flex; align-items: center; gap: 5px; padding: 0 8px;
  border-radius: 999px; font-size: 11px; font-weight: 600;
  color: var(--color-text-secondary); background: var(--color-panel);
}
.status-badge::before { content:''; width:6px; height:6px; border-radius:50%; background: var(--color-text-muted); }
.status-badge.processing { color: var(--color-status-downloading); background: var(--color-status-downloading-bg); }
.status-badge.processing::before { background: var(--color-status-downloading); animation: pulse 2s infinite; }
.status-badge.completed { color: var(--color-status-completed); background: var(--color-status-completed-bg); }
.status-badge.completed::before { background: var(--color-status-completed); }
.status-badge.failed { color: var(--color-status-failed); background: var(--color-status-failed-bg); }
.status-badge.failed::before { background: var(--color-status-failed); }
@keyframes pulse { 0%,100%{opacity:1} 50%{opacity:.35} }
.col-action { flex: 0 0 auto; display: flex; gap: 4px; }
.icon-btn {
  width: 28px; height: 28px; display: flex; align-items: center; justify-content: center;
  border: none; border-radius: 6px; cursor: pointer; transition: all 0.15s;
  color: var(--color-text-muted); background: var(--color-input-bg);
}
.icon-btn svg { width: 15px; height: 15px; }
.icon-btn:hover { color: var(--color-text); background: var(--color-panel-hover); }
.icon-btn.success { color: var(--color-status-completed); background: var(--color-status-completed-bg); }
.icon-btn.warning { color: var(--color-status-paused); background: var(--color-status-paused-bg); }
.icon-btn.danger { color: var(--color-status-failed); background: var(--color-status-failed-bg); }
</style>

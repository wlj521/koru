<script setup lang="ts">
import { computed, onMounted, onBeforeUnmount, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'
import { listen } from '@tauri-apps/api/event'
import { defaultParams, CONVERT_FORMATS } from './types'
import type { ToolParams, ToolTask } from './types'
import ModeTabs from './ModeTabs.vue'
import FileList from './FileList.vue'

const params = ref<ToolParams>(defaultParams())
const currentMode = ref('convert')
const targetFormat = ref('mp4')
const tasks = ref<ToolTask[]>([])
const busy = ref(false)

const modeVerb = computed(() => {
  return currentMode.value === 'convert' ? '转换' : '提取'
})

const pendingCount = computed(() => tasks.value.filter(t => t.status === 'pending').length)
const statusSummary = computed(() => {
  const c = tasks.value.filter(t => t.status === 'processing').length
  const p = pendingCount.value
  const parts: string[] = []
  if (c > 0) parts.push(`${modeVerb.value}中 ${c}/${tasks.value.length}`)
  if (p > 0) parts.push(`等待 ${p}`)
  if (parts.length === 0 && tasks.value.length > 0) {
    const done = tasks.value.filter(t => t.status === 'completed').length
    const failed = tasks.value.filter(t => t.status === 'failed').length
    parts.push(`完成 ${done}`)
    if (failed > 0) parts.push(`失败 ${failed}`)
  }
  return parts.join(' | ') || '空闲'
})

function handleModeChange(mode: string) {
  currentMode.value = mode
  params.value = { ...params.value, mode }
}

function handleParamUpdate(field: string, value: any) {
  ;(params.value as any)[field] = value
}

async function selectFiles() {
  const selected = await open({
    multiple: true,
    filters: [{ name: '视频/音频', extensions: ['mp4','mkv','avi','mov','webm','flv','wmv','ts','m4v','mp3','wav','flac','aac','ogg'] }],
  })
  if (!selected) return
  const files = Array.isArray(selected) ? selected : [selected]
  busy.value = true
  try {
    const extra = currentMode.value === 'convert' ? { targetFormat: targetFormat.value } : {}
    await invoke<number[]>('add_tool_tasks', { files, params: params.value, ...extra })
    await loadTasks()
  } finally { busy.value = false }
}

async function loadTasks() {
  try { tasks.value = await invoke<ToolTask[]>('list_tool_tasks') }
  catch { tasks.value = [] }
}

async function startAll() {
  const ids = tasks.value.filter(t => t.status === 'pending').map(t => t.id)
  if (ids.length === 0) return
  busy.value = true
  try {
    const extra = currentMode.value === 'convert' ? { targetFormat: targetFormat.value } : {}
    await invoke('start_tools', { taskIds: ids, params: params.value, ...extra })
    await loadTasks()
  } finally { busy.value = false }
}

async function cancelTask(taskId: number) {
  busy.value = true
  try { await invoke('cancel_tool', { taskId }); await loadTasks() }
  finally { busy.value = false }
}

async function deleteTask(task: ToolTask) {
  if (task.status === 'processing') await invoke('cancel_tool', { taskId: task.id })
  await invoke('delete_tool_task', { taskId: task.id })
  await loadTasks()
}

async function clearDone() {
  busy.value = true
  try { await invoke('cleanup_tool_tasks'); await loadTasks() }
  finally { busy.value = false }
}

const hasPending = computed(() => pendingCount.value > 0)
const hasDone = computed(() => tasks.value.some(t => t.status === 'completed' || t.status === 'failed'))

const SUPPORTED_EXTENSIONS = new Set([
  'mp4', 'mkv', 'avi', 'mov', 'webm', 'flv', 'wmv', 'ts', 'm4v',
  'mp3', 'wav', 'flac', 'aac', 'ogg',
])

async function onFilesDropped(paths: string[]) {
  const filtered = paths.filter(p => {
    const ext = p.split('.').pop()?.toLowerCase() || ''
    return SUPPORTED_EXTENSIONS.has(ext)
  })
  if (filtered.length === 0) return
  busy.value = true
  try {
    const extra = currentMode.value === 'convert' ? { targetFormat: targetFormat.value } : {}
    await invoke<number[]>('add_tool_tasks', { files: filtered, params: params.value, ...extra })
    await loadTasks()
  } finally { busy.value = false }
}

// Toast notification system
interface Toast { id: number; message: string; type: 'error' | 'success' }
const toasts = ref<Toast[]>([])
let toastId = 0

function showToast(message: string, type: Toast['type'] = 'error') {
  const id = ++toastId
  toasts.value.push({ id, message, type })
  setTimeout(() => {
    toasts.value = toasts.value.filter(t => t.id !== id)
  }, 5000)
}

// Track previously seen tasks to detect new failures
let prevTaskStatuses = new Map<number, string>()

function checkForNewFailures() {
  for (const task of tasks.value) {
    const prevStatus = prevTaskStatuses.get(task.id)
    if (prevStatus !== 'failed' && task.status === 'failed') {
      const msg = task.error_message || '任务失败'
      showToast(`${task.filename}: ${msg}`)
    }
    prevTaskStatuses.set(task.id, task.status)
  }
}

let unlisten: (() => void) | null = null
onMounted(async () => {
  await loadTasks()
  // Initialize status tracking
  for (const task of tasks.value) {
    prevTaskStatuses.set(task.id, task.status)
  }
  unlisten = await listen('tools-tasks-changed', () => {
    void loadTasks().then(checkForNewFailures)
  })
})
onBeforeUnmount(() => { unlisten?.() })
</script>

<template>
  <main class="tools-window">
    <header class="action-bar glass">
      <ModeTabs :mode="currentMode" @update:mode="handleModeChange" />

      <div v-if="currentMode === 'convert'" class="inline-control">
        <label>目标格式</label>
        <select v-model="targetFormat">
          <option v-for="f in CONVERT_FORMATS" :key="f.ext" :value="f.ext">{{ f.label }}</option>
        </select>
      </div>

      <div v-if="currentMode === 'extract_audio'" class="inline-controls">
        <div class="inline-control">
          <label>编码</label>
          <select :value="params.audio_codec" @change="handleParamUpdate('audio_codec', ($event.target as HTMLSelectElement).value)">
            <option value="libmp3lame">MP3</option>
            <option value="aac">AAC</option>
            <option value="libopus">Opus</option>
            <option value="flac">FLAC</option>
          </select>
        </div>
        <div class="inline-control">
          <label>码率</label>
          <select :value="params.audio_bitrate" @change="handleParamUpdate('audio_bitrate', ($event.target as HTMLSelectElement).value)">
            <option v-for="b in ['128k','160k','192k','256k','320k']" :key="b" :value="b">{{ b }}</option>
          </select>
        </div>
      </div>

      <div class="action-spacer"></div>

      <button class="btn" type="button" @click="selectFiles" :disabled="busy">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M12 5v14"/><path d="M5 12h14"/></svg>
        <span>选择文件</span>
      </button>
      <div class="action-divider"></div>
      <button class="btn primary" type="button" @click="startAll" :disabled="busy || !hasPending">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><polygon points="5 3 19 12 5 21 5 3"/></svg>
        <span>开始{{ modeVerb }}</span>
      </button>
      <button class="btn" type="button" @click="clearDone" :disabled="busy || !hasDone">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M3 6h18"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/><path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/></svg>
        <span>清空</span>
      </button>
    </header>

    <section class="task-list glass">
      <FileList :tasks="tasks"
        @start="id => invoke('start_tools', { taskIds: [id], params, ...(currentMode === 'convert' ? { targetFormat } : {}) }).then(loadTasks)"
        @cancel="cancelTask"
        @delete="deleteTask"
        @files-dropped="onFilesDropped" />
    </section>

    <footer class="status-bar glass">
      <span class="status-text">{{ statusSummary }}</span>
    </footer>

    <!-- Toast notifications -->
    <Teleport to="body">
      <div class="toast-container">
        <TransitionGroup name="toast">
          <div v-for="toast in toasts" :key="toast.id" :class="['toast', toast.type]">
            <svg v-if="toast.type === 'error'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
              <circle cx="12" cy="12" r="10"/><line x1="15" y1="9" x2="9" y2="15"/><line x1="9" y1="9" x2="15" y2="15"/>
            </svg>
            <svg v-else viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
              <path d="M22 11.08V12a10 10 0 1 1-5.93-9.14"/><polyline points="22 4 12 14.01 9 11.01"/>
            </svg>
            <span class="toast-msg">{{ toast.message }}</span>
          </div>
        </TransitionGroup>
      </div>
    </Teleport>
  </main>
</template>

<style scoped>
.tools-window, .tools-window * { box-sizing: border-box; }
.tools-window {
  width: 100vw; height: 100vh; display: flex; flex-direction: column;
  gap: 6px; padding: 6px; overflow: hidden;
  color: var(--color-text); background: var(--bg-gradient);
  font-family: var(--font-sans); font-size: var(--font-size-base);
  -webkit-font-smoothing: antialiased;
}
.tools-window::before {
  content: ''; position: fixed; inset: 0; pointer-events: none;
  background: radial-gradient(ellipse 80% 60% at 20% 10%, var(--color-primary-glow) 0%, transparent 60%);
  z-index: 0;
}
.tools-window > * { position: relative; z-index: 1; }
.glass { border-radius: var(--radius-lg); }

.action-bar {
  flex: 0 0 auto; display: flex; align-items: center; gap: 8px;
  padding: 8px 12px; min-height: 44px;
}
.action-spacer { flex: 1; }
.action-divider { width: 1px; height: 20px; background: var(--color-border); }

.inline-controls { display: flex; gap: 8px; }
.inline-control {
  display: flex; align-items: center; gap: 4px;
}
.inline-control label {
  font-size: 11px; color: var(--color-text-muted); font-weight: 500; white-space: nowrap;
}
.inline-control select {
  height: 28px; padding: 0 6px;
  border: 1px solid var(--color-input-border); border-radius: 6px;
  background: var(--color-input-bg); color: var(--color-text); font-size: var(--font-size-xs);
}

.btn {
  height: 30px; display: inline-flex; align-items: center; gap: 4px; padding: 0 10px;
  border: 1px solid var(--color-input-border); border-radius: var(--radius-sm);
  color: var(--color-text-secondary); background: var(--color-input-bg);
  cursor: pointer; font-size: var(--font-size-xs); font-weight: 500; transition: all 0.15s; white-space: nowrap;
}
.btn svg { width: 14px; height: 14px; opacity: 0.7; }
.btn:hover:not(:disabled) { color: var(--color-text); border-color: var(--color-primary); }
.btn:disabled { cursor: not-allowed; opacity: 0.45; }
.btn.primary { color: var(--color-primary-text); background: var(--color-primary-gradient); border-color: transparent; font-weight: 600; }
.btn.primary:hover:not(:disabled) { filter: brightness(1.1); box-shadow: var(--shadow-glow-primary); }

.task-list { flex: 1; min-height: 0; overflow: hidden; border-radius: var(--radius-lg); }

.status-bar { flex: 0 0 auto; display: flex; align-items: center; padding: 0 14px; border-radius: var(--radius-lg); min-height: 32px; }
.status-text { color: var(--color-text-muted); font-size: var(--font-size-xs); }

.toast-container {
  position: fixed; top: 12px; right: 12px; z-index: 9999;
  display: flex; flex-direction: column; gap: 8px; pointer-events: none;
}
.toast {
  display: flex; align-items: center; gap: 8px; padding: 10px 16px;
  border-radius: var(--radius-md); font-size: var(--font-size-xs);
  backdrop-filter: blur(12px); -webkit-backdrop-filter: blur(12px);
  box-shadow: var(--shadow-md); pointer-events: auto; max-width: 360px;
}
.toast svg { width: 16px; height: 16px; flex-shrink: 0; }
.toast.error {
  background: rgba(239, 68, 68, 0.15); border: 1px solid rgba(239, 68, 68, 0.3);
  color: var(--color-status-failed);
}
.toast.success {
  background: rgba(34, 197, 94, 0.15); border: 1px solid rgba(34, 197, 94, 0.3);
  color: var(--color-status-completed);
}
.toast-msg { line-height: 1.4; word-break: break-word; }

.toast-enter-active { transition: all 0.25s ease; }
.toast-leave-active { transition: all 0.2s ease; }
.toast-enter-from { opacity: 0; transform: translateX(20px); }
.toast-leave-to { opacity: 0; transform: translateX(20px); }
.toast-move { transition: transform 0.25s ease; }
</style>

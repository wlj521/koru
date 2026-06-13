<script setup lang="ts">
import { computed, onMounted, onBeforeUnmount, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'
import { listen } from '@tauri-apps/api/event'
import { defaultParams, CONVERT_FORMATS } from './types'
import type { CompressParams, CompressTask } from './types'
import CompressModeTabs from './CompressModeTabs.vue'
import CompressAudioTab from './CompressAudioTab.vue'
import CompressFileList from './CompressFileList.vue'

const params = ref<CompressParams>(defaultParams())
const currentMode = ref('convert')
const targetFormat = ref('mp4')
const tasks = ref<CompressTask[]>([])
const busy = ref(false)

const modeVerb = computed(() => {
  return currentMode.value === 'convert' ? '转换' : '提取'
})

const pendingCount = computed(() => tasks.value.filter(t => t.status === 'pending').length)
const statusSummary = computed(() => {
  const c = tasks.value.filter(t => t.status === 'compressing').length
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
    await invoke<number[]>('add_compress_tasks', { files, params: params.value, ...extra })
    await loadTasks()
  } finally { busy.value = false }
}

async function selectFolder() {
  const selected = await open({ directory: true })
  if (!selected) return
  const extra = currentMode.value === 'convert' ? { targetFormat: targetFormat.value } : {}
  await invoke<number[]>('add_compress_tasks', { files: [selected], params: params.value, ...extra })
  await loadTasks()
}

async function loadTasks() {
  try { tasks.value = await invoke<CompressTask[]>('list_compress_tasks') }
  catch { tasks.value = [] }
}

async function startAll() {
  const ids = tasks.value.filter(t => t.status === 'pending').map(t => t.id)
  if (ids.length === 0) return
  busy.value = true
  try {
    await invoke('start_compress', { taskIds: ids, params: params.value })
    await loadTasks()
  } finally { busy.value = false }
}

async function cancelTask(taskId: number) {
  busy.value = true
  try { await invoke('cancel_compress', { taskId }); await loadTasks() }
  finally { busy.value = false }
}

async function deleteTask(task: CompressTask) {
  if (task.status === 'compressing') await invoke('cancel_compress', { taskId: task.id })
  await invoke('delete_compress_task', { taskId: task.id })
  await loadTasks()
}

async function clearDone() {
  busy.value = true
  try { await invoke('cleanup_compress_tasks'); await loadTasks() }
  finally { busy.value = false }
}

const hasPending = computed(() => pendingCount.value > 0)
const hasDone = computed(() => tasks.value.some(t => t.status === 'completed' || t.status === 'failed'))

let unlisten: (() => void) | null = null
onMounted(async () => {
  await loadTasks()
  unlisten = await listen('compress-tasks-changed', () => void loadTasks())
})
onBeforeUnmount(() => { unlisten?.() })
</script>

<template>
  <main class="compress-window">
    <!-- 操作栏：模式 + 格式/音频 + 文件按钮 + 开始/清空 -->
    <header class="action-bar glass">
      <CompressModeTabs :mode="currentMode" @update:mode="handleModeChange" />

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
      <button class="btn" type="button" @click="selectFolder" :disabled="busy">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/></svg>
        <span>文件夹</span>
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

    <!-- 文件列表 -->
    <section class="task-list glass">
      <CompressFileList :tasks="tasks"
        @start="id => invoke('start_compress', { taskIds: [id], params }).then(loadTasks)"
        @cancel="cancelTask"
        @delete="deleteTask" />
    </section>

    <!-- 状态栏 -->
    <footer class="status-bar glass">
      <span class="status-text">{{ statusSummary }}</span>
    </footer>
  </main>
</template>

<style scoped>
.compress-window, .compress-window * { box-sizing: border-box; }
.compress-window {
  width: 100vw; height: 100vh; display: flex; flex-direction: column;
  gap: 6px; padding: 6px; overflow: hidden;
  color: var(--color-text); background: var(--bg-gradient);
  font-family: var(--font-sans); font-size: var(--font-size-base);
  -webkit-font-smoothing: antialiased;
}
.compress-window::before {
  content: ''; position: fixed; inset: 0; pointer-events: none;
  background: radial-gradient(ellipse 80% 60% at 20% 10%, var(--color-primary-glow) 0%, transparent 60%);
  z-index: 0;
}
.compress-window > * { position: relative; z-index: 1; }
.glass { border-radius: var(--radius-lg); }

/* 操作栏 */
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
</style>

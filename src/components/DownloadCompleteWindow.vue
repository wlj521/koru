<script setup lang="ts">
import { computed, nextTick, onMounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { LogicalSize } from '@tauri-apps/api/dpi'
import { isAudioFilename, isVideoFilename, type TaskRow } from '../stores/download'

const currentWindow = getCurrentWindow()
const taskId = Number(currentWindow.label.replace(/^download-complete-/, ''))

const task = ref<TaskRow | null>(null)
const error = ref('')

const filePath = computed(() => {
  if (!task.value) return ''
  const path = task.value.save_path
  if (pathLooksLikeFile(path, task.value.filename)) return path
  const separator = /[\\/]$/.test(path) ? '' : '\\'
  return `${path}${separator}${task.value.filename}`
})

const isAudioFile = computed(() => isAudioFilename(task.value?.filename || ''))
const isVideoFile = computed(() => isVideoFilename(task.value?.filename || ''))

function pathLooksLikeFile(path: string, filename: string) {
  const name = path.split(/[\\/]/).filter(Boolean).pop() || ''
  return name.toLowerCase() === filename.toLowerCase() || /\.[^\\/]+$/.test(name)
}

function formatSize(bytes: number) {
  if (!bytes || bytes <= 0) return '未知'
  const units = ['B', 'KB', 'MB', 'GB', 'TB']
  let size = bytes
  let unitIndex = 0
  while (size >= 1024 && unitIndex < units.length - 1) {
    size /= 1024
    unitIndex += 1
  }
  return `${size.toFixed(size >= 100 || unitIndex === 0 ? 0 : 2)} ${units[unitIndex]}`
}

async function loadTask() {
  try {
    task.value = await invoke<TaskRow | null>('get_task', { taskId })
    if (!task.value) error.value = '任务记录不存在'
  } catch (e) {
    error.value = String(e)
  }
}

async function openFile() {
  try {
    if (isAudioFile.value) {
      await invoke('open_player_window', { filePath: filePath.value })
    } else if (isVideoFile.value) {
      await invoke('open_video_player', { filePath: filePath.value })
    } else {
      await invoke('open_task_file', { taskId })
    }
    void currentWindow.close()
  } catch (e) {
    error.value = String(e)
  }
}

async function revealFile() {
  try {
    await invoke('reveal_task_file', { taskId })
    void currentWindow.close()
  } catch (e) {
    error.value = String(e)
  }
}

function closeWindow() {
  void currentWindow.close()
}

const INITIAL_HEIGHT = 320

async function resizeToFitContent() {
  await nextTick()
  const panel = document.querySelector('.complete-panel') as HTMLElement | null
  if (!panel) return
  const clone = panel.cloneNode(true) as HTMLElement
  clone.style.position = 'fixed'
  clone.style.visibility = 'hidden'
  clone.style.height = 'auto'
  clone.style.maxHeight = 'none'
  clone.style.flex = 'none'
  clone.style.width = `${panel.clientWidth}px`
  clone.style.overflow = 'visible'
  document.body.appendChild(clone)
  const measured = Math.ceil(clone.scrollHeight) + 16
  document.body.removeChild(clone)
  const height = Math.max(INITIAL_HEIGHT, measured)
  const scaleFactor = await currentWindow.scaleFactor()
  const current = await currentWindow.innerSize()
  const logicalHeight = Math.round(current.height / scaleFactor)
  if (Math.abs(logicalHeight - height) > 4) {
    const logicalWidth = Math.round(current.width / scaleFactor)
    await currentWindow.setSize(new LogicalSize(logicalWidth, height))
    await currentWindow.center()
  }
}

onMounted(() => {
  void loadTask().then(() => { void resizeToFitContent() })
})
</script>

<template>
  <main class="download-complete">
    <section v-if="task" class="complete-panel">
      <header class="panel-header">
        <div class="done-mark" aria-hidden="true">✓</div>
        <div class="heading">
          <div class="filename" :title="task.filename">{{ task.filename }}</div>
        </div>
      </header>

      <div class="body">
        <div class="summary">
          <div class="metric">
            <span>已下载</span>
            <strong>{{ formatSize(task.downloaded_size) }}</strong>
          </div>
          <div class="metric">
            <span>字节数</span>
            <strong>{{ task.downloaded_size }}</strong>
          </div>
        </div>

        <label class="field-block">
          <span>地址</span>
          <input :value="task.url" readonly :title="task.url" />
        </label>

        <label class="field-block">
          <span>文件位置</span>
          <input :value="filePath" readonly :title="filePath" />
        </label>

        <div v-if="error" class="error-box">{{ error }}</div>
      </div>

      <footer class="actions">
        <button class="action-button primary" type="button" @click="openFile">{{ isAudioFile || isVideoFile ? '播放' : '打开' }}</button>
        <button class="action-button" type="button" @click="revealFile">打开文件夹</button>
        <button class="action-button" type="button" @click="closeWindow">关闭</button>
      </footer>
    </section>

    <div v-else class="loading">{{ error || '正在读取下载结果...' }}</div>
  </main>
</template>

<style>
.download-complete,
.download-complete * {
  box-sizing: border-box;
}

.download-complete {
  width: 100vw;
  height: 100vh;
  display: flex;
  align-items: stretch;
  justify-content: center;
  overflow: hidden;
  padding: 8px;
  color: var(--color-text);
  background: var(--bg-gradient);
  font-family: var(--font-sans);
  font-size: 13px;
}

.download-complete .complete-panel,
.download-complete .loading {
  width: min(720px, 100%);
  max-height: 100%;
  display: flex;
  flex-direction: column;
  justify-content: center;
  overflow: hidden;
  border: var(--glass-border-width) solid var(--glass-border);
  border-radius: 10px;
  background: var(--glass-bg);
  box-shadow: var(--shadow-lg), var(--glass-shadow);
}

.download-complete .loading {
  align-items: center;
  justify-content: center;
  height: 160px;
  color: var(--color-text-muted);
}

.download-complete .panel-header {
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 12px 18px 10px;
  border-bottom: 1px solid var(--color-border);
  background: var(--color-dialog-header-bg);
}

.download-complete .done-mark {
  width: 32px;
  height: 32px;
  display: grid;
  flex: 0 0 auto;
  place-items: center;
  border: 1px solid var(--color-status-completed-border);
  border-radius: 8px;
  color: var(--color-status-completed);
  background: var(--color-status-completed-bg);
  font-size: 18px;
  font-weight: 700;
  line-height: 1;
}

.download-complete .heading {
  min-width: 0;
}

.download-complete .filename {
  min-width: 0;
  display: -webkit-box;
  overflow: hidden;
  color: var(--color-text);
  font-size: 15px;
  font-weight: 600;
  line-height: 1.35;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  line-clamp: 2;
  word-break: break-all;
}

.download-complete .body {
  min-height: 0;
  display: flex;
  flex-direction: column;
  gap: 8px;
  overflow-y: auto;
  padding: 10px 18px;
}

.download-complete .summary {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px;
}

.download-complete .metric {
  min-width: 0;
  display: grid;
  gap: 5px;
  padding: 10px 12px;
  border: 1px solid var(--color-border);
  border-radius: 8px;
  background: var(--color-panel);
}

.download-complete .metric span,
.download-complete .field-block span {
  color: var(--color-text-muted);
  font-size: 11px;
  line-height: 1;
}

.download-complete .metric strong {
  min-width: 0;
  overflow: hidden;
  color: var(--color-text);
  font-family: var(--font-mono);
  font-size: 13px;
  font-weight: 600;
  line-height: 1.2;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.download-complete .field-block {
  display: grid;
  gap: 7px;
}

.download-complete .field-block input {
  width: 100%;
  height: 32px;
  padding: 0 10px;
  overflow: hidden;
  border: 1px solid var(--color-input-border);
  border-radius: 6px;
  outline: none;
  color: var(--color-text-secondary);
  background: var(--color-input-bg);
  font: 12px/32px var(--font-mono);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.download-complete .error-box {
  padding: 9px 10px;
  border: 1px solid var(--color-status-failed-border);
  border-radius: 5px;
  color: var(--color-status-failed);
  background: var(--color-status-failed-bg);
  font-size: 12px;
  line-height: 1.45;
}

.download-complete .actions {
  flex: 0 0 auto;
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 10px;
  padding: 8px 18px 10px;
  border-top: 1px solid var(--color-border);
  background: var(--color-dialog-footer-bg);
}

.download-complete .action-button {
  height: 32px;
  border: 1px solid var(--color-input-border);
  border-radius: 6px;
  color: var(--color-text-secondary);
  background: var(--color-input-bg);
  cursor: pointer;
  font-size: 13px;
  font-weight: 500;
  transition: border-color 0.15s ease, color 0.15s ease;
}

.download-complete .action-button:hover {
  color: var(--color-text);
  border-color: var(--color-primary);
}

.download-complete .action-button.primary {
  color: var(--color-text-secondary);
  border-color: var(--color-input-border);
  background: var(--color-input-bg);
}

.download-complete .action-button.primary:hover {
  color: var(--color-text);
  border-color: var(--color-primary);
}

@media (max-width: 560px) {
  .download-complete .summary,
  .download-complete .actions {
    grid-template-columns: 1fr;
  }
}
</style>

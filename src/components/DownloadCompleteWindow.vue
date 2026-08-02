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
  const panel = document.querySelector('.w-window') as HTMLElement | null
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
  <main class="w-window-wrap">
    <section v-if="task" class="w-window w-window--sm">
      <header class="w-header">
        <div class="w-heading">
          <div class="w-title" :title="task.filename">{{ task.filename }}</div>
          <div class="w-subtitle">下载完成 · {{ formatSize(task.downloaded_size) }}</div>
        </div>
      </header>

      <div class="w-body">
        <div class="done-art">
          <div class="big-info">
            <div class="size">{{ formatSize(task.downloaded_size) }}</div>
            <div class="sub">{{ task.downloaded_size }} 字节</div>
          </div>
        </div>

        <div class="w-field-block">
          <span>文件位置</span>
          <input class="w-control mono muted" :value="filePath" readonly :title="filePath" />
        </div>

        <div class="w-field-block">
          <span>地址</span>
          <input class="w-control mono muted" :value="task.url" readonly :title="task.url" />
        </div>

        <div v-if="error" class="w-error">{{ error }}</div>
      </div>

      <footer class="w-footer">
        <button class="w-btn w-btn--primary" type="button" @click="openFile">{{ isAudioFile || isVideoFile ? '播放' : '打开' }}</button>
        <button class="w-btn" type="button" @click="revealFile">打开文件夹</button>
        <button class="w-btn" type="button" @click="closeWindow">关闭</button>
      </footer>
    </section>

    <div v-else class="w-loading">{{ error || '正在读取下载结果...' }}</div>
  </main>
</template>

<style>
/* 样式统一在 src/styles/window.css（w- 体系）中维护 */
</style>

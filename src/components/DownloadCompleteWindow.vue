<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import type { TaskRow } from '../stores/download'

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
    await invoke('open_task_file', { taskId })
  } catch (e) {
    error.value = String(e)
  }
}

async function revealFile() {
  try {
    await invoke('reveal_task_file', { taskId })
  } catch (e) {
    error.value = String(e)
  }
}

function closeWindow() {
  void currentWindow.close()
}

onMounted(() => {
  void loadTask()
})
</script>

<template>
  <main class="download-complete">
    <section v-if="task" class="complete-panel">
      <header class="panel-header">
        <div class="done-mark" aria-hidden="true">✓</div>
        <div class="heading">
          <div class="eyebrow">下载完成</div>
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
        <button class="action-button primary" type="button" @click="openFile">打开</button>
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
  display: grid;
  place-items: center;
  overflow: hidden;
  padding: 14px;
  color: #f8fafc;
  background:
    linear-gradient(135deg, rgba(255, 138, 61, 0.16), transparent 34%),
    linear-gradient(215deg, rgba(45, 212, 191, 0.12), transparent 36%),
    linear-gradient(135deg, #10111d 0%, #171728 52%, #11131f 100%);
  font-family: "Aptos", "Segoe UI Variable", "Segoe UI", "Microsoft YaHei UI", sans-serif;
  font-size: 13px;
}

.download-complete .complete-panel,
.download-complete .loading {
  width: min(720px, 100%);
  max-height: 100%;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  border: 1px solid rgba(255, 255, 255, 0.13);
  border-radius: 10px;
  background: linear-gradient(145deg, rgba(255, 255, 255, 0.12), rgba(255, 255, 255, 0.055));
  box-shadow:
    0 24px 58px rgba(0, 0, 0, 0.38),
    inset 0 1px 0 rgba(255, 255, 255, 0.18);
}

.download-complete .loading {
  align-items: center;
  justify-content: center;
  height: 160px;
  color: rgba(255, 255, 255, 0.62);
}

.download-complete .panel-header {
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 16px 18px 12px;
  border-bottom: 1px solid rgba(255, 255, 255, 0.1);
  background: rgba(255, 255, 255, 0.04);
}

.download-complete .done-mark {
  width: 32px;
  height: 32px;
  display: grid;
  flex: 0 0 auto;
  place-items: center;
  border: 1px solid rgba(16, 185, 129, 0.34);
  border-radius: 8px;
  color: #bbf7d0;
  background: rgba(16, 185, 129, 0.16);
  font-size: 20px;
  font-weight: 900;
  line-height: 1;
}

.download-complete .heading {
  min-width: 0;
}

.download-complete .eyebrow {
  margin-bottom: 5px;
  color: rgba(255, 255, 255, 0.56);
  font-size: 12px;
  line-height: 1;
}

.download-complete .filename {
  min-width: 0;
  display: -webkit-box;
  overflow: hidden;
  color: #fff;
  font-size: 16px;
  font-weight: 760;
  line-height: 1.35;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  word-break: break-all;
}

.download-complete .body {
  min-height: 0;
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 12px;
  overflow-y: auto;
  padding: 14px 18px;
}

.download-complete .summary {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px;
}

.download-complete .metric {
  min-width: 0;
  display: grid;
  gap: 6px;
  padding: 11px 12px;
  border: 1px solid rgba(255, 255, 255, 0.1);
  border-radius: 7px;
  background: rgba(255, 255, 255, 0.055);
}

.download-complete .metric span,
.download-complete .field-block span {
  color: rgba(255, 255, 255, 0.5);
  font-size: 11px;
  line-height: 1;
}

.download-complete .metric strong {
  min-width: 0;
  overflow: hidden;
  color: #fff;
  font-family: "Cascadia Mono", Consolas, monospace;
  font-size: 13px;
  font-weight: 760;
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
  height: 34px;
  padding: 0 10px;
  overflow: hidden;
  border: 1px solid rgba(255, 255, 255, 0.14);
  border-radius: 5px;
  outline: none;
  color: rgba(255, 255, 255, 0.86);
  background: rgba(255, 255, 255, 0.07);
  font: 12px/34px "Cascadia Mono", Consolas, monospace;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.download-complete .error-box {
  padding: 9px 10px;
  border: 1px solid rgba(239, 68, 68, 0.34);
  border-radius: 5px;
  color: #fecaca;
  background: rgba(239, 68, 68, 0.12);
  font-size: 12px;
  line-height: 1.45;
}

.download-complete .actions {
  flex: 0 0 auto;
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 12px;
  padding: 14px 18px 16px;
  border-top: 1px solid rgba(255, 255, 255, 0.1);
  background: rgba(8, 10, 23, 0.42);
}

.download-complete .action-button {
  height: 36px;
  border: 1px solid rgba(255, 255, 255, 0.17);
  border-radius: 5px;
  color: rgba(255, 255, 255, 0.78);
  background: rgba(255, 255, 255, 0.075);
  cursor: pointer;
  font-size: 13px;
  font-weight: 650;
}

.download-complete .action-button:hover {
  color: #fff;
  background: rgba(255, 255, 255, 0.13);
}

.download-complete .action-button.primary {
  color: #fff;
  border-color: rgba(255, 255, 255, 0.2);
  background: linear-gradient(135deg, #ff8a3d, #f97316);
  box-shadow: 0 10px 24px rgba(255, 138, 61, 0.24);
}

@media (max-width: 560px) {
  .download-complete .summary,
  .download-complete .actions {
    grid-template-columns: 1fr;
  }
}
</style>

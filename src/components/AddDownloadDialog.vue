<script setup lang="ts">
import { ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { useDownloadStore } from '../stores/download'

const store = useDownloadStore()
const emit = defineEmits<{ close: [] }>()

const url = ref('')
const filename = ref('')
const savePath = ref('')
const loading = ref(false)
const error = ref('')

function detectName() {
  if (!filename.value) {
    const parts = url.value.split('/').pop()?.split('?')[0]
    if (parts) filename.value = parts
  }
}

async function submit() {
  if (!url.value) return
  loading.value = true; error.value = ''
  try {
    await invoke<{ size: number; mime_type: string | null }>('fetch_file_info', { url: url.value })
    if (!filename.value) {
      const parts = url.value.split('/').pop()?.split('?')[0] || 'download'
      filename.value = parts
    }
    await store.addTask(url.value, filename.value, savePath.value || '.')
    emit('close')
  } catch (e: any) {
    error.value = String(e)
  } finally { loading.value = false }
}
</script>

<template>
  <div class="overlay" @click.self="emit('close')">
    <div class="dialog">
      <div class="dialog-header">
        <svg class="dialog-header-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <path d="M21,15v4a2,2,0,0,1-2,2H5a2,2,0,0,1-2-2V15"/>
          <polyline points="7,10 12,15 17,10"/>
          <line x1="12" y1="15" x2="12" y2="3"/>
        </svg>
        <span>新建下载</span>
      </div>
      <div class="dialog-body">
        <div class="form-group">
          <label class="form-label">下载地址</label>
          <input v-model="url" class="form-input" placeholder="https://example.com/file.mp4" @input="detectName" autofocus />
        </div>
        <div class="form-group">
          <label class="form-label">文件名</label>
          <input v-model="filename" class="form-input" placeholder="自动识别或手动输入" />
        </div>
        <div class="form-group">
          <label class="form-label">保存路径</label>
          <input v-model="savePath" class="form-input" placeholder="默认保存到当前目录" />
        </div>
      </div>
      <div v-if="error" class="dialog-error">
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <circle cx="12" cy="12" r="10"/><line x1="12" y1="8" x2="12" y2="12"/><line x1="12" y1="16" x2="12.01" y2="16"/>
        </svg>
        {{ error }}
      </div>
      <div class="dialog-footer">
        <button class="btn btn-cancel" @click="emit('close')">取消</button>
        <button class="btn btn-primary" :disabled="loading || !url" @click="submit">
          <svg v-if="!loading" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <path d="M21,15v4a2,2,0,0,1-2,2H5a2,2,0,0,1-2-2V15"/>
            <polyline points="7,10 12,15 17,10"/>
            <line x1="12" y1="15" x2="12" y2="3"/>
          </svg>
          <svg v-else class="spinner" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <path d="M21,12a9,9,0,1,1-6.219-8.56"/>
          </svg>
          {{ loading ? '获取中...' : '开始下载' }}
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.overlay {
  position: fixed;
  inset: 0;
  background: rgba(0, 0, 0, 0.4);
  backdrop-filter: blur(8px);
  -webkit-backdrop-filter: blur(8px);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 100;
}
.dialog {
  background: rgba(255, 255, 255, 0.08);
  backdrop-filter: blur(24px);
  -webkit-backdrop-filter: blur(24px);
  border-radius: var(--radius-lg);
  border: 1px solid rgba(255, 255, 255, 0.1);
  box-shadow:
    0 25px 50px -12px rgba(0, 0, 0, 0.5),
    inset 0 1px 0 rgba(255, 255, 255, 0.1);
  width: 520px;
  overflow: hidden;
}
.dialog-header {
  padding: var(--spacing-4) var(--spacing-5);
  font-size: var(--font-size-md);
  font-weight: 600;
  border-bottom: 1px solid rgba(255, 255, 255, 0.08);
  display: flex;
  align-items: center;
  gap: var(--spacing-2);
  color: var(--color-text);
}
.dialog-header-icon {
  width: 18px;
  height: 18px;
  color: var(--color-primary);
}
.dialog-body {
  padding: var(--spacing-5);
  display: flex;
  flex-direction: column;
  gap: var(--spacing-4);
}
.form-group {
  display: flex;
  flex-direction: column;
  gap: var(--spacing-1);
}
.form-label {
  font-size: var(--font-size-xxs);
  font-weight: 600;
  color: var(--color-text-muted);
  text-transform: uppercase;
  letter-spacing: 0.8px;
}
.form-input {
  padding: var(--spacing-2) var(--spacing-3);
  border: 1px solid rgba(255, 255, 255, 0.1);
  border-radius: var(--radius-sm);
  font-size: var(--font-size-sm);
  background: rgba(255, 255, 255, 0.05);
  color: var(--color-text);
  transition: all 0.2s ease;
}
.form-input::placeholder {
  color: var(--color-text-muted);
}
.form-input:focus {
  outline: none;
  border-color: var(--color-primary);
  box-shadow: 0 0 0 3px rgba(255, 138, 61, 0.15);
  background: rgba(255, 255, 255, 0.08);
}
.dialog-error {
  margin: 0 var(--spacing-5);
  padding: var(--spacing-2) var(--spacing-3);
  background: rgba(239, 68, 68, 0.1);
  border: 1px solid rgba(239, 68, 68, 0.2);
  border-radius: var(--radius-sm);
  color: #f87171;
  font-size: var(--font-size-sm);
  display: flex;
  align-items: center;
  gap: var(--spacing-2);
}
.dialog-footer {
  padding: var(--spacing-4) var(--spacing-5);
  display: flex;
  justify-content: flex-end;
  gap: var(--spacing-2);
  border-top: 1px solid rgba(255, 255, 255, 0.08);
  background: rgba(255, 255, 255, 0.03);
}
.btn {
  padding: var(--spacing-2) var(--spacing-4);
  border: 1px solid rgba(255, 255, 255, 0.1);
  background: rgba(255, 255, 255, 0.05);
  border-radius: var(--radius-sm);
  cursor: pointer;
  font-size: var(--font-size-sm);
  color: var(--color-text-secondary);
  display: flex;
  align-items: center;
  gap: var(--spacing-1);
  transition: all 0.2s ease;
}
.btn:hover {
  background: rgba(255, 255, 255, 0.1);
  color: var(--color-text);
}
.btn:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}
.btn-cancel {
  border-color: transparent;
}
.btn-cancel:hover {
  background: rgba(255, 255, 255, 0.08);
}
.btn-primary {
  background: linear-gradient(135deg, var(--color-primary), var(--color-primary-hover));
  color: white;
  border-color: transparent;
  box-shadow: 0 4px 16px var(--color-primary-glow);
}
.btn-primary:hover:not(:disabled) {
  background: linear-gradient(135deg, var(--color-primary-hover), #ea580c);
  box-shadow: 0 6px 24px var(--color-primary-glow);
}
.spinner {
  animation: spin 1s linear infinite;
}
@keyframes spin {
  from { transform: rotate(0deg); }
  to { transform: rotate(360deg); }
}
</style>

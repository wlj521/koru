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
    const info = await invoke<{ size: number; mime_type: string | null }>('fetch_file_info', { url: url.value })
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
  <div class="dialog-overlay" @click.self="emit('close')">
    <div class="dialog">
      <div class="dialog-header">New Download</div>
      <div class="dialog-body">
        <label>URL</label>
        <input v-model="url" placeholder="https://..." @input="detectName" />
        <label>File Name</label>
        <input v-model="filename" placeholder="filename.mp4" />
        <label>Save to</label>
        <input v-model="savePath" placeholder="Download directory (default: current)" />
      </div>
      <div v-if="error" class="dialog-error">{{ error }}</div>
      <div class="dialog-footer">
        <button class="btn" @click="emit('close')">Cancel</button>
        <button class="btn btn-primary" :disabled="loading || !url" @click="submit">{{ loading ? 'Fetching...' : 'Download' }}</button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.dialog-overlay { position: fixed; inset: 0; background: rgba(0,0,0,0.4); display: flex; align-items: center; justify-content: center; z-index: 100; }
.dialog { background: var(--color-bg); border-radius: var(--radius-lg); width: 480px; box-shadow: 0 8px 32px rgba(0,0,0,0.2); }
.dialog-header { padding: var(--spacing-lg); font-size: var(--font-size-lg); font-weight: 600; border-bottom: 1px solid var(--color-border); }
.dialog-body { padding: var(--spacing-lg); display: flex; flex-direction: column; gap: var(--spacing-sm); }
.dialog-body label { font-size: var(--font-size-sm); color: var(--color-text-secondary); }
.dialog-body input { padding: 8px 12px; border: 1px solid var(--color-border); border-radius: var(--radius-sm); font-size: var(--font-size-base); background: var(--color-bg); color: var(--color-text); }
.dialog-body input:focus { outline: none; border-color: var(--color-primary); }
.dialog-error { padding: 0 var(--spacing-lg); color: var(--color-error); font-size: var(--font-size-sm); }
.dialog-footer { padding: var(--spacing-lg); display: flex; justify-content: flex-end; gap: var(--spacing-sm); border-top: 1px solid var(--color-border); }
.btn { padding: 6px 14px; border: 1px solid var(--color-border); background: var(--color-bg); border-radius: var(--radius-sm); cursor: pointer; font-size: var(--font-size-base); color: var(--color-text); }
.btn-primary { background: var(--color-primary); color: white; border-color: var(--color-primary); }
.btn-primary:hover { background: var(--color-primary-hover); }
.btn-primary:disabled { opacity: 0.5; cursor: not-allowed; }
</style>

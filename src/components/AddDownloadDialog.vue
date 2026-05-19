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
.dialog { background: #ffffff; border-radius: 8px; width: 480px; max-height: 90vh; overflow-y: auto; box-shadow: 0 8px 32px rgba(0,0,0,0.2); display: flex; flex-direction: column; }
.dialog-header { padding: 16px; font-size: 15px; font-weight: 600; border-bottom: 1px solid #d4d4d4; color: #1a1a1a; }
.dialog-body { padding: 16px; display: flex; flex-direction: column; gap: 8px; }
.dialog-body label { font-size: 12px; color: #666666; }
.dialog-body input { padding: 8px 12px; border: 1px solid #d4d4d4; border-radius: 3px; font-size: 13px; background: #ffffff; color: #1a1a1a; }
.dialog-body input:focus { outline: none; border-color: #d94526; }
.dialog-error { padding: 0 16px; color: #ef4444; font-size: 12px; }
.dialog-footer { padding: 16px; display: flex; justify-content: flex-end; gap: 8px; border-top: 1px solid #d4d4d4; }
.btn { padding: 6px 14px; border: 1px solid #d4d4d4; background: #ffffff; border-radius: 3px; cursor: pointer; font-size: 13px; color: #1a1a1a; }
.btn:hover { background: #f5f5f5; }
.btn-primary { background: #d94526; color: white; border-color: #d94526; }
.btn-primary:hover { background: #c03a1f; }
.btn-primary:disabled { opacity: 0.5; cursor: not-allowed; }
</style>

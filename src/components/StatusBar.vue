<script setup lang="ts">
import { useDownloadStore } from '../stores/download'
import { invoke } from '@tauri-apps/api/core'
import { ref, onMounted } from 'vue'

const store = useDownloadStore()
const ffmpegOk = ref(false)

onMounted(async () => {
  try { ffmpegOk.value = await invoke<boolean>('check_ffmpeg') } catch {}
})

function countByStatus(status: string) {
  return store.tasks.filter(t => t.status.toLowerCase() === status).length
}
</script>

<template>
  <div class="statusbar">
    <span>{{ store.tasks.length }} tasks</span>
    <span v-if="countByStatus('downloading')" class="stat">/ {{ countByStatus('downloading') }} downloading</span>
    <span v-if="countByStatus('completed')" class="stat">/ {{ countByStatus('completed') }} done</span>
    <span class="spacer"></span>
    <span class="ffmpeg-status" :class="{ ok: ffmpegOk }">
      ffmpeg: {{ ffmpegOk ? 'available' : 'not found' }}
    </span>
  </div>
</template>

<style scoped>
.statusbar { height: var(--statusbar-height); background: var(--color-bg-secondary); border-top: 1px solid var(--color-border); display: flex; align-items: center; padding: 0 var(--spacing-md); font-size: var(--font-size-sm); color: var(--color-text-secondary); gap: 4px; }
.spacer { flex: 1; }
.stat { color: var(--color-text-disabled); }
.ffmpeg-status { color: var(--color-error); }
.ffmpeg-status.ok { color: var(--color-success); }
</style>

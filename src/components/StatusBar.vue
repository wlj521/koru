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
  <span>{{ store.tasks.length }} 个任务</span>
  <span v-if="countByStatus('downloading')" class="stat">/ {{ countByStatus('downloading') }} 个下载中</span>
  <span v-if="countByStatus('completed')" class="stat">/ {{ countByStatus('completed') }} 个完成</span>
  <span class="spacer"></span>
  <span class="ffmpeg-ok" :class="{ ok: ffmpegOk }">&#10003; ffmpeg {{ ffmpegOk ? '可用' : '未找到' }}</span>
</template>

<style scoped>
.statusbar {
  height: 100%;
  display: flex;
  align-items: center;
  padding: 0 20px;
  font-size: 12px;
  color: rgba(255, 255, 255, 0.5);
  gap: 12px;
}
.spacer { flex: 1; }
.stat { color: rgba(255, 255, 255, 0.35); }
.ffmpeg-ok {
  color: rgba(255, 255, 255, 0.5);
}
.ffmpeg-ok.ok {
  color: #10b981;
  font-weight: 500;
}
</style>

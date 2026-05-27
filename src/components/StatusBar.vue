<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { useDownloadStore } from '../stores/download'

const store = useDownloadStore()
const ffmpegStatus = ref<'checking' | 'ok' | 'missing' | 'preview'>('checking')

onMounted(async () => {
  if (store.isPreviewMode) {
    ffmpegStatus.value = 'preview'
    return
  }

  try {
    ffmpegStatus.value = await invoke<boolean>('check_ffmpeg') ? 'ok' : 'missing'
  } catch {
    ffmpegStatus.value = 'missing'
  }
})

function ffmpegText() {
  if (ffmpegStatus.value === 'ok') return 'ffmpeg 可用'
  if (ffmpegStatus.value === 'preview') return '前端预览'
  if (ffmpegStatus.value === 'missing') return 'ffmpeg 未找到'
  return 'ffmpeg 检测中'
}
</script>

<template>
  <div class="statusbar">
    <span class="status-item strong">{{ store.stats.total }} 个任务</span>
    <span v-if="store.stats.downloading" class="status-item">{{ store.stats.downloading }} 个下载中</span>
    <span v-if="store.stats.paused" class="status-item">{{ store.stats.paused }} 个暂停</span>
    <span v-if="store.stats.failed" class="status-item danger">{{ store.stats.failed }} 个失败</span>
    <span class="spacer"></span>
    <span class="status-item selected">{{ store.selectedTask ? store.selectedTask.filename : '未选择任务' }}</span>
    <span class="ffmpeg" :class="ffmpegStatus">
      <span class="ffmpeg-dot"></span>
      {{ ffmpegText() }}
    </span>
  </div>
</template>

<style scoped>
.statusbar {
  height: 100%;
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 0 15px;
  color: var(--color-text-muted);
  font-size: 12px;
}

.status-item {
  white-space: nowrap;
}

.status-item.strong {
  color: var(--color-text-secondary);
  font-weight: 800;
}

.status-item.danger {
  color: var(--color-status-failed);
}

.status-item.selected {
  min-width: 0;
  max-width: 360px;
  overflow: hidden;
  text-overflow: ellipsis;
  color: var(--color-text-muted);
}

.spacer {
  flex: 1;
}

.ffmpeg {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  color: var(--color-text-secondary);
  white-space: nowrap;
}

.ffmpeg-dot {
  width: 7px;
  height: 7px;
  border-radius: 999px;
  background: var(--color-warning);
  box-shadow: 0 0 12px var(--color-warning-glow);
}

.ffmpeg.ok {
  color: var(--color-success);
}

.ffmpeg.ok .ffmpeg-dot {
  background: var(--color-success);
  box-shadow: 0 0 12px var(--color-success);
}

.ffmpeg.missing {
  color: var(--color-status-failed);
}

.ffmpeg.missing .ffmpeg-dot {
  background: var(--color-error);
  box-shadow: 0 0 12px var(--color-error);
}

.ffmpeg.preview {
  color: var(--color-accent-teal);
}

.ffmpeg.preview .ffmpeg-dot {
  background: var(--color-accent-teal);
  box-shadow: 0 0 12px var(--color-accent-teal);
}
</style>

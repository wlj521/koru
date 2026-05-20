<script setup lang="ts">
import { computed } from 'vue'
import { useDownloadStore } from '../stores/download'
import DownloadRow from './DownloadRow.vue'

const store = useDownloadStore()

const filterLabel = computed(() => {
  const labels: Record<string, string> = {
    all: '全部任务',
    downloading: '下载中',
    completed: '已完成',
    paused: '已暂停',
    failed: '失败',
  }
  return labels[store.filter] || '全部任务'
})

const subtitle = computed(() => {
  const total = store.tasks.length
  const downloading = store.tasks.filter(t => t.status.toLowerCase() === 'downloading').length
  const completed = store.tasks.filter(t => t.status.toLowerCase() === 'completed').length
  const parts = [`${total} 个下载任务`]
  if (downloading) parts.push(`${downloading} 个下载中`)
  if (completed) parts.push(`${completed} 个已完成`)
  return parts.join(' · ')
})
</script>

<template>
  <div class="content">
    <div class="content-header">
      <div>
        <div class="content-title">{{ filterLabel }}</div>
        <div class="content-subtitle">{{ subtitle }}</div>
      </div>
    </div>

    <div class="table-container">
      <div class="table-header">
        <span class="th-name">文件名</span>
        <span class="th-size">大小</span>
        <span class="th-status">状态</span>
        <span class="th-speed">速度</span>
        <span class="th-remaining">剩余</span>
      </div>

      <DownloadRow v-for="(task, i) in store.filteredTasks" :key="task.id" :task="task" :index="i" />

      <div v-if="store.filteredTasks.length === 0" class="empty">
        <svg class="empty-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
          <path d="M21,15v4a2,2,0,0,1-2,2H5a2,2,0,0,1-2-2V15"/>
          <polyline points="7,10 12,15 17,10"/>
          <line x1="12" y1="15" x2="12" y2="3"/>
        </svg>
        <span>暂无下载任务</span>
      </div>
    </div>
  </div>
</template>

<style scoped>
.content {
  flex: 1;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}
.content-header {
  padding: 4px 4px 16px;
}
.content-title {
  font-size: 20px;
  font-weight: 700;
  color: #ffffff;
  letter-spacing: -0.3px;
}
.content-subtitle {
  font-size: 12px;
  color: rgba(255, 255, 255, 0.5);
  margin-top: 2px;
}
.table-container {
  flex: 1;
  overflow-y: auto;
  padding: 0 4px 4px;
}
.table-header {
  display: flex;
  padding: 10px 14px;
  font-size: 10px;
  font-weight: 600;
  text-transform: uppercase;
  letter-spacing: 0.8px;
  color: rgba(255, 255, 255, 0.35);
  gap: 14px;
}
.th-name { flex: 1; min-width: 200px; }
.th-size { width: 60px; text-align: right; }
.th-status { width: 80px; }
.th-speed { width: 80px; }
.th-remaining { width: 70px; }
.empty {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  height: 100%;
  color: rgba(255, 255, 255, 0.3);
  gap: 12px;
}
.empty-icon {
  width: 48px;
  height: 48px;
  opacity: 0.3;
}
.empty span {
  font-size: 12px;
}
</style>

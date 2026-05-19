<script setup lang="ts">
import { computed } from 'vue'
import { useDownloadStore } from '../stores/download'
import DownloadRow from './DownloadRow.vue'

const store = useDownloadStore()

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
      <div class="content-title">全部任务</div>
      <div class="content-subtitle">{{ subtitle }}</div>
    </div>
    <div class="table-header">
      <span class="th-name">文件名</span>
      <span class="th-size">大小</span>
      <span class="th-status">状态</span>
      <span class="th-speed">传输速度</span>
      <span class="th-remaining">剩余时间</span>
    </div>
    <div class="table-body">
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
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  padding: var(--spacing-3);
}
.content-header {
  padding: 8px 16px 16px;
}
.content-title {
  font-size: 20px;
  font-weight: 700;
  color: #ffffff;
  letter-spacing: -0.3px;
}
.content-subtitle {
  font-size: var(--font-size-sm);
  color: rgba(255, 255, 255, 0.5);
  margin-top: 2px;
}
.table-header {
  display: flex;
  padding: 10px 16px;
  font-size: var(--font-size-xxs);
  font-weight: 600;
  color: rgba(255, 255, 255, 0.35);
  text-transform: uppercase;
  letter-spacing: 0.8px;
  gap: 14px;
  position: sticky;
  top: 0;
  z-index: 10;
  background: rgba(15, 15, 26, 0.6);
  backdrop-filter: blur(12px);
  -webkit-backdrop-filter: blur(12px);
  border-bottom: 1px solid rgba(255, 255, 255, 0.06);
}
.th-name { flex: 1; min-width: 200px; }
.th-size { width: 60px; text-align: right; }
.th-status { width: 80px; }
.th-speed { width: 80px; }
.th-remaining { width: 70px; }
.table-body {
  flex: 1;
  overflow-y: auto;
}
.empty {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  height: 100%;
  color: rgba(255, 255, 255, 0.3);
  gap: var(--spacing-3);
}
.empty-icon {
  width: 48px;
  height: 48px;
  opacity: 0.3;
}
.empty span {
  font-size: var(--font-size-sm);
}
</style>

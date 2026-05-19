<script setup lang="ts">
import { useDownloadStore } from '../stores/download'
import DownloadRow from './DownloadRow.vue'

const store = useDownloadStore()
</script>

<template>
  <div class="content">
    <div class="table-header">
      <span class="th-name">文件名</span>
      <span class="th-size">大小</span>
      <span class="th-status">状态</span>
      <span class="th-remaining">剩余时间</span>
      <span class="th-speed">传输速度</span>
      <span class="th-last">最后连接</span>
      <span class="th-desc">描述</span>
    </div>
    <div class="table-body">
      <DownloadRow v-for="task in store.filteredTasks" :key="task.id" :task="task" />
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
  background: var(--color-bg);
}
.table-header {
  display: flex;
  padding: var(--spacing-2) var(--spacing-3);
  gap: var(--spacing-2);
  font-size: var(--font-size-xs);
  font-weight: 600;
  color: var(--color-text-muted);
  text-transform: uppercase;
  letter-spacing: 0.5px;
  border-bottom: 1px solid var(--color-border);
  background: var(--color-bg-surface);
  position: sticky;
  top: 0;
  z-index: 1;
}
.th-name { flex: 1; min-width: 200px; }
.th-size { width: 80px; text-align: right; }
.th-status { width: 72px; }
.th-remaining { width: 80px; }
.th-speed { width: 90px; }
.th-last { width: 100px; }
.th-desc { width: 100px; }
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
  color: var(--color-text-muted);
  gap: var(--spacing-3);
}
.empty-icon {
  width: 40px;
  height: 40px;
  opacity: 0.4;
}
.empty span {
  font-size: var(--font-size-sm);
}
</style>

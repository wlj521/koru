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
      <div v-if="store.filteredTasks.length === 0" class="empty">暂无下载任务</div>
    </div>
  </div>
</template>

<style scoped>
.content { flex: 1; overflow-y: auto; display: flex; flex-direction: column; }
.table-header { display: flex; padding: 6px 12px; gap: 8px; font-size: 12px; color: #666; border-bottom: 1px solid #d4d4d4; background: #f8f8f8; font-weight: 500; }
.th-name { flex: 1; min-width: 200px; }
.th-size { width: 90px; }
.th-status { width: 80px; }
.th-remaining { width: 90px; }
.th-speed { width: 100px; }
.th-last { width: 120px; }
.th-desc { width: 120px; }
.table-body { flex: 1; overflow-y: auto; }
.empty { display: flex; align-items: center; justify-content: center; height: 100%; color: #999; font-size: 14px; }
</style>

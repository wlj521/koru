<script setup lang="ts">
import { computed } from 'vue'
import { useDownloadStore } from '../stores/download'
import DownloadRow from './DownloadRow.vue'

const store = useDownloadStore()

const filterLabel = computed(() => {
  const labels: Record<string, string> = {
    all: '全部任务',
    archive: '压缩文件',
    document: '文档',
    music: '音乐',
    program: '程序',
    video: '视频',
    image: '图片',
    unfinished: '未完成',
    completed: '已完成',
    site: '站点抓取方案',
    queue: '队列',
    failed: '失败',
    paused: '已暂停',
    downloading: '下载中',
  }
  return labels[store.filter] || '全部任务'
})

const subtitle = computed(() => {
  const parts = [`${store.stats.total} 个下载任务`]
  if (store.stats.downloading) parts.push(`${store.stats.downloading} 个下载中`)
  if (store.stats.completed) parts.push(`${store.stats.completed} 个已完成`)
  return parts.join(' · ')
})
</script>

<template>
  <div class="download-table">
    <header class="content-header">
      <h1>{{ filterLabel }}</h1>
      <p>{{ subtitle }}</p>
    </header>

    <div class="table-header" aria-hidden="true">
      <span class="th-name">文件名</span>
      <span class="th-size">大小</span>
      <span class="th-status">状态</span>
      <span class="th-speed">速度</span>
      <span class="th-remaining">剩余</span>
    </div>

    <div class="table-body">
      <DownloadRow
        v-for="(task, i) in store.filteredTasks"
        :key="task.id"
        :task="task"
        :index="i"
        :selected="store.selectedTaskId === task.id"
        @select="store.selectTask(task.id)"
      />

      <div v-if="store.filteredTasks.length === 0" class="empty">
        <span>当前分类没有任务</span>
      </div>
    </div>
  </div>
</template>

<style scoped>
.download-table {
  min-width: 0;
  flex: 1;
  display: flex;
  flex-direction: column;
  padding: 4px 4px 0;
}

.content-header {
  padding: 2px 0 24px;
}

.content-header h1 {
  color: white;
  font-size: 11px;
  font-weight: 400;
  line-height: 1.15;
}

.content-header p {
  margin-top: 8px;
  color: var(--color-text-muted);
  font-size: 11px;
  font-weight: 400;
}

.table-header {
  display: grid;
  grid-template-columns: minmax(280px, 1fr) 76px 92px 84px 88px;
  gap: 14px;
  padding: 0 20px 12px;
  color: var(--color-text-muted);
  font-size: 11px;
  font-weight: 400;
}

.th-size,
.th-speed,
.th-remaining {
  text-align: right;
}

.table-body {
  min-height: 0;
  flex: 1;
  overflow-y: auto;
  padding: 0 4px 8px 0;
}

.empty {
  min-height: 260px;
  display: flex;
  align-items: center;
  justify-content: center;
  color: var(--color-text-muted);
  font-size: 11px;
}

@media (max-width: 1180px) {
  .table-header {
    grid-template-columns: minmax(260px, 1fr) 76px 92px;
  }

  .th-speed,
  .th-remaining {
    display: none;
  }
}
</style>

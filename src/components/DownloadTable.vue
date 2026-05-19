<script setup lang="ts">
import { useDownloadStore } from '../stores/download'
import DownloadRow from './DownloadRow.vue'

const store = useDownloadStore()
</script>

<template>
  <div class="content">
    <div class="table-header">
      <span class="th-status"></span>
      <span class="th-name">File Name</span>
      <span class="th-progress">Progress</span>
      <span class="th-action"></span>
    </div>
    <div class="table-body">
      <DownloadRow v-for="task in store.filteredTasks" :key="task.id" :task="task" />
      <div v-if="store.filteredTasks.length === 0" class="empty">No downloads</div>
    </div>
  </div>
</template>

<style scoped>
.content { flex: 1; overflow-y: auto; display: flex; flex-direction: column; }
.table-header { display: flex; padding: 6px var(--spacing-md); gap: var(--spacing-md); font-size: var(--font-size-sm); color: var(--color-text-secondary); border-bottom: 1px solid var(--color-border); background: var(--color-bg-secondary); }
.th-status { width: 28px; }
.th-name { flex: 1; }
.th-progress { width: 160px; }
.th-action { width: 24px; }
.table-body { flex: 1; overflow-y: auto; }
.empty { display: flex; align-items: center; justify-content: center; height: 100%; color: var(--color-text-disabled); font-size: var(--font-size-lg); }
</style>

<script setup lang="ts">
import { useDownloadStore } from '../stores/download'

const store = useDownloadStore()
const categories = [
  { key: 'all', label: '全部任务' },
  { key: 'downloading', label: '下载中' },
  { key: 'completed', label: '已完成' },
  { key: 'paused', label: '已暂停' },
  { key: 'failed', label: '失败' },
]
</script>

<template>
  <div class="sidebar">
    <div class="sidebar-header">分类</div>
    <div class="tree-root">
      <div
        v-for="cat in categories"
        :key="cat.key"
        class="tree-item"
        :class="{ active: store.filter === cat.key }"
        @click="store.setFilter(cat.key)"
      >
        <svg class="tree-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <path v-if="cat.key === 'all'" d="M3,7v10a2,2,0,0,0,2,2H19a2,2,0,0,0,2-2V9a2,2,0,0,0-2-2H7l-2-2H5A2,2,0,0,0,3,7Z"/>
          <path v-else-if="cat.key === 'downloading'" d="M21,15v4a2,2,0,0,1-2,2H5a2,2,0,0,1-2-2V15m4-4,4,4,4-4m-4,4V3"/>
          <path v-else-if="cat.key === 'completed'" d="M22,11.08V12a10,10,0,1,1-5.93-9.14"/>
          <polyline v-else-if="cat.key === 'completed'" points="22,4 12,14.01 9,11.01"/>
          <rect v-else-if="cat.key === 'paused'" x="6" y="4" width="4" height="16"/>
          <rect v-else-if="cat.key === 'paused'" x="14" y="4" width="4" height="16"/>
          <circle v-else-if="cat.key === 'failed'" cx="12" cy="12" r="10"/>
          <line v-else-if="cat.key === 'failed'" x1="15" y1="9" x2="9" y2="15"/>
          <line v-else-if="cat.key === 'failed'" x1="9" y1="9" x2="15" y2="15"/>
        </svg>
        <span class="tree-label">{{ cat.label }}</span>
        <span class="tree-count">{{ store.tasks.filter(t => cat.key === 'all' || t.status.toLowerCase() === cat.key).length }}</span>
      </div>
    </div>
  </div>
</template>

<style scoped>
.sidebar { width: 180px; background: #f5f5f5; border-right: 1px solid #d4d4d4; overflow-y: auto; display: flex; flex-direction: column; }
.sidebar-header { padding: 10px 12px; font-size: 12px; font-weight: 600; color: #666; text-transform: uppercase; letter-spacing: 0.5px; border-bottom: 1px solid #d4d4d4; }
.tree-root { padding: 4px 0; flex: 1; }
.tree-item { display: flex; align-items: center; padding: 6px 12px; cursor: pointer; gap: 8px; font-size: 13px; color: #333; }
.tree-item:hover { background: #e8e8e8; }
.tree-item.active { background: #fdf0ed; color: #d94526; font-weight: 500; }
.tree-icon { width: 16px; height: 16px; flex-shrink: 0; }
.tree-label { flex: 1; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.tree-count { font-size: 11px; color: #999; min-width: 20px; text-align: right; }
.tree-item.active .tree-count { color: #d94526; }
</style>

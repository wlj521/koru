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

function getCount(cat: { key: string }) {
  if (cat.key === 'all') return store.tasks.length
  return store.tasks.filter(t => t.status.toLowerCase() === cat.key).length
}
</script>

<template>
  <div class="sidebar">
    <div class="sidebar-header">
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
        <path d="M22,19a2,2,0,0,1-2,2H4a2,2,0,0,1-2-2V5A2,2,0,0,1,4,3H9l2,3h9a2,2,0,0,1,2,2Z"/>
      </svg>
      分类
    </div>
    <div class="sidebar-list">
      <div
        v-for="cat in categories"
        :key="cat.key"
        class="sidebar-item"
        :class="{ active: store.filter === cat.key }"
        @click="store.setFilter(cat.key)"
      >
        <div class="sidebar-item-left">
          <span class="sidebar-dot" :class="cat.key"></span>
          <span>{{ cat.label }}</span>
        </div>
        <span class="sidebar-count">{{ getCount(cat) }}</span>
      </div>
    </div>
  </div>
</template>

<style scoped>
.sidebar {
  height: 100%;
  display: flex;
  flex-direction: column;
  padding: 16px;
}
.sidebar-header {
  padding: 4px 4px 12px;
  font-size: 10px;
  font-weight: 600;
  text-transform: uppercase;
  letter-spacing: 1px;
  color: rgba(255, 255, 255, 0.4);
  display: flex;
  align-items: center;
  gap: 6px;
}
.sidebar-header svg {
  width: 12px;
  height: 12px;
}
.sidebar-list {
  padding: 4px 0;
  flex: 1;
  overflow-y: auto;
}
.sidebar-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 10px 12px;
  border-radius: 10px;
  cursor: pointer;
  font-size: 13px;
  font-weight: 500;
  color: rgba(255, 255, 255, 0.6);
  transition: all 0.15s ease;
  margin-bottom: 2px;
}
.sidebar-item:hover {
  background: rgba(255, 255, 255, 0.08);
  color: #ffffff;
}
.sidebar-item.active {
  background: linear-gradient(135deg, rgba(255, 138, 61, 0.2), rgba(139, 92, 246, 0.15));
  color: #ffffff;
  border: 1px solid rgba(255, 138, 61, 0.2);
}
.sidebar-item-left {
  display: flex;
  align-items: center;
  gap: 10px;
}
.sidebar-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
}
.sidebar-dot.all { background: rgba(255, 255, 255, 0.3); }
.sidebar-dot.downloading { background: #3b82f6; box-shadow: 0 0 8px rgba(59, 130, 246, 0.6); }
.sidebar-dot.completed { background: #10b981; box-shadow: 0 0 8px rgba(16, 185, 129, 0.6); }
.sidebar-dot.paused { background: #f59e0b; box-shadow: 0 0 8px rgba(245, 158, 11, 0.6); }
.sidebar-dot.failed { background: #ef4444; box-shadow: 0 0 8px rgba(239, 68, 68, 0.6); }
.sidebar-count {
  font-family: 'JetBrains Mono', monospace;
  font-size: 11px;
  color: rgba(255, 255, 255, 0.35);
  background: rgba(255, 255, 255, 0.06);
  padding: 2px 8px;
  border-radius: 10px;
}
.sidebar-item.active .sidebar-count {
  background: rgba(255, 255, 255, 0.15);
  color: #ffffff;
}
</style>

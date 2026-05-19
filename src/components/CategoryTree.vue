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
      <svg class="sidebar-header-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
        <path d="M22,19a2,2,0,0,1-2,2H4a2,2,0,0,1-2-2V5A2,2,0,0,1,4,3H9l2,3h9a2,2,0,0,1,2,2Z"/>
      </svg>
      <span>分类</span>
    </div>
    <div class="tree">
      <div
        v-for="cat in categories"
        :key="cat.key"
        class="tree-item"
        :class="{ active: store.filter === cat.key }"
        @click="store.setFilter(cat.key)"
      >
        <div class="tree-item-dot" :class="cat.key"></div>
        <span class="tree-item-label">{{ cat.label }}</span>
        <span class="tree-item-count">{{ getCount(cat) }}</span>
      </div>
    </div>
  </div>
</template>

<style scoped>
.sidebar {
  width: var(--sidebar-width);
  background: var(--color-bg-surface);
  border-right: 1px solid var(--color-border);
  display: flex;
  flex-direction: column;
}
.sidebar-header {
  padding: var(--spacing-3) var(--spacing-3) var(--spacing-2);
  font-size: var(--font-size-xs);
  font-weight: 600;
  color: var(--color-text-muted);
  text-transform: uppercase;
  letter-spacing: 0.8px;
  display: flex;
  align-items: center;
  gap: var(--spacing-1);
  border-bottom: 1px solid var(--color-border);
}
.sidebar-header-icon {
  width: 14px;
  height: 14px;
}
.tree {
  padding: var(--spacing-1) 0;
  flex: 1;
  overflow-y: auto;
}
.tree-item {
  display: flex;
  align-items: center;
  padding: var(--spacing-2) var(--spacing-3);
  cursor: pointer;
  gap: var(--spacing-2);
  font-size: var(--font-size-sm);
  color: var(--color-text-secondary);
  transition: all 0.1s ease;
  border-left: 2px solid transparent;
}
.tree-item:hover {
  background: var(--color-bg-hover);
  color: var(--color-text);
}
.tree-item.active {
  background: var(--color-primary-light);
  color: var(--color-primary);
  border-left-color: var(--color-primary);
  font-weight: 500;
}
.tree-item-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  flex-shrink: 0;
}
.tree-item-dot.all { background: var(--color-text-muted); }
.tree-item-dot.downloading { background: var(--color-info); }
.tree-item-dot.completed { background: var(--color-success); }
.tree-item-dot.paused { background: var(--color-warning); }
.tree-item-dot.failed { background: var(--color-error); }
.tree-item-label {
  flex: 1;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.tree-item-count {
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
  font-family: var(--font-mono);
  min-width: 16px;
  text-align: right;
}
.tree-item.active .tree-item-count {
  color: var(--color-primary);
}
</style>

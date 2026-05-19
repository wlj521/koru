<script setup lang="ts">
import { useDownloadStore } from '../stores/download'

const store = useDownloadStore()
const categories = [
  { key: 'all', label: 'All', icon: '📋' },
  { key: 'downloading', label: 'Downloading', icon: '⬇️' },
  { key: 'completed', label: 'Completed', icon: '✅' },
  { key: 'paused', label: 'Paused', icon: '⏸️' },
  { key: 'failed', label: 'Failed', icon: '❌' },
]
</script>

<template>
  <div class="sidebar">
    <div class="sidebar-header">Downloads</div>
    <div
      v-for="cat in categories"
      :key="cat.key"
      class="category-item"
      :class="{ active: store.filter === cat.key }"
      @click="store.setFilter(cat.key)"
    >
      <span class="cat-icon">{{ cat.icon }}</span>
      <span class="cat-label">{{ cat.label }}</span>
      <span class="cat-count">{{ store.tasks.filter(t => cat.key === 'all' || t.status.toLowerCase() === cat.key).length }}</span>
    </div>
  </div>
</template>

<style scoped>
.sidebar { width: var(--sidebar-width); background: var(--color-bg-secondary); border-right: 1px solid var(--color-border); overflow-y: auto; }
.sidebar-header { padding: var(--spacing-md); font-size: var(--font-size-sm); font-weight: 600; color: var(--color-text-secondary); text-transform: uppercase; letter-spacing: 0.5px; }
.category-item { display: flex; align-items: center; padding: 8px var(--spacing-md); cursor: pointer; gap: var(--spacing-sm); }
.category-item:hover { background: var(--color-bg-tertiary); }
.category-item.active { background: var(--color-primary-light); color: var(--color-primary); }
.cat-icon { font-size: 14px; width: 20px; text-align: center; }
.cat-label { flex: 1; font-size: var(--font-size-base); }
.cat-count { font-size: var(--font-size-sm); color: var(--color-text-disabled); }
</style>

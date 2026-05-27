<script setup lang="ts">
import { ref } from 'vue'
import { useDownloadStore } from '../stores/download'

const store = useDownloadStore()
const expandedKeys = ref<Set<string>>(new Set(['all']))

type TreeNode = {
  key: string
  label: string
  icon: string
  children?: TreeNode[]
}

const tree: TreeNode[] = [
  {
    key: 'all',
    label: '全部任务',
    icon: 'folder',
    children: [
      { key: 'archive', label: '压缩文件', icon: 'archive' },
      { key: 'document', label: '文档', icon: 'document' },
      { key: 'music', label: '音乐', icon: 'music' },
      { key: 'program', label: '程序', icon: 'program' },
      { key: 'video', label: '视频', icon: 'video' },
    ],
  },
  { key: 'unfinished', label: '未完成', icon: 'download' },
  { key: 'completed', label: '已完成', icon: 'done' },
  { key: 'site', label: '站点抓取方案', icon: 'site' },
  { key: 'queue', label: '队列', icon: 'queue' },
]

function isActive(key: string) {
  return store.filter === key
}

function setFilter(key: string) {
  store.setFilter(key)
}

function isExpanded(key: string) {
  return expandedKeys.value.has(key)
}

function toggleNode(key: string) {
  const next = new Set(expandedKeys.value)
  if (next.has(key)) {
    next.delete(key)
  } else {
    next.add(key)
  }
  expandedKeys.value = next
}
</script>

<template>
  <nav class="category-panel">
    <div class="panel-title">
      <span>分类</span>
    </div>

    <ul class="tree-list">
      <li v-for="node in tree" :key="node.key" class="tree-node">
        <div
          class="tree-item"
          :class="{ active: isActive(node.key) }"
          @click="setFilter(node.key)"
        >
          <button
            v-if="node.children"
            type="button"
            class="expander"
            :title="isExpanded(node.key) ? '收起' : '展开'"
            @click.stop="toggleNode(node.key)"
          >
            {{ isExpanded(node.key) ? '−' : '+' }}
          </button>
          <span v-else class="expander-placeholder"></span>
          <span class="node-icon" :class="node.icon" aria-hidden="true"></span>
          <span class="node-label">{{ node.label }}</span>
          <span class="node-count">{{ store.countByFilter(node.key) }}</span>
        </div>

        <ul v-if="node.children && isExpanded(node.key)" class="tree-children">
          <li v-for="child in node.children" :key="child.key" class="tree-node child">
            <div
              class="tree-item child-item"
              :class="{ active: isActive(child.key) }"
              @click="setFilter(child.key)"
            >
              <span class="branch"></span>
              <span class="node-icon" :class="child.icon" aria-hidden="true"></span>
              <span class="node-label">{{ child.label }}</span>
              <span class="node-count">{{ store.countByFilter(child.key) }}</span>
            </div>
          </li>
        </ul>
      </li>
    </ul>
  </nav>
</template>

<style scoped>
.category-panel {
  height: 100%;
  padding: 10px 8px;
  color: var(--color-text-secondary);
}

.panel-title {
  height: 30px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 5px 7px;
  color: var(--color-text);
  font-size: 11px;
  font-weight: 400;
  border-bottom: 1px solid var(--color-border);
}

.panel-close {
  width: 22px;
  height: 22px;
  border: 0;
  border-radius: 4px;
  color: var(--color-text-muted);
  background: transparent;
  cursor: pointer;
  font-size: 18px;
  line-height: 1;
}

.panel-close:hover {
  color: var(--color-text);
  background: var(--color-panel-hover);
}

.tree-list,
.tree-children {
  list-style: none;
}

.tree-list {
  padding-top: 10px;
}

.tree-node {
  position: relative;
}

.tree-children {
  position: relative;
  margin-left: 18px;
  padding-left: 10px;
}

.tree-children::before {
  content: '';
  position: absolute;
  top: 0;
  bottom: 11px;
  left: 0;
  width: 1px;
  background: var(--color-border);
}

.tree-item {
  width: 100%;
  height: 28px;
  display: grid;
  grid-template-columns: 18px 22px minmax(0, 1fr) auto;
  align-items: center;
  gap: 4px;
  border: 1px solid transparent;
  border-radius: 4px;
  color: var(--color-text-secondary);
  background: transparent;
  cursor: pointer;
  text-align: left;
  transition: background 0.12s ease, color 0.12s ease, border-color 0.12s ease;
}

.tree-item:hover {
  color: var(--color-text);
  background: var(--color-panel-hover);
}

.tree-item.active {
  color: var(--color-text);
  background: var(--color-active-sidebar-bg);
  border-color: var(--color-active-sidebar-border);
}

.child-item {
  grid-template-columns: 14px 22px minmax(0, 1fr) auto;
}

.expander {
  width: 14px;
  height: 14px;
  display: inline-grid;
  place-items: center;
  justify-self: center;
  border: 1px solid var(--color-border);
  border-radius: 2px;
  color: var(--color-text-muted);
  background: var(--color-panel);
  font-family: var(--font-mono);
  font-size: 11px;
  line-height: 1;
  cursor: pointer;
}

.expander:hover {
  color: var(--color-text);
  border-color: var(--color-border-strong);
  background: var(--color-panel-hover);
}

.expander-placeholder {
  width: 14px;
  height: 14px;
  justify-self: center;
}

.branch {
  width: 13px;
  height: 1px;
  background: var(--color-border);
}

.node-icon {
  width: 20px;
  height: 20px;
  display: inline-grid;
  place-items: center;
  border-radius: 4px;
  font-size: 14px;
}

.node-icon::before {
  display: block;
}

.node-icon.folder::before { content: '▰'; color: var(--color-tree-folder); }
.node-icon.archive::before { content: '▦'; color: var(--color-tree-archive); }
.node-icon.document::before { content: '□'; color: var(--color-tree-document); }
.node-icon.music::before { content: '♪'; color: var(--color-tree-music); }
.node-icon.program::before { content: '▣'; color: var(--color-tree-program); }
.node-icon.video::before { content: '▤'; color: var(--color-tree-video); }
.node-icon.download::before { content: '⬇'; color: var(--color-tree-download); }
.node-icon.done::before { content: '✓'; color: var(--color-tree-done); }
.node-icon.site::before { content: '◎'; color: var(--color-tree-site); }
.node-icon.queue::before { content: '▥'; color: var(--color-tree-queue); }

.node-label {
  min-width: 0;
  overflow: hidden;
  font-size: 11px;
  font-weight: 400;
  line-height: 1;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.node-count {
  min-width: 20px;
  padding: 1px 5px;
  border-radius: 999px;
  color: var(--color-text-muted);
  background: var(--color-panel);
  font-family: var(--font-mono);
  font-size: 10px;
  text-align: center;
}

.active .node-count {
  color: var(--color-text);
  background: var(--color-panel-hover);
}
</style>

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
      <button type="button" class="panel-close" title="隐藏分类">×</button>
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
  color: white;
  font-size: 15px;
  font-weight: 800;
  border-bottom: 1px solid rgba(255, 255, 255, 0.08);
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
  color: white;
  background: rgba(255, 255, 255, 0.08);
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
  background: rgba(255, 255, 255, 0.18);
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
  color: white;
  background: rgba(255, 255, 255, 0.075);
}

.tree-item.active {
  color: white;
  background:
    linear-gradient(135deg, rgba(255, 138, 61, 0.24), rgba(45, 212, 191, 0.11)),
    rgba(255, 255, 255, 0.08);
  border-color: rgba(255, 138, 61, 0.34);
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
  border: 1px solid rgba(255, 255, 255, 0.28);
  border-radius: 2px;
  color: rgba(255, 255, 255, 0.72);
  background: rgba(255, 255, 255, 0.06);
  font-family: var(--font-mono);
  font-size: 11px;
  line-height: 1;
  cursor: pointer;
}

.expander:hover {
  color: white;
  border-color: rgba(255, 255, 255, 0.45);
  background: rgba(255, 255, 255, 0.12);
}

.expander-placeholder {
  width: 14px;
  height: 14px;
  justify-self: center;
}

.branch {
  width: 13px;
  height: 1px;
  background: rgba(255, 255, 255, 0.18);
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

.node-icon.folder::before { content: '▰'; color: #fcd34d; }
.node-icon.archive::before { content: '▦'; color: #fbbf24; }
.node-icon.document::before { content: '□'; color: #c4b5fd; }
.node-icon.music::before { content: '♪'; color: #60a5fa; }
.node-icon.program::before { content: '▣'; color: #34d399; }
.node-icon.video::before { content: '▤'; color: #67e8f9; }
.node-icon.download::before { content: '⬇'; color: var(--color-primary); }
.node-icon.done::before { content: '✓'; color: var(--color-success); }
.node-icon.site::before { content: '◎'; color: var(--color-accent-violet); }
.node-icon.queue::before { content: '▥'; color: #fde68a; }

.node-label {
  min-width: 0;
  overflow: hidden;
  font-size: 13px;
  font-weight: 700;
  line-height: 1;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.node-count {
  min-width: 20px;
  padding: 1px 5px;
  border-radius: 999px;
  color: var(--color-text-muted);
  background: rgba(255, 255, 255, 0.075);
  font-family: var(--font-mono);
  font-size: 10px;
  text-align: center;
}

.active .node-count {
  color: white;
  background: rgba(255, 255, 255, 0.15);
}
</style>

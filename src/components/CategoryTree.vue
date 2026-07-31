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
    <div class="panel-header">
      <span class="panel-title">分类</span>
    </div>

    <div class="nav-content">
      <div class="nav-section">
        <div class="nav-label">任务</div>

        <template v-for="node in tree" :key="node.key">
          <div
            class="nav-item"
            :class="{ active: isActive(node.key) }"
            @click="setFilter(node.key)"
          >
            <span class="nav-icon" :class="node.icon" aria-hidden="true">
              <svg v-if="node.icon === 'folder'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                <path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/>
              </svg>
            </span>
            <span class="nav-label-text">{{ node.label }}</span>
            <span class="nav-count">{{ store.countByFilter(node.key) }}</span>
          </div>

          <div v-if="node.children && isExpanded(node.key)" class="nav-children">
            <div
              v-for="child in node.children"
              :key="child.key"
              class="nav-item child"
              :class="{ active: isActive(child.key) }"
              @click="setFilter(child.key)"
            >
              <span class="nav-icon" :class="child.icon" aria-hidden="true">
                <svg v-if="child.icon === 'archive'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                  <rect x="2" y="3" width="20" height="18" rx="2"/>
                  <path d="M8 3v4"/><path d="M12 3v4"/><path d="M16 3v4"/>
                  <path d="M8 11h8"/>
                </svg>
                <svg v-else-if="child.icon === 'document'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                  <path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><path d="M14 2v6h6"/>
                </svg>
                <svg v-else-if="child.icon === 'music'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                  <path d="M9 18V5l12-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/>
                </svg>
                <svg v-else-if="child.icon === 'program'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                  <polyline points="16 18 22 12 16 6"/><polyline points="8 6 2 12 8 18"/>
                </svg>
                <svg v-else-if="child.icon === 'video'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                  <path d="M23 7l-7 5 7 5V7z"/><rect x="1" y="5" width="15" height="14" rx="2"/>
                </svg>
              </span>
              <span class="nav-label-text">{{ child.label }}</span>
              <span class="nav-count">{{ store.countByFilter(child.key) }}</span>
            </div>
          </div>
        </template>
      </div>

      <div class="nav-section">
        <div class="nav-label">状态</div>

        <div class="nav-item" :class="{ active: isActive('unfinished') }" @click="setFilter('unfinished')">
          <span class="nav-icon download" aria-hidden="true">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
              <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><path d="M7 10l5 5 5-5"/><path d="M12 15V3"/>
            </svg>
          </span>
          <span class="nav-label-text">未完成</span>
          <span class="nav-count">{{ store.countByFilter('unfinished') }}</span>
        </div>

        <div class="nav-item" :class="{ active: isActive('completed') }" @click="setFilter('completed')">
          <span class="nav-icon done" aria-hidden="true">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
              <polyline points="20 6 9 17 4 12"/>
            </svg>
          </span>
          <span class="nav-label-text">已完成</span>
          <span class="nav-count">{{ store.countByFilter('completed') }}</span>
        </div>
      </div>

      <div class="nav-section">
        <div class="nav-label">工具</div>

        <div class="nav-item" :class="{ active: isActive('site') }" @click="setFilter('site')">
          <span class="nav-icon site" aria-hidden="true">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
              <circle cx="12" cy="12" r="10"/><circle cx="12" cy="12" r="4"/><line x1="21.17" y1="8" x2="12" y2="8"/><line x1="3.95" y1="6.06" x2="8.54" y2="14"/><line x1="10.88" y1="21.94" x2="15.46" y2="14"/>
            </svg>
          </span>
          <span class="nav-label-text">站点抓取方案</span>
          <span class="nav-count">{{ store.countByFilter('site') }}</span>
        </div>

        <div class="nav-item" :class="{ active: isActive('queue') }" @click="setFilter('queue')">
          <span class="nav-icon queue" aria-hidden="true">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
              <rect x="2" y="7" width="20" height="14" rx="2"/><path d="M16 3h-8v4h8z"/>
            </svg>
          </span>
          <span class="nav-label-text">队列</span>
          <span class="nav-count">{{ store.countByFilter('queue') }}</span>
        </div>
      </div>
    </div>
  </nav>
</template>

<style scoped>
.category-panel {
  height: 100%;
  display: flex;
  flex-direction: column;
}

.panel-header {
  padding: 16px 14px 12px;
  border-bottom: 1px solid var(--color-border);
  flex-shrink: 0;
}

.panel-title {
  font-size: 11px;
  font-weight: 600;
  color: var(--color-text-muted);
  letter-spacing: 0.08em;
  text-transform: uppercase;
}

.nav-content {
  flex: 1;
  overflow-y: auto;
  padding: 6px 6px;
}

.nav-section {
  padding: 4px 0;
}

.nav-section + .nav-section {
  margin-top: 4px;
  padding-top: 8px;
  border-top: 1px solid var(--color-border);
}

.nav-label {
  padding: 2px 8px 6px;
  font-size: 10px;
  font-weight: 600;
  color: var(--color-text-muted);
  letter-spacing: 0.06em;
  text-transform: uppercase;
}

.nav-item {
  display: flex;
  align-items: center;
  gap: 8px;
  height: 30px;
  padding: 0 8px;
  border-radius: var(--radius-sm);
  color: var(--color-text-secondary);
  cursor: pointer;
  font-size: var(--font-size-xs);
  font-weight: 500;
  transition: all 0.12s ease;
  position: relative;
}

.nav-item:hover {
  color: var(--color-text);
  background: var(--color-panel-hover);
}

.nav-item.active {
  color: var(--color-text);
  background: linear-gradient(135deg, rgba(96, 165, 250, 0.12), rgba(52, 211, 153, 0.08));
}

[data-theme="wubai"] .nav-item.active {
  background: linear-gradient(135deg, rgba(37, 99, 235, 0.08), rgba(16, 185, 129, 0.05));
}

.nav-item.active::before {
  content: '';
  position: absolute;
  left: 0;
  top: 50%;
  transform: translateY(-50%);
  width: 3px;
  height: 16px;
  border-radius: 0 3px 3px 0;
  background: linear-gradient(180deg, #01c2c3, #60A5FA);
}

.nav-item.child {
  margin-left: 24px;
  position: relative;
}

.nav-item.child::after {
  content: '';
  position: absolute;
  left: -12px;
  top: 0;
  bottom: 0;
  width: 1px;
  background: var(--color-border);
}

.nav-icon {
  width: 18px;
  height: 18px;
  display: grid;
  place-items: center;
  flex-shrink: 0;
  opacity: 0.6;
  transition: opacity 0.12s;
}

.nav-item:hover .nav-icon,
.nav-item.active .nav-icon { opacity: 1; }

.nav-icon svg {
  width: 15px;
  height: 15px;
}

.nav-icon.folder { color: var(--color-primary); }
.nav-icon.archive { color: var(--color-tree-archive); }
.nav-icon.document { color: var(--color-tree-document); }
.nav-icon.music { color: var(--color-tree-music); }
.nav-icon.program { color: var(--color-tree-program); }
.nav-icon.video { color: var(--color-tree-video); }
.nav-icon.download { color: var(--color-tree-download); }
.nav-icon.done { color: var(--color-tree-done); }
.nav-icon.site { color: var(--color-tree-site); }
.nav-icon.queue { color: var(--color-tree-queue); }

.nav-label-text {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.nav-count {
  margin-left: auto;
  min-width: 20px;
  padding: 1px 6px;
  border-radius: 999px;
  background: var(--color-panel);
  color: var(--color-text-muted);
  font-family: var(--font-mono);
  font-size: 10px;
  font-weight: 500;
  text-align: center;
  line-height: 1.6;
}

.nav-item.active .nav-count {
  background: var(--color-active-sidebar-bg);
  color: var(--color-primary);
}
</style>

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
    label: '全部内容',
    icon: 'folder',
    children: [
      { key: 'archive', label: '压缩文件', icon: 'archive' },
      { key: 'document', label: '文档', icon: 'document' },
      { key: 'image', label: '图片', icon: 'image' },
      { key: 'music', label: '音乐', icon: 'music' },
      { key: 'program', label: '程序', icon: 'program' },
      { key: 'video', label: '视频', icon: 'video' },
      // `taskKindOf` 对未知扩展名返回 'file'（.torrent/.srt/无扩展名直链）。
      // 没有这个节点时，这类任务只计入「全部任务」，任何子分类都点不到。
      { key: 'file', label: '其他', icon: 'file' },
    ],
  },
  {
    key: 'local',
    label: '本地导入',
    icon: 'local',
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
          <!-- 用 button 而不是 div：裸 div + @click 键盘用户无法聚焦/触发 -->
          <button
            type="button"
            class="nav-item"
            :class="{ active: isActive(node.key) }"
            :aria-current="isActive(node.key) ? 'true' : undefined"
            @click="setFilter(node.key)"
          >
            <span class="nav-icon" :class="node.icon" aria-hidden="true">
              <svg v-if="node.icon === 'folder'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                <path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/>
              </svg>
              <svg v-else-if="node.icon === 'local'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                <rect x="3" y="4" width="18" height="16" rx="2"/>
                <path d="M7 4v6h10V4"/>
                <path d="M7 15h.01"/><path d="M11 15h.01"/>
              </svg>
            </span>
            <span class="nav-label-text">{{ node.label }}</span>
            <span class="nav-count">{{ store.countByFilter(node.key) }}</span>
          </button>

          <div v-if="node.children && isExpanded(node.key)" class="nav-children">
            <button
              v-for="child in node.children"
              :key="child.key"
              type="button"
              class="nav-item child"
              :class="{ active: isActive(child.key) }"
              :aria-current="isActive(child.key) ? 'true' : undefined"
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
                <svg v-else-if="child.icon === 'image'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                  <rect x="3" y="3" width="18" height="18" rx="2"/>
                  <circle cx="8.5" cy="8.5" r="1.5"/>
                  <path d="M21 15l-5-5L5 21"/>
                </svg>
                <svg v-else-if="child.icon === 'file'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                  <path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/>
                  <path d="M14 2v6h6"/>
                </svg>
              </span>
              <span class="nav-label-text">{{ child.label }}</span>
              <span class="nav-count">{{ store.countByFilter(child.key) }}</span>
            </button>
          </div>
        </template>
      </div>

      <div class="nav-section">
        <div class="nav-label">状态</div>

        <button type="button" class="nav-item" :class="{ active: isActive('unfinished') }"
          :aria-current="isActive('unfinished') ? 'true' : undefined"
          @click="setFilter('unfinished')">
          <span class="nav-icon download" aria-hidden="true">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
              <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><path d="M7 10l5 5 5-5"/><path d="M12 15V3"/>
            </svg>
          </span>
          <span class="nav-label-text">未完成</span>
          <span class="nav-count">{{ store.countByFilter('unfinished') }}</span>
        </button>

        <button type="button" class="nav-item" :class="{ active: isActive('completed') }"
          :aria-current="isActive('completed') ? 'true' : undefined"
          @click="setFilter('completed')">
          <span class="nav-icon done" aria-hidden="true">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
              <polyline points="20 6 9 17 4 12"/>
            </svg>
          </span>
          <span class="nav-label-text">已完成</span>
          <span class="nav-count">{{ store.countByFilter('completed') }}</span>
        </button>
      </div>

      <div class="nav-section">
        <div class="nav-label">工具</div>

        <button type="button" class="nav-item" :class="{ active: isActive('site') }"
          :aria-current="isActive('site') ? 'true' : undefined"
          @click="setFilter('site')">
          <span class="nav-icon site" aria-hidden="true">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
              <circle cx="12" cy="12" r="10"/><circle cx="12" cy="12" r="4"/><line x1="21.17" y1="8" x2="12" y2="8"/><line x1="3.95" y1="6.06" x2="8.54" y2="14"/><line x1="10.88" y1="21.94" x2="15.46" y2="14"/>
            </svg>
          </span>
          <span class="nav-label-text">站点抓取方案</span>
          <span class="nav-count">{{ store.countByFilter('site') }}</span>
        </button>

        <button type="button" class="nav-item" :class="{ active: isActive('queue') }"
          :aria-current="isActive('queue') ? 'true' : undefined"
          @click="setFilter('queue')">
          <span class="nav-icon queue" aria-hidden="true">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
              <rect x="2" y="7" width="20" height="14" rx="2"/><path d="M16 3h-8v4h8z"/>
            </svg>
          </span>
          <span class="nav-label-text">队列</span>
          <span class="nav-count">{{ store.countByFilter('queue') }}</span>
        </button>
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
  /* 只允许纵向滚动：侧栏内容是纯列表，出现横向滚动条说明某个子项算宽了，
     通常是 button 的最小内容宽度（min-width: auto）撑破了容器。 */
  overflow-x: hidden;
  padding: 6px 6px;
}

.nav-section {
  /* 用 flex 列承载 nav-item，让子项通过 align-self: stretch 撑满宽度。
     直接给 nav-item 设 width: 100% 是不行的：子项还有 margin-left: 24px，
     100% 相对父容器计算，两者相加会溢出并产生横向滚动条（实测 296 > 278）。 */
  display: flex;
  flex-direction: column;
  align-items: stretch;
  padding: 4px 0;
}

.nav-section + .nav-section {
  margin-top: 4px;
  padding-top: 8px;
  border-top: 1px solid var(--color-border);
}

/* 子分类容器原本没有任何样式（普通 block），导致里面 nav-item 的
   align-self: stretch 失效、宽度塌成文字宽，高亮背景只包住文字。
   与 .nav-section 保持一致改成 flex 列。 */
.nav-children {
  display: flex;
  flex-direction: column;
  align-items: stretch;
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
  /* 元素从 div 换成 button 后需要重置浏览器默认样式。
     line-height 必须显式给出：button 的默认值是 normal，而 div 版本继承 1.6，
     在固定 height: 30px 的容器里 normal 会让内容撑高。
     注意不能用 `width: 100%`：子项还有 margin-left: 24px，100% 是相对父容器的，
     两者相加会超出容器宽度并产生横向滚动条。button 设成 display:flex 后是块级，
     width 为 auto 时会正确填满「父宽 − margin」。 */
  align-self: stretch;
  min-width: 0;
  margin: 0;
  border: none;
  background: none;
  font: inherit;
  line-height: 30px;
  text-align: left;
}

.nav-item:focus-visible {
  outline: 2px solid #01c2c3;
  outline-offset: -2px;
}

.nav-item:hover {
  color: #01c2c3;
  background: rgba(1, 194, 195, 0.06);
}

.nav-item.active {
  color: var(--color-text);
  background: linear-gradient(135deg, rgba(1, 194, 195, 0.12), rgba(96, 165, 250, 0.08));
}

[data-theme="wubai"] .nav-item.active {
  background: linear-gradient(135deg, rgba(1, 194, 195, 0.08), rgba(37, 99, 235, 0.05));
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
.nav-icon.local { color: var(--color-tree-video); }
.nav-icon.archive { color: var(--color-tree-archive); }
.nav-icon.document { color: var(--color-tree-document); }
.nav-icon.image { color: var(--color-file-image); }
.nav-icon.file { color: var(--color-text-muted); }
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

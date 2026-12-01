<script setup lang="ts">
import type { TaskRow } from '../stores/download'
import { formatSize as formatSizeValue } from '../utils/format'
import { fileKindOf } from '../utils/fileKind'
import { failureTag, statusLabel, taskProgress } from '../utils/taskDisplay'

const props = defineProps<{ task: TaskRow; index: number; selected: boolean }>()
const emit = defineEmits<{ select: []; context: [event: MouseEvent]; open: []; showError: [] }>()

function normalizedStatus(): string {
  return props.task.status
}

// 统一实现见 src/utils/format.ts（此前 7 个组件各有一份）
function formatSize(bytes: number): string {
  return formatSizeValue(bytes)
}

function progress(): number {
  return Math.round(taskProgress(props.task))
}

function fileKind(): string {
  return fileKindOf(props.task.filename)
}

function formatDownloadTime(value: string): string {
  if (!value) return '—'
  const date = new Date(value)
  if (Number.isNaN(date.getTime())) return '—'
  const m = String(date.getMonth() + 1).padStart(2, '0')
  const d = String(date.getDate()).padStart(2, '0')
  const h = String(date.getHours()).padStart(2, '0')
  const min = String(date.getMinutes()).padStart(2, '0')
  return `${m}-${d} ${h}:${min}`
}

function badgeText(): string {
  if (props.task.status === 'failed') return failureTag(props.task.error_message || '')
  if (props.task.source === 'local' || props.task.source === 'generated') return '可用'
  return statusLabel(props.task.status)
}
</script>

<template>
  <article
    class="table-row"
    :class="[normalizedStatus(), { selected }]"
    :style="{ animationDelay: (Math.min(index, 12) * 0.03) + 's' }"
    role="button"
    tabindex="0"
    :aria-selected="selected"
    @click="emit('select')"
    @dblclick="emit('open')"
    @contextmenu.prevent.stop="emit('context', $event)"
    @keydown.enter.prevent="emit('select')"
    @keydown.space.prevent="emit('select')"
  >
    <div class="file-cell">
      <span class="file-icon" :class="fileKind()">
        <svg v-if="fileKind() === 'video'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <path d="M23 7l-7 5 7 5V7z"/>
          <rect x="1" y="5" width="15" height="14" rx="2"/>
        </svg>
        <svg v-else-if="fileKind() === 'audio'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <path d="M9 18V5l12-2v13"/>
          <circle cx="6" cy="18" r="3"/>
          <circle cx="18" cy="16" r="3"/>
        </svg>
        <svg v-else-if="fileKind() === 'archive'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <rect x="2" y="3" width="20" height="18" rx="2"/>
          <path d="M8 3v4"/><path d="M12 3v4"/><path d="M16 3v4"/>
          <path d="M8 11h8"/>
        </svg>
        <svg v-else-if="fileKind() === 'image'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <rect x="3" y="3" width="18" height="18" rx="2"/>
          <circle cx="8.5" cy="8.5" r="1.5"/>
          <path d="M21 15l-5-5L5 21"/>
        </svg>
        <svg v-else-if="fileKind() === 'program'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <polyline points="16 18 22 12 16 6"/><polyline points="8 6 2 12 8 18"/>
        </svg>
        <svg v-else viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/>
          <path d="M14 2v6h6"/>
        </svg>
      </span>

      <span class="file-name" :title="task.filename">{{ task.filename }}</span>
    </div>

    <span class="col-time">{{ formatDownloadTime(task.created_at) }}</span>
    <span class="col-size">{{ formatSize(task.total_size) }}</span>

    <!-- 失败原因在行里没有空间展示；点击失败标签打开完整错误弹窗。 -->
    <span
      class="status-badge"
      :class="[normalizedStatus(), { 'status-badge--clickable': task.status === 'failed' }]"
      :title="task.status === 'failed' ? '点击查看完整错误原因' : undefined"
      :role="task.status === 'failed' ? 'button' : undefined"
      :tabindex="task.status === 'failed' ? 0 : undefined"
      :aria-label="task.status === 'failed' ? '查看完整错误原因' : undefined"
      @click.stop="task.status === 'failed' && emit('showError')"
      @keydown.enter.stop.prevent="task.status === 'failed' && emit('showError')"
      @keydown.space.stop.prevent="task.status === 'failed' && emit('showError')"
    >
      {{ badgeText() }}
    </span>

    <span class="col-source">
      {{ task.source === 'local' ? '本地导入' : task.source === 'generated' ? '剪辑产物' : (task.platform || '—') }}
    </span>

  </article>
</template>

<style scoped>
.table-row {
  position: relative;
  min-height: 42px;
  display: grid;
  grid-template-columns: minmax(180px, 1fr) 100px 80px 90px 80px;
  gap: 8px;
  align-items: center;
  margin-bottom: 2px;
  padding: 0 14px;
  overflow: hidden;
  border: 1px solid transparent;
  border-radius: var(--radius-md);
  color: var(--color-text-secondary);
  background: transparent;
  cursor: pointer;
  opacity: 0;
  transform: translateY(8px);
  animation: slideUp 0.3s ease forwards;
  transition: all 0.18s cubic-bezier(0.4, 0, 0.2, 1);
}

.table-row:hover,
.table-row:focus-visible {
  outline: none;
  background: var(--color-panel-hover);
  border-color: var(--color-border);
}

.table-row.selected {
  border-color: transparent;
  background: linear-gradient(135deg, rgba(1, 194, 195, 0.12), rgba(96, 165, 250, 0.08));
  box-shadow: inset 0 0 0 1px rgba(1, 194, 195, 0.3);
}

[data-theme="wubai"] .table-row.selected {
  background: linear-gradient(135deg, rgba(1, 194, 195, 0.08), rgba(37, 99, 235, 0.05));
  box-shadow: inset 0 0 0 1px rgba(1, 194, 195, 0.25);
}

.table-row.selected:hover {
  background: linear-gradient(135deg, rgba(1, 194, 195, 0.18), rgba(96, 165, 250, 0.12));
  box-shadow: inset 0 0 0 1px rgba(1, 194, 195, 0.4);
}

.file-cell {
  min-width: 0;
  display: flex;
  align-items: center;
  gap: 12px;
}

.file-icon {
  width: 32px;
  height: 32px;
  display: grid;
  place-items: center;
  flex: 0 0 auto;
  border-radius: var(--radius-sm);
  color: var(--color-text-secondary);
  background: var(--color-panel);
  transition: transform 0.2s cubic-bezier(0.34, 1.56, 0.64, 1);
}

.table-row:hover .file-icon {
  transform: scale(1.05);
}

.file-icon svg {
  width: 18px;
  height: 18px;
}

.file-icon.video {
  color: var(--color-file-video);
  background: var(--color-file-video-bg);
}

.file-icon.audio {
  color: var(--color-file-audio);
  background: var(--color-file-audio-bg);
}

.file-icon.archive {
  color: var(--color-file-archive);
  background: var(--color-file-archive-bg);
}

.file-icon.document {
  color: var(--color-file-document);
  background: var(--color-file-document-bg);
}

.file-icon.program {
  color: var(--color-file-program);
  background: var(--color-file-program-bg);
}

.file-icon.image {
  color: var(--color-file-image);
  background: var(--color-file-image-bg);
}

.file-name {
  min-width: 0;
  overflow: hidden;
  color: var(--color-text);
  font-size: var(--font-size-base);
  font-weight: 400;
  line-height: 1.2;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.col-time,
.col-size,
.col-source {
  color: var(--color-text-muted);
  font-family: var(--font-mono);
  font-size: var(--font-size-xs);
  font-weight: 400;
  text-align: right;
  white-space: nowrap;
}

.col-time {
  text-align: left;
}

.col-source {
  color: var(--color-text-muted);
  font-family: var(--font-sans);
  font-weight: 400;
}

.status-badge {
  width: fit-content;
  max-width: 100%;
  min-height: 22px;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  overflow: hidden;
  padding: 0 8px;
  border-radius: 999px;
  color: var(--color-text-secondary);
  background: var(--color-panel);
  font-size: 11px;
  font-weight: 600;
  letter-spacing: 0.01em;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.status-badge::before {
  content: '';
  width: 6px;
  height: 6px;
  border-radius: 50%;
  flex-shrink: 0;
}

.status-badge.downloading {
  color: var(--color-status-downloading);
  background: var(--color-status-downloading-bg);
}
.status-badge.downloading::before {
  background: var(--color-status-downloading);
  animation: softPulse 2s ease-in-out infinite;
}

.status-badge.completed {
  color: var(--color-status-completed);
  background: var(--color-status-completed-bg);
}
.status-badge.completed::before {
  background: var(--color-status-completed);
}

.status-badge.paused {
  color: var(--color-status-paused);
  background: var(--color-status-paused-bg);
}
.status-badge.paused::before {
  background: var(--color-status-paused);
}

.status-badge.failed {
  color: var(--color-status-failed);
  background: var(--color-status-failed-bg);
}
.status-badge.failed::before {
  background: var(--color-status-failed);
}

.status-badge--clickable {
  cursor: pointer;
}

.status-badge--clickable:hover {
  box-shadow: inset 0 0 0 1px var(--color-status-failed-border);
}

@media (max-width: 1180px) {
  .table-row {
    grid-template-columns: minmax(180px, 1fr) 100px 80px 90px;
  }

  .col-source {
    display: none;
  }
}
</style>

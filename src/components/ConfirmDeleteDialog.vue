<script setup lang="ts">
import { computed, ref } from 'vue'
import { useModalBehavior } from '../composables/useModalBehavior'

const props = defineProps<{
  /** 单删时传入被删任务的文件名;批量删时传空(用 count) */
  filename?: string
  /** 批量删除的任务数量,filename 为空且 count>1 时显示批量文案 */
  count?: number
  /** 选中项是否包含本地导入的原文件，仅用于提示删除后不可恢复 */
  hasLocalSource?: boolean
}>()

const emit = defineEmits<{
  (e: 'close'): void
  /** 确认删除,deleteFiles 为用户是否勾选「同时删除磁盘文件」 */
  (e: 'confirm', deleteFiles: boolean): void
}>()

// 默认不勾选,降低误删风险
const deleteFiles = ref(false)

const isBatch = computed(() => !props.filename && (props.count ?? 0) > 1)

function confirm() {
  emit('confirm', deleteFiles.value)
}

const overlayRef = ref<HTMLElement | null>(null)
const cancelRef = ref<HTMLButtonElement | null>(null)

// Esc 关闭、Tab 不跑到遮罩后、关闭后焦点回到触发按钮。
// 初始焦点给「取消」而不是删除按钮：破坏性操作不该是默认焦点。
useModalBehavior({
  container: () => overlayRef.value,
  onEscape: () => emit('close'),
  initialFocus: () => cancelRef.value,
})
</script>

<template>
  <Teleport to="body">
    <div ref="overlayRef" class="k-overlay" @click.self="emit('close')">
      <section class="k-dialog k-dialog--sm" role="dialog" aria-modal="true" aria-label="确认删除">
        <header class="k-dialog__header">
          <h3 class="k-dialog__title">确认删除</h3>
        </header>

        <div class="k-dialog__body">
          <p v-if="isBatch" class="confirm-message">
            确定要删除选中的 <strong>{{ count }}</strong> 个任务记录吗?
          </p>
          <p v-else class="confirm-message">
            确定要删除该任务记录吗?
          </p>

          <p v-if="filename" class="confirm-filename" :title="filename">{{ filename }}</p>

          <p v-if="hasLocalSource" class="confirm-local-warning">
            {{ isBatch ? '选中的任务包含本地导入的原文件，' : '这是本地导入的原文件，' }}勾选"同时删除磁盘上的文件"后无法恢复。
          </p>

          <label class="confirm-check">
            <input v-model="deleteFiles" type="checkbox" />
            <span>同时删除磁盘上的文件</span>
          </label>
        </div>

        <footer class="k-dialog__footer">
          <button ref="cancelRef" class="k-btn" type="button" @click="emit('close')">取消</button>
          <button class="k-btn k-btn--danger" type="button" @click="confirm">删除</button>
        </footer>
      </section>
    </div>
  </Teleport>
</template>

<style scoped>
.confirm-message {
  margin: 0;
  color: var(--color-text-secondary);
  font-size: var(--font-size-sm);
  line-height: 1.5;
}

.confirm-message strong {
  color: var(--color-text);
  font-weight: 600;
}

.confirm-filename {
  margin: 0;
  padding: var(--spacing-2) var(--spacing-3);
  border-radius: var(--radius-sm);
  color: var(--color-text-muted);
  background: var(--color-panel);
  font-size: var(--font-size-xs);
  font-family: var(--font-mono);
  line-height: 1.4;
  word-break: break-all;
}

.confirm-local-warning {
  margin: 0;
  color: var(--color-status-paused);
  font-size: var(--font-size-xs);
  line-height: 1.5;
}

.confirm-check {
  display: flex;
  align-items: center;
  gap: var(--spacing-2);
  margin-top: var(--spacing-1);
  color: var(--color-text-secondary);
  font-size: var(--font-size-sm);
  cursor: pointer;
  user-select: none;
}

.confirm-check input {
  width: 16px;
  height: 16px;
  accent-color: var(--color-primary);
  cursor: pointer;
}
</style>

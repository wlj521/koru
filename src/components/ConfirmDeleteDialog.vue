<script setup lang="ts">
import { computed, ref } from 'vue'

const props = defineProps<{
  /** 单删时传入被删任务的文件名;批量删时传空(用 count) */
  filename?: string
  /** 批量删除的任务数量,filename 为空且 count>1 时显示批量文案 */
  count?: number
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
</script>

<template>
  <Teleport to="body">
    <div class="overlay" @click.self="emit('close')">
      <section class="dialog" role="dialog" aria-modal="true" aria-label="确认删除">
        <h3 class="dialog-title">确认删除</h3>

        <p v-if="isBatch" class="dialog-message">
          确定要删除选中的 <strong>{{ count }}</strong> 个任务记录吗?
        </p>
        <p v-else class="dialog-message">
          确定要删除该任务记录吗?
        </p>

        <p v-if="filename" class="dialog-filename" :title="filename">{{ filename }}</p>

        <label class="checkbox-row">
          <input v-model="deleteFiles" type="checkbox" />
          <span>同时删除磁盘上的文件</span>
        </label>

        <footer class="dialog-footer">
          <button class="btn" type="button" @click="emit('close')">取消</button>
          <button class="btn danger" type="button" @click="confirm">删除</button>
        </footer>
      </section>
    </div>
  </Teleport>
</template>

<style scoped>
.overlay {
  position: fixed;
  inset: 0;
  z-index: 100;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 22px;
  background: var(--color-overlay);
  backdrop-filter: blur(16px);
  -webkit-backdrop-filter: blur(16px);
}

.dialog {
  width: min(440px, 100%);
  overflow: hidden;
  padding: 20px 22px 18px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-md);
  background: var(--color-dialog-bg);
  box-shadow: var(--shadow-lg), inset 0 1px 0 var(--color-panel-strong);
}

.dialog-title {
  margin: 0 0 12px;
  color: var(--color-text);
  font-size: 13px;
  font-weight: 600;
}

.dialog-message {
  margin: 0;
  color: var(--color-text-secondary);
  font-size: 12px;
  line-height: 1.5;
}

.dialog-message strong {
  color: var(--color-text);
  font-weight: 600;
}

.dialog-filename {
  margin: 8px 0 0;
  padding: 8px 10px;
  border-radius: 4px;
  color: var(--color-text-muted);
  background: var(--color-panel);
  font-size: 11px;
  font-family: var(--font-mono);
  line-height: 1.4;
  word-break: break-all;
}

.checkbox-row {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-top: 14px;
  color: var(--color-text-secondary);
  font-size: 12px;
  cursor: pointer;
  user-select: none;
}

.checkbox-row input {
  width: 16px;
  height: 16px;
  accent-color: var(--color-primary);
  cursor: pointer;
}

.dialog-footer {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
  margin-top: 20px;
}

.btn {
  min-width: 84px;
  height: 30px;
  border: 1px solid var(--color-border);
  border-radius: 4px;
  color: var(--color-text-secondary);
  background: var(--color-panel);
  cursor: pointer;
  font-size: 11px;
  font-weight: 400;
  transition: border-color 0.15s ease, color 0.15s ease, background 0.15s ease;
}

.btn:hover:not(:disabled) {
  color: var(--color-text);
  border-color: var(--color-primary);
}

.btn.danger {
  color: var(--color-error-light);
  border-color: var(--color-error-btn-border);
  background: var(--color-error-btn-bg);
}

.btn.danger:hover {
  border-color: var(--color-error-btn-border-hover);
  background: var(--color-error-btn-bg-hover);
}
</style>

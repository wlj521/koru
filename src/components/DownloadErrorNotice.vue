<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from 'vue'
import { copyText } from '../utils/clipboard'
import { describeDownloadError } from '../utils/downloadError'

const props = withDefaults(defineProps<{
  message: string
  compact?: boolean
}>(), {
  compact: false,
})

const info = computed(() => describeDownloadError(props.message))
const copyState = ref<'idle' | 'copied' | 'failed'>('idle')
let copyTimer: number | null = null

async function copyError() {
  if (copyTimer !== null) window.clearTimeout(copyTimer)
  try {
    await copyText(info.value.raw)
    copyState.value = 'copied'
  } catch {
    copyState.value = 'failed'
  }
  copyTimer = window.setTimeout(() => {
    copyState.value = 'idle'
    copyTimer = null
  }, 1800)
}

onBeforeUnmount(() => {
  if (copyTimer !== null) window.clearTimeout(copyTimer)
})
</script>

<template>
  <section class="error-notice" :class="{ compact }" role="alert">
    <header class="error-notice__header">
      <div class="error-notice__heading">
        <span class="error-notice__tag">{{ info.tag }}</span>
        <strong class="error-notice__title">{{ info.title }}</strong>
      </div>
      <button class="error-notice__copy" type="button" @click="copyError">
        {{ copyState === 'copied' ? '已复制' : copyState === 'failed' ? '复制失败' : '复制错误' }}
      </button>
    </header>

    <p class="error-notice__description">{{ info.description }}</p>
    <p class="error-notice__action">{{ info.action }}</p>

    <div class="error-notice__raw-block">
      <div class="error-notice__raw-label">原始错误</div>
      <pre class="error-notice__raw" tabindex="0">{{ info.raw }}</pre>
    </div>
  </section>
</template>

<style scoped>
.error-notice {
  display: flex;
  flex-direction: column;
  gap: 8px;
  min-width: 0;
  padding: 11px 12px;
  border: 1px solid var(--color-status-failed-border);
  border-radius: var(--radius-sm);
  color: var(--color-text-secondary);
  background: var(--color-status-failed-bg);
  font-size: var(--font-size-sm);
  line-height: 1.5;
}

.error-notice__header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 10px;
}

.error-notice__heading {
  min-width: 0;
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 7px;
}

.error-notice__tag {
  flex: 0 0 auto;
  padding: 2px 6px;
  border: 1px solid var(--color-status-failed-border);
  border-radius: 999px;
  color: var(--color-status-failed);
  background: var(--color-panel);
  font-size: 10px;
  font-weight: 600;
  line-height: 1.4;
}

.error-notice__title {
  min-width: 0;
  color: var(--color-status-failed);
  font-size: var(--font-size-base);
  font-weight: 600;
  line-height: 1.35;
}

.error-notice__copy {
  flex: 0 0 auto;
  height: 24px;
  padding: 0 8px;
  border: 1px solid var(--color-error-btn-border);
  border-radius: var(--radius-sm);
  color: var(--color-status-failed);
  background: var(--color-panel);
  cursor: pointer;
  font-size: 11px;
  line-height: 22px;
  white-space: nowrap;
}

.error-notice__copy:hover {
  border-color: var(--color-error-btn-border-hover);
  background: var(--color-error-btn-bg-hover);
}

.error-notice__description,
.error-notice__action {
  margin: 0;
  overflow-wrap: anywhere;
}

.error-notice__description {
  color: var(--color-text-secondary);
}

.error-notice__action {
  padding-left: 9px;
  border-left: 2px solid var(--color-status-failed-border);
  color: var(--color-text-muted);
}

.error-notice__raw-block {
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 4px;
  padding-top: 7px;
  border-top: 1px solid var(--color-status-failed-border);
}

.error-notice__raw-label {
  color: var(--color-text-muted);
  font-size: 10px;
  font-weight: 600;
  letter-spacing: 0.06em;
}

.error-notice__raw {
  max-height: 180px;
  margin: 0;
  overflow: auto;
  padding: 7px 8px;
  border: 1px solid var(--color-border);
  border-radius: 5px;
  color: var(--color-text-secondary);
  background: var(--color-panel);
  font: 11px/1.45 var(--font-mono);
  overflow-wrap: anywhere;
  white-space: pre-wrap;
  word-break: break-word;
  user-select: text;
}

.error-notice.compact {
  gap: 6px;
  padding: 9px 10px;
}

.error-notice.compact .error-notice__raw {
  max-height: 92px;
}

.error-notice.compact .error-notice__title {
  font-size: var(--font-size-sm);
}
</style>

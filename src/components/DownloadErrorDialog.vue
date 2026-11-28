<script setup lang="ts">
import { ref } from 'vue'
import { useModalBehavior } from '../composables/useModalBehavior'
import DownloadErrorNotice from './DownloadErrorNotice.vue'

const props = defineProps<{
  filename: string
  message: string
}>()

const emit = defineEmits<{
  (e: 'close'): void
}>()

const overlayRef = ref<HTMLElement | null>(null)
const closeRef = ref<HTMLButtonElement | null>(null)

useModalBehavior({
  container: () => overlayRef.value,
  onEscape: () => emit('close'),
  initialFocus: () => closeRef.value,
})
</script>

<template>
  <Teleport to="body">
    <div ref="overlayRef" class="k-overlay" @click.self="emit('close')">
      <section class="k-dialog k-dialog--lg error-dialog" role="dialog" aria-modal="true" aria-labelledby="error-dialog-title">
        <header class="k-dialog__header">
          <div class="error-dialog__heading">
            <h3 id="error-dialog-title" class="k-dialog__title">下载失败原因</h3>
            <p class="k-dialog__subtitle" :title="props.filename">{{ props.filename }}</p>
          </div>
        </header>

        <div class="k-dialog__body">
          <DownloadErrorNotice :message="props.message" />
        </div>

        <footer class="k-dialog__footer k-dialog__footer--compact">
          <button ref="closeRef" class="k-btn" type="button" @click="emit('close')">关闭</button>
        </footer>
      </section>
    </div>
  </Teleport>
</template>

<style scoped>
.error-dialog__heading {
  min-width: 0;
}

.error-dialog__heading .k-dialog__subtitle {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
</style>

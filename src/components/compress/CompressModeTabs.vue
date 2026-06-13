<script setup lang="ts">
import { MODES } from './types'

const props = defineProps<{ mode: string }>()
const emit = defineEmits<{ 'update:mode': [value: string] }>()
</script>

<template>
  <div class="mode-tabs">
    <button
      v-for="m in MODES"
      :key="m.key"
      :class="['mode-tab', { active: mode === m.key }]"
      type="button"
      @click="emit('update:mode', m.key)"
    >{{ m.label }}</button>
  </div>
</template>

<style scoped>
.mode-tabs { display: flex; gap: 4px; }
.mode-tab {
  padding: 5px 14px;
  border: 1px solid var(--color-input-border);
  border-radius: 6px;
  background: var(--color-input-bg);
  color: var(--color-text-secondary);
  font-size: var(--font-size-xs);
  font-weight: 500;
  cursor: pointer;
  transition: all 0.15s;
}
.mode-tab:hover { border-color: var(--color-primary); color: var(--color-text); }
.mode-tab.active {
  background: var(--color-primary-gradient);
  border-color: transparent;
  color: var(--color-primary-text);
  font-weight: 600;
}
</style>

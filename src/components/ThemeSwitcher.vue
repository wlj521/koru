<script setup lang="ts">
import { useThemeStore, THEMES } from '../stores/theme'

const themeStore = useThemeStore()
</script>

<template>
  <div class="theme-switcher">
    <button
      v-for="t in THEMES"
      :key="t.name"
      class="theme-card"
      :class="{ active: themeStore.theme === t.name }"
      type="button"
      @click="themeStore.setTheme(t.name)"
    >
      <div class="theme-preview" :style="{ background: t.bgPreview }">
        <span class="preview-accent" :style="{ background: t.accentPreview }"></span>
        <span class="preview-line" :style="{ background: t.textPreview, opacity: 0.5 }"></span>
        <span class="preview-line short" :style="{ background: t.textPreview, opacity: 0.3 }"></span>
      </div>
      <span class="theme-name">{{ t.label }}</span>
      <span class="theme-desc">{{ t.description }}</span>
    </button>
  </div>
</template>

<style scoped>
.theme-switcher {
  display: flex;
  gap: 8px;
  padding: 8px;
}

.theme-card {
  width: 80px;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 6px;
  padding: 8px 6px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-md);
  background: transparent;
  cursor: pointer;
  transition: all 0.15s ease;
  color: var(--color-text-secondary);
  font-family: inherit;
}

.theme-card:hover {
  border-color: var(--color-border-strong);
  background: var(--color-panel);
}

.theme-card.active {
  border-color: var(--color-primary);
  background: var(--color-primary-soft);
}

.theme-preview {
  width: 100%;
  height: 44px;
  border-radius: 6px;
  border: 1px solid var(--color-border);
  overflow: hidden;
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  justify-content: center;
  gap: 4px;
  padding: 8px;
}

.preview-accent {
  width: 14px;
  height: 3px;
  border-radius: 2px;
}

.preview-line {
  height: 2px;
  border-radius: 1px;
  width: 100%;
}

.preview-line.short {
  width: 60%;
}

.theme-name {
  font-size: 11px;
  font-weight: 600;
  color: var(--color-text);
}

.theme-desc {
  font-size: 9px;
  color: var(--color-text-muted);
}
</style>

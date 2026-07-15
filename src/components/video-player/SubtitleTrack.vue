<script setup lang="ts">
export interface SubtitleOption {
  lang: string
  url: string
}

defineProps<{
  subtitles: SubtitleOption[]
  activeSubtitle: string | null
}>()

const emit = defineEmits<{
  select: [lang: string | null]
}>()
</script>

<template>
  <div class="subtitle-menu">
    <button
      class="subtitle-item"
      :class="{ active: activeSubtitle === null }"
      @click="emit('select', null)"
    >
      关闭字幕
    </button>
    <button
      v-for="sub in subtitles"
      :key="sub.lang"
      class="subtitle-item"
      :class="{ active: activeSubtitle === sub.lang }"
      @click="emit('select', sub.lang)"
    >
      {{ sub.lang }}
    </button>
  </div>
</template>

<style scoped>
.subtitle-menu {
  position: absolute;
  bottom: 60px;
  right: 16px;
  background: rgba(30, 30, 50, 0.95);
  border-radius: 8px;
  padding: 6px;
  min-width: 120px;
  z-index: 10;
  box-shadow: 0 4px 12px rgba(0,0,0,0.5);
}

.subtitle-item {
  display: block;
  width: 100%;
  padding: 8px 12px;
  background: none;
  border: none;
  color: #e0e0e0;
  text-align: left;
  cursor: pointer;
  border-radius: 4px;
  font-size: 13px;
  transition: background 0.15s;
}

.subtitle-item:hover {
  background: rgba(255,255,255,0.1);
}

.subtitle-item.active {
  color: #7c5cff;
  font-weight: 600;
}
</style>

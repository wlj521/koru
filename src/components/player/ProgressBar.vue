<script setup lang="ts">
const props = defineProps<{ currentTime: number; duration: number }>()
const emit = defineEmits<{ seek: [time: number] }>()

function fmt(s: number): string {
  if (!s || !isFinite(s)) return '0:00'
  const m = Math.floor(s / 60)
  return m + ':' + Math.floor(s % 60).toString().padStart(2, '0')
}
function onClick(e: MouseEvent) {
  const bar = e.currentTarget as HTMLDivElement
  if (!props.duration) return
  const r = bar.getBoundingClientRect()
  emit('seek', Math.max(0, Math.min(1, (e.clientX - r.left) / r.width)) * props.duration)
}
function onDrag(e: MouseEvent) { if (e.buttons & 1) onClick(e) }
</script>

<template>
  <div class="progress-section">
    <div class="progress-times">
      <span>{{ fmt(currentTime) }}</span>
      <span>{{ fmt(duration) }}</span>
    </div>
    <div class="progress-track" @mousedown="onClick" @mousemove="onDrag">
      <div class="progress-fill" :style="{ width: (duration > 0 ? (currentTime / duration) * 100 : 0) + '%' }"></div>
    </div>
  </div>
</template>

<style scoped>
.progress-section { width: 100%; padding-top: 16px; }
.progress-times {
  display: flex; justify-content: space-between;
  font-size: 10px; font-family: var(--font-mono, monospace);
  color: var(--color-text-muted); margin-bottom: 8px; font-weight: 500;
}
.progress-track {
  width: 100%; height: 4px; background: var(--color-border-strong);
  border-radius: 999px; cursor: pointer; position: relative;
  transition: height 0.2s ease;
}
.progress-track:hover { height: 6px; }
.progress-fill {
  height: 100%; background: var(--color-primary-gradient);
  border-radius: 999px; transition: width 0.15s linear; position: relative;
}
.progress-fill::after {
  content: ''; position: absolute; right: -6px; top: 50%;
  transform: translateY(-50%) scale(0); width: 14px; height: 14px;
  border-radius: 50%; background: #fff;
  box-shadow: 0 1px 4px rgba(0,0,0,0.2), 0 0 8px var(--color-primary-soft);
  transition: transform 0.2s cubic-bezier(0.34, 1.56, 0.64, 1);
}
.progress-track:hover .progress-fill::after { transform: translateY(-50%) scale(1); }
</style>

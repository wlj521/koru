<script setup lang="ts">
const props = defineProps<{
  currentTime: number
  duration: number
}>()

const emit = defineEmits<{
  seek: [time: number]
}>()

function formatTime(s: number): string {
  if (!s || !isFinite(s)) return '0:00'
  const m = Math.floor(s / 60)
  const sec = Math.floor(s % 60)
  return m + ':' + sec.toString().padStart(2, '0')
}

function onClickBar(e: MouseEvent) {
  const bar = e.currentTarget as HTMLDivElement
  if (!props.duration) return
  const rect = bar.getBoundingClientRect()
  const ratio = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width))
  emit('seek', ratio * props.duration)
}

function onDrag(e: MouseEvent) {
  if (!(e.buttons & 1)) return
  onClickBar(e)
}
</script>

<template>
  <div class="progress-section">
    <div class="progress-times">
      <span>{{ formatTime(currentTime) }}</span>
      <span>{{ formatTime(duration) }}</span>
    </div>
    <div class="progress-bar" @mousedown="onClickBar" @mousemove="onDrag">
      <div class="progress-fill" :style="{ width: (duration > 0 ? (currentTime / duration) * 100 : 0) + '%' }"></div>
    </div>
  </div>
</template>

<style scoped>
.progress-section { width: 100%; }
.progress-times {
  display: flex; justify-content: space-between;
  font-size: 10px; font-family: var(--font-mono, monospace);
  color: var(--text-muted, #5A5E6E); margin-bottom: 6px;
}
.progress-bar {
  width: 100%; height: 4px; background: rgba(255,255,255,0.06);
  border-radius: 999px; cursor: pointer; position: relative;
  transition: height 0.15s ease;
}
.progress-bar:hover { height: 6px; }
.progress-fill {
  height: 100%; border-radius: 999px;
  background: linear-gradient(135deg, #60A5FA, #34D399);
  transition: width 0.1s linear; position: relative;
}
.progress-fill::after {
  content: ''; position: absolute; right: -5px; top: 50%;
  transform: translateY(-50%) scale(0); width: 12px; height: 12px;
  border-radius: 50%; background: #fff;
  box-shadow: 0 0 8px rgba(96,165,250,0.4); transition: transform 0.15s ease;
}
.progress-bar:hover .progress-fill::after { transform: translateY(-50%) scale(1); }
</style>

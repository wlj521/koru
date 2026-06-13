<script setup lang="ts">
import type { CompressParams } from './types'
defineProps<{ params: CompressParams }>()
const emit = defineEmits<{ update: [field: string, value: any] }>()

const codecOpts = [
  { value: 'aac', label: 'AAC' },
  { value: 'libmp3lame', label: 'MP3' },
  { value: 'flac', label: 'FLAC (无损)' },
  { value: 'libopus', label: 'Opus' },
  { value: 'copy', label: '不转换' },
]
const bitrateOpts = ['64k', '96k', '128k', '160k', '192k', '256k', '320k']
const srOpts = [{ value: null, label: '原始' }, { value: '44100', label: '44.1kHz' }, { value: '48000', label: '48kHz' }]
const chOpts = ['原始', '立体声', '单声道']
</script>

<template>
  <div class="tab-body">
    <div class="field">
      <label>编码器</label>
      <select :value="params.audio_codec" @change="emit('update', 'audio_codec', ($event.target as HTMLSelectElement).value)">
        <option v-for="o in codecOpts" :key="o.value" :value="o.value">{{ o.label }}</option>
      </select>
    </div>
    <div class="field">
      <label>码率</label>
      <select :value="params.audio_bitrate" @change="emit('update', 'audio_bitrate', ($event.target as HTMLSelectElement).value)">
        <option v-for="b in bitrateOpts" :key="b" :value="b">{{ b }}</option>
      </select>
    </div>
    <div class="field">
      <label>采样率</label>
      <select :value="params.audio_sample_rate" @change="emit('update', 'audio_sample_rate', ($event.target as HTMLSelectElement).value ? Number(($event.target as HTMLSelectElement).value) : null)">
        <option v-for="o in srOpts" :key="o.label" :value="o.value">{{ o.label }}</option>
      </select>
    </div>
    <div class="field">
      <label>声道</label>
      <select :value="params.audio_channels" @change="emit('update', 'audio_channels', ($event.target as HTMLSelectElement).value)">
        <option v-for="c in chOpts" :key="c" :value="c">{{ c }}</option>
      </select>
    </div>
  </div>
</template>

<style scoped>
.tab-body { display: flex; flex-direction: column; gap: 10px; }
.field { display: flex; flex-direction: column; gap: 4px; }
.field label { font-size: 11px; color: var(--color-text-muted); font-weight: 500; }
.field select {
  height: 30px; padding: 0 8px;
  border: 1px solid var(--color-input-border); border-radius: 6px;
  background: var(--color-input-bg); color: var(--color-text); font-size: var(--font-size-xs);
}
</style>

<script setup lang="ts">
interface VideoInfo {
  file_name: string
  file_path: string
  file_size: number
  duration: number
  width: number
  height: number
  frame_rate: number
  video_codec: string
  audio_codec: string
  bit_rate: number
  format_name: string
}

defineProps<{
  info: VideoInfo | null
  loading: boolean
  error: string
}>()

const emit = defineEmits<{
  close: []
}>()

function formatBytes(bytes: number) {
  if (!bytes) return '未知'
  const units = ['B', 'KB', 'MB', 'GB', 'TB']
  let value = bytes
  let unit = 0
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024
    unit++
  }
  return `${value.toFixed(unit === 0 ? 0 : 2)} ${units[unit]}`
}

function formatDuration(seconds: number) {
  if (!Number.isFinite(seconds) || seconds <= 0) return '未知'
  const hours = Math.floor(seconds / 3600)
  const minutes = Math.floor((seconds % 3600) / 60)
  const secs = Math.floor(seconds % 60)
  return hours > 0
    ? `${hours}:${String(minutes).padStart(2, '0')}:${String(secs).padStart(2, '0')}`
    : `${minutes}:${String(secs).padStart(2, '0')}`
}

function formatBitRate(bitRate: number) {
  if (!bitRate) return '未知'
  return bitRate >= 1_000_000
    ? `${(bitRate / 1_000_000).toFixed(2)} Mbps`
    : `${Math.round(bitRate / 1000)} Kbps`
}
</script>

<template>
  <aside class="info-panel" @click.stop @dblclick.stop>
    <div class="panel-header">
      <div>
        <div class="panel-title">视频信息</div>
        <div class="panel-subtitle">FFprobe 媒体分析</div>
      </div>
      <button class="close-btn" type="button" title="关闭" @click="emit('close')">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round">
          <path d="M6 6l12 12M18 6 6 18" />
        </svg>
      </button>
    </div>

    <div v-if="loading" class="panel-state">
      <span class="spinner" />
      <span>正在读取视频信息...</span>
    </div>

    <div v-else-if="error" class="panel-state error-state">
      <span>{{ error }}</span>
    </div>

    <div v-else-if="info" class="info-content">
      <section class="file-summary">
        <div class="file-name" :title="info.file_name">{{ info.file_name }}</div>
        <div class="file-path" :title="info.file_path">{{ info.file_path }}</div>
      </section>

      <section class="info-section">
        <div class="section-title">文件</div>
        <div class="info-row"><span>大小</span><strong>{{ formatBytes(info.file_size) }}</strong></div>
        <div class="info-row"><span>时长</span><strong>{{ formatDuration(info.duration) }}</strong></div>
        <div class="info-row"><span>封装格式</span><strong>{{ info.format_name || '未知' }}</strong></div>
        <div class="info-row"><span>总码率</span><strong>{{ formatBitRate(info.bit_rate) }}</strong></div>
      </section>

      <section class="info-section">
        <div class="section-title">视频</div>
        <div class="info-row"><span>分辨率</span><strong>{{ info.width && info.height ? `${info.width} × ${info.height}` : '未知' }}</strong></div>
        <div class="info-row"><span>帧率</span><strong>{{ info.frame_rate ? `${info.frame_rate.toFixed(2)} FPS` : '未知' }}</strong></div>
        <div class="info-row"><span>编码</span><strong>{{ info.video_codec || '未知' }}</strong></div>
      </section>

      <section class="info-section">
        <div class="section-title">音频</div>
        <div class="info-row"><span>编码</span><strong>{{ info.audio_codec || '无音轨' }}</strong></div>
      </section>
    </div>
  </aside>
</template>

<style scoped>
.info-panel {
  position: absolute;
  top: 14px;
  right: 14px;
  bottom: 76px;
  width: 292px;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  border: 1px solid rgba(255, 255, 255, 0.14);
  border-radius: 12px;
  color: #e5e7eb;
  background: rgba(18, 18, 25, 0.94);
  box-shadow: 0 16px 42px rgba(0, 0, 0, 0.42);
  backdrop-filter: blur(18px);
  z-index: 18;
}

.panel-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 12px 10px 10px 14px;
  border-bottom: 1px solid rgba(255, 255, 255, 0.08);
}

.panel-title {
  color: #fff;
  font-size: 13px;
  font-weight: 600;
}

.panel-subtitle {
  margin-top: 2px;
  color: rgba(255, 255, 255, 0.4);
  font-size: 9px;
  text-transform: uppercase;
}

.close-btn {
  width: 28px;
  height: 28px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  padding: 0;
  border: none;
  border-radius: 6px;
  color: rgba(255, 255, 255, 0.6);
  background: transparent;
  cursor: pointer;
}

.close-btn:hover {
  color: #fff;
  background: rgba(255, 255, 255, 0.1);
}

.close-btn svg {
  width: 15px;
  height: 15px;
}

.panel-state {
  flex: 1;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  color: rgba(255, 255, 255, 0.5);
  font-size: 11px;
}

.error-state {
  padding: 20px;
  color: #fca5a5;
  line-height: 1.5;
  text-align: center;
}

.spinner {
  width: 16px;
  height: 16px;
  border: 2px solid rgba(255, 255, 255, 0.16);
  border-top-color: #22d3a6;
  border-radius: 50%;
  animation: spin 0.8s linear infinite;
}

@keyframes spin {
  to { transform: rotate(360deg); }
}

.info-content {
  overflow-y: auto;
  padding: 12px;
  scrollbar-width: thin;
  scrollbar-color: rgba(255, 255, 255, 0.18) transparent;
}

.file-summary {
  padding: 10px;
  border-radius: 8px;
  background: rgba(255, 255, 255, 0.055);
}

.file-name {
  overflow: hidden;
  color: #fff;
  font-size: 11px;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.file-path {
  display: -webkit-box;
  margin-top: 5px;
  overflow: hidden;
  color: rgba(255, 255, 255, 0.38);
  font-size: 9px;
  line-height: 1.35;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  word-break: break-all;
}

.info-section {
  margin-top: 14px;
}

.section-title {
  margin-bottom: 5px;
  padding: 0 2px;
  color: rgba(255, 255, 255, 0.38);
  font-size: 9px;
  font-weight: 600;
  letter-spacing: 0.08em;
  text-transform: uppercase;
}

.info-row {
  min-height: 30px;
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 14px;
  padding: 7px 8px;
  border-bottom: 1px solid rgba(255, 255, 255, 0.055);
  font-size: 10px;
}

.info-row span {
  flex-shrink: 0;
  color: rgba(255, 255, 255, 0.45);
}

.info-row strong {
  color: rgba(255, 255, 255, 0.8);
  font-weight: 500;
  line-height: 1.35;
  text-align: right;
  word-break: break-word;
}
</style>

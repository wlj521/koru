<script setup lang="ts">
import { useMediaTool } from '../composables/useMediaTool'

const { jobs, cancelJob, dismissJob } = useMediaTool()

const modeLabel: Record<string, string> = {
  convert: '转换为 MP4',
  extract_audio: '提取音频',
}
</script>

<template>
  <Teleport to="body">
    <div v-if="jobs.length" class="media-tool-panel" role="status" aria-live="polite">
      <div v-for="job in jobs" :key="job.id" class="job-card" :class="job.status">
        <div class="job-head">
          <span class="job-title">{{ modeLabel[job.mode] || job.mode }}</span>
          <span class="job-state">
            <template v-if="job.status === 'processing'">{{ job.progress }}%</template>
            <template v-else-if="job.status === 'completed'">已完成</template>
            <template v-else>失败</template>
          </span>
        </div>

        <div class="job-name" :title="job.filename">{{ job.filename }}</div>

        <div v-if="job.status === 'processing'" class="job-progress">
          <div class="bar"><div class="fill" :style="{ width: job.progress + '%' }"></div></div>
          <button type="button" class="job-btn" @click="cancelJob(job.id)">取消</button>
        </div>

        <div v-else-if="job.status === 'failed'" class="job-footer">
          <span class="job-error" :title="job.error">{{ job.error }}</span>
          <button type="button" class="job-btn" @click="dismissJob(job.id)">关闭</button>
        </div>

        <div v-else class="job-progress">
          <div class="bar"><div class="fill done" style="width:100%"></div></div>
          <svg class="check" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round">
            <polyline points="20 6 9 17 4 12"/>
          </svg>
        </div>
      </div>
    </div>
  </Teleport>
</template>

<style scoped>
.media-tool-panel {
  position: fixed;
  right: 14px;
  bottom: 14px;
  z-index: 240;
  display: flex;
  flex-direction: column;
  gap: 8px;
  width: 300px;
}

.job-card {
  padding: 10px 12px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-md);
  background: var(--color-contextmenu-bg);
  box-shadow: var(--shadow-md);
  backdrop-filter: blur(18px);
  -webkit-backdrop-filter: blur(18px);
  animation: mtSlideIn 0.22s ease;
}

.job-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.job-title {
  color: var(--color-text);
  font-size: var(--font-size-sm);
  font-weight: 600;
}

.job-state {
  color: var(--color-text-muted);
  font-family: var(--font-mono);
  font-size: var(--font-size-xs);
}

.job-card.completed .job-state { color: var(--color-status-completed); }
.job-card.failed .job-state { color: var(--color-status-failed); }

.job-name {
  margin-top: 3px;
  overflow: hidden;
  color: var(--color-text-secondary);
  font-size: var(--font-size-xs);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.job-progress {
  margin-top: 8px;
  display: flex;
  align-items: center;
  gap: 8px;
}

.bar {
  flex: 1;
  height: 6px;
  border-radius: 999px;
  background: var(--color-panel);
  overflow: hidden;
}

.fill {
  height: 100%;
  border-radius: 999px;
  background: var(--color-primary);
  transition: width 0.25s ease;
}

.fill.done { background: var(--color-status-completed); }

.check {
  width: 16px;
  height: 16px;
  flex-shrink: 0;
  color: var(--color-status-completed);
}

.job-footer {
  margin-top: 8px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.job-error {
  min-width: 0;
  overflow: hidden;
  color: var(--color-status-failed);
  font-size: 11px;
  line-height: 1.35;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.job-btn {
  flex-shrink: 0;
  height: 24px;
  padding: 0 10px;
  border: 1px solid var(--color-input-border);
  border-radius: var(--radius-sm);
  color: var(--color-text-secondary);
  background: var(--color-input-bg);
  cursor: pointer;
  font-size: 11px;
  font-weight: 500;
  transition: all 0.12s ease;
}

.job-btn:hover {
  color: var(--color-text);
  border-color: var(--color-primary);
}

@keyframes mtSlideIn {
  from { opacity: 0; transform: translateY(8px); }
  to { opacity: 1; transform: translateY(0); }
}
</style>

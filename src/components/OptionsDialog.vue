<script setup lang="ts">
import { ref } from 'vue'

const emit = defineEmits<{ close: [] }>()
const extensionPath = ref('extension/dist')

function copyPath() {
  navigator.clipboard.writeText(extensionPath.value)
}

function openExtensionPage() {
  window.open('chrome://extensions/', '_blank')
}
</script>

<template>
  <div class="overlay" @click.self="emit('close')">
    <div class="dialog">
      <div class="dialog-header">
        <svg class="dialog-header-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <circle cx="12" cy="12" r="3"/><path d="M19.4,15a1.65,1.65,0,0,0,.33,1.82l.06.06a2,2,0,1,1-2.83,2.83l-.06-.06a1.65,1.65,0,0,0-1.82-.33,1.65,1.65,0,0,0-1,1.51V21a2,2,0,0,1-4,0v-.09A1.65,1.65,0,0,0,9,19.4a1.65,1.65,0,0,0-1.82.33l-.06.06a2,2,0,1,1-2.83-2.83l.06-.06A1.65,1.65,0,0,0,4.68,15a1.65,1.65,0,0,0-1.51-1H3a2,2,0,0,1,0-4h.09A1.65,1.65,0,0,0,4.6,9a1.65,1.65,0,0,0-.33-1.82l-.06-.06a2,2,0,1,1,2.83-2.83l.06.06A1.65,1.65,0,0,0,9,4.68a1.65,1.65,0,0,0,1-1.51V3a2,2,0,0,1,4,0v.09a1.65,1.65,0,0,0,1,1.51,1.65,1.65,0,0,0,1.82-.33l.06-.06a2,2,0,1,1,2.83,2.83l-.06.06A1.65,1.65,0,0,0,19.4,9a1.65,1.65,0,0,0,1.51,1H21a2,2,0,0,1,0,4h-.09a1.65,1.65,0,0,0-1.51,1z"/>
        </svg>
        <span>选项</span>
      </div>
      <div class="dialog-body">
        <div class="option-section">
          <label class="option-label">浏览器扩展路径</label>
          <div class="option-input-row">
            <input v-model="extensionPath" readonly class="option-input" />
            <button class="btn btn-copy" @click="copyPath">
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                <rect x="9" y="9" width="13" height="13" rx="2" ry="2"/><path d="M5,15H4a2,2,0,0,1-2-2V4a2,2,0,0,1,2-2H9a2,2,0,0,1,2,2v1"/>
              </svg>
              复制
            </button>
          </div>
        </div>
        <div class="option-section">
          <label class="option-label">浏览器扩展管理</label>
          <button class="btn btn-link" @click="openExtensionPage">
            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
              <path d="M18,13v6a2,2,0,0,1-2,2H5a2,2,0,0,1-2-2V8a2,2,0,0,1,2-2H11"/>
              <polyline points="15,3 21,3 21,9"/><line x1="10" y1="14" x2="21" y2="3"/>
            </svg>
            打开扩展管理页面
          </button>
        </div>
      </div>
      <div class="dialog-footer">
        <button class="btn btn-close" @click="emit('close')">关闭</button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.overlay {
  position: fixed;
  inset: 0;
  background: rgba(0, 0, 0, 0.4);
  backdrop-filter: blur(8px);
  -webkit-backdrop-filter: blur(8px);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 100;
}
.dialog {
  background: rgba(255, 255, 255, 0.08);
  backdrop-filter: blur(24px);
  -webkit-backdrop-filter: blur(24px);
  border-radius: var(--radius-lg);
  border: 1px solid rgba(255, 255, 255, 0.1);
  box-shadow:
    0 25px 50px -12px rgba(0, 0, 0, 0.5),
    inset 0 1px 0 rgba(255, 255, 255, 0.1);
  width: 480px;
  overflow: hidden;
}
.dialog-header {
  padding: var(--spacing-4) var(--spacing-5);
  font-size: var(--font-size-md);
  font-weight: 600;
  border-bottom: 1px solid rgba(255, 255, 255, 0.08);
  display: flex;
  align-items: center;
  gap: var(--spacing-2);
  color: var(--color-text);
}
.dialog-header-icon {
  width: 18px;
  height: 18px;
  color: var(--color-text-muted);
}
.dialog-body {
  padding: var(--spacing-5);
  display: flex;
  flex-direction: column;
  gap: var(--spacing-5);
}
.option-section {
  display: flex;
  flex-direction: column;
  gap: var(--spacing-2);
}
.option-label {
  font-size: var(--font-size-xxs);
  font-weight: 600;
  color: var(--color-text-muted);
  text-transform: uppercase;
  letter-spacing: 0.8px;
}
.option-input-row {
  display: flex;
  gap: var(--spacing-2);
}
.option-input {
  flex: 1;
  padding: var(--spacing-2) var(--spacing-3);
  border: 1px solid rgba(255, 255, 255, 0.1);
  border-radius: var(--radius-sm);
  font-size: var(--font-size-sm);
  background: rgba(255, 255, 255, 0.05);
  color: var(--color-text);
  font-family: var(--font-mono);
  transition: all 0.2s ease;
}
.option-input:focus {
  outline: none;
  border-color: var(--color-primary);
  box-shadow: 0 0 0 3px rgba(255, 138, 61, 0.15);
  background: rgba(255, 255, 255, 0.08);
}
.dialog-footer {
  padding: var(--spacing-4) var(--spacing-5);
  display: flex;
  justify-content: flex-end;
  border-top: 1px solid rgba(255, 255, 255, 0.08);
  background: rgba(255, 255, 255, 0.03);
}
.btn {
  padding: var(--spacing-2) var(--spacing-4);
  border: 1px solid rgba(255, 255, 255, 0.1);
  background: rgba(255, 255, 255, 0.05);
  border-radius: var(--radius-sm);
  cursor: pointer;
  font-size: var(--font-size-sm);
  color: var(--color-text-secondary);
  display: flex;
  align-items: center;
  gap: var(--spacing-1);
  transition: all 0.2s ease;
}
.btn:hover {
  background: rgba(255, 255, 255, 0.1);
  color: var(--color-text);
}
.btn-copy {
  white-space: nowrap;
}
.btn-link {
  border-color: transparent;
  background: transparent;
  color: var(--color-primary);
  padding-left: 0;
}
.btn-link:hover {
  background: transparent;
  color: var(--color-primary-hover);
}
.btn-close {
  background: linear-gradient(135deg, var(--color-primary), var(--color-primary-hover));
  color: white;
  border-color: transparent;
  box-shadow: 0 4px 16px var(--color-primary-glow);
}
.btn-close:hover {
  background: linear-gradient(135deg, var(--color-primary-hover), #ea580c);
  box-shadow: 0 6px 24px var(--color-primary-glow);
}
</style>

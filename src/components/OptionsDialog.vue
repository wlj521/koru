<script setup lang="ts">
import { ref } from 'vue'

const emit = defineEmits<{ close: [] }>()
const extensionPath = ref('extension/dist')
const copied = ref(false)

async function copyPath() {
  await navigator.clipboard.writeText(extensionPath.value)
  copied.value = true
  window.setTimeout(() => {
    copied.value = false
  }, 1400)
}

function openExtensionPage() {
  window.open('chrome://extensions/', '_blank')
}
</script>

<template>
  <Teleport to="body">
    <div class="overlay" @click.self="emit('close')">
      <section class="dialog" role="dialog" aria-modal="true" aria-labelledby="options-title">
        <header class="dialog-header">
          <div class="dialog-icon">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
              <circle cx="12" cy="12" r="3"/>
              <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06A1.65 1.65 0 0 0 4.6 15a1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06A1.65 1.65 0 0 0 9 4.6a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06A1.65 1.65 0 0 0 19.4 9c.2.37.31.78.31 1.09H21a2 2 0 0 1 0 4h-.09A1.65 1.65 0 0 0 19.4 15z"/>
            </svg>
          </div>
          <div>
            <h2 id="options-title">选项</h2>
            <p>浏览器扩展与本地消息宿主配置</p>
          </div>
        </header>

        <div class="dialog-body">
          <section class="option-section">
            <label class="option-label" for="extension-path">浏览器扩展路径</label>
            <div class="option-input-row">
              <input id="extension-path" v-model="extensionPath" readonly class="option-input" />
              <button class="btn btn-copy" type="button" @click="copyPath">
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                  <rect x="9" y="9" width="13" height="13" rx="2"/>
                  <path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/>
                </svg>
                {{ copied ? '已复制' : '复制' }}
              </button>
            </div>
          </section>

          <section class="option-section">
            <span class="option-label">扩展管理</span>
            <button class="btn btn-link" type="button" @click="openExtensionPage">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                <path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/>
                <path d="M15 3h6v6"/>
                <path d="M10 14L21 3"/>
              </svg>
              打开扩展管理页面
            </button>
          </section>
        </div>

        <footer class="dialog-footer">
          <button class="btn btn-close" type="button" @click="emit('close')">关闭</button>
        </footer>
      </section>
    </div>
  </Teleport>
</template>

<style scoped>
.overlay {
  position: fixed;
  inset: 0;
  z-index: 100;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 22px;
  background: rgba(4, 6, 16, 0.58);
  backdrop-filter: blur(16px);
  -webkit-backdrop-filter: blur(16px);
}

.dialog {
  width: min(500px, 100%);
  overflow: hidden;
  border: 1px solid rgba(255, 255, 255, 0.14);
  border-radius: var(--radius-lg);
  background: linear-gradient(145deg, rgba(255, 255, 255, 0.14), rgba(255, 255, 255, 0.065));
  box-shadow: var(--shadow-lg), inset 0 1px 0 rgba(255, 255, 255, 0.18);
}

.dialog-header {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 18px 20px;
  border-bottom: 1px solid rgba(255, 255, 255, 0.09);
}

.dialog-icon {
  width: 40px;
  height: 40px;
  display: grid;
  place-items: center;
  flex: 0 0 auto;
  border-radius: var(--radius-md);
  color: var(--color-accent-teal);
  background: rgba(45, 212, 191, 0.12);
  border: 1px solid rgba(45, 212, 191, 0.22);
}

.dialog-icon svg {
  width: 20px;
  height: 20px;
}

.dialog-header h2 {
  color: white;
  font-size: 11px;
  line-height: 1.2;
}

.dialog-header p {
  margin-top: 4px;
  color: var(--color-text-muted);
  font-size: 11px;
}

.dialog-body {
  display: flex;
  flex-direction: column;
  gap: 17px;
  padding: 18px 20px;
}

.option-section {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.option-label {
  color: var(--color-text-muted);
  font-size: 10px;
  font-weight: 400;
  letter-spacing: 0.7px;
  text-transform: uppercase;
}

.option-input-row {
  display: flex;
  gap: 9px;
}

.option-input {
  min-width: 0;
  flex: 1;
  height: 38px;
  padding: 0 12px;
  border: 1px solid rgba(255, 255, 255, 0.12);
  border-radius: var(--radius-md);
  outline: none;
  color: white;
  background: rgba(255, 255, 255, 0.07);
  font-family: var(--font-mono);
  font-size: 11px;
}

.dialog-footer {
  display: flex;
  justify-content: flex-end;
  padding: 16px 20px 18px;
  border-top: 1px solid rgba(255, 255, 255, 0.09);
}

.btn {
  height: 36px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 7px;
  padding: 0 14px;
  border: 1px solid rgba(255, 255, 255, 0.12);
  border-radius: var(--radius-md);
  color: var(--color-text-secondary);
  background: rgba(255, 255, 255, 0.07);
  cursor: pointer;
  transition: background 0.16s ease, border-color 0.16s ease, color 0.16s ease, box-shadow 0.16s ease;
}

.btn svg {
  width: 15px;
  height: 15px;
}

.btn:hover {
  color: white;
  background: rgba(255, 255, 255, 0.11);
}

.btn-link {
  width: fit-content;
  color: var(--color-accent-teal);
  border-color: rgba(45, 212, 191, 0.2);
  background: rgba(45, 212, 191, 0.09);
}

.btn-copy {
  min-width: 84px;
}

.btn-close {
  color: white;
  border-color: rgba(255, 255, 255, 0.12);
  background: linear-gradient(135deg, var(--color-primary), var(--color-primary-hover));
  box-shadow: var(--shadow-glow-primary);
}
</style>

<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'

const emit = defineEmits<{ close: [] }>()

interface BrowserIntegrationInfo {
  extensionId: string
  extensionPath: string
  extensionInstalled: boolean
  nativeHostPath: string
  nativeManifestPath: string
  chromeRegistered: boolean
  edgeRegistered: boolean
}

const info = ref<BrowserIntegrationInfo | null>(null)
const busyPreparing = ref(false)
const copied = ref<'path' | 'id' | null>(null)
const statusText = ref('')

const nativeReadyText = computed(() => {
  if (!info.value) return '检查中'
  if (info.value.chromeRegistered && info.value.edgeRegistered) return 'Chrome / Edge 已注册'
  if (info.value.chromeRegistered) return 'Chrome 已注册'
  if (info.value.edgeRegistered) return 'Edge 已注册'
  return '未注册'
})

async function refreshInfo() {
  info.value = await invoke<BrowserIntegrationInfo>('browser_integration_info')
}

async function prepareIntegration() {
  busyPreparing.value = true
  statusText.value = ''
  try {
    info.value = await invoke<BrowserIntegrationInfo>('prepare_browser_integration')
    statusText.value = '浏览器集成已准备好'
  } catch (error) {
    statusText.value = String(error)
  } finally {
    busyPreparing.value = false
  }
}

async function copyValue(value: string | undefined, type: 'path' | 'id') {
  if (!value) return
  await navigator.clipboard.writeText(value)
  copied.value = type
  window.setTimeout(() => {
    copied.value = null
  }, 1400)
}

async function revealExtensionDir() {
  try {
    await invoke('reveal_browser_extension_dir')
    await refreshInfo()
  } catch (error) {
    statusText.value = String(error)
  }
}

async function openExtensions(browser: 'chrome' | 'edge') {
  try {
    await invoke('open_browser_extensions', { browser })
  } catch (error) {
    statusText.value = String(error)
  }
}

onMounted(refreshInfo)
</script>

<template>
  <Teleport to="body">
    <div class="overlay" @click.self="emit('close')">
      <section class="dialog" role="dialog" aria-modal="true" aria-labelledby="options-title">
        <header class="dialog-header">
          <div class="dialog-icon">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
              <path d="M12 3l7 4v5c0 4.3-2.8 7.8-7 9-4.2-1.2-7-4.7-7-9V7l7-4z"/>
              <path d="M9.5 12l1.7 1.7 3.5-4"/>
            </svg>
          </div>
          <div>
            <h2 id="options-title">浏览器集成</h2>
            <p>扩展 ID 固定，Native Messaging 自动写入 Chrome / Edge 当前用户配置。</p>
          </div>
        </header>

        <div class="dialog-body">
          <section class="status-row">
            <div>
              <span class="eyebrow">扩展 ID</span>
              <strong>{{ info?.extensionId || '读取中' }}</strong>
            </div>
            <button class="icon-btn" type="button" title="复制扩展 ID" @click="copyValue(info?.extensionId, 'id')">
              <svg v-if="copied !== 'id'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                <rect x="9" y="9" width="13" height="13" rx="2"/>
                <path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/>
              </svg>
              <svg v-else viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                <path d="M20 6L9 17l-5-5"/>
              </svg>
            </button>
          </section>

          <section class="status-grid">
            <div class="status-cell">
              <span class="eyebrow">扩展目录</span>
              <strong :class="{ muted: !info?.extensionInstalled }">
                {{ info?.extensionInstalled ? '已准备' : '未准备' }}
              </strong>
            </div>
            <div class="status-cell">
              <span class="eyebrow">NMH</span>
              <strong :class="{ muted: nativeReadyText === '未注册' }">{{ nativeReadyText }}</strong>
            </div>
          </section>

          <section class="option-section">
            <label class="option-label" for="extension-path">加载已解压扩展时选择这个目录</label>
            <div class="option-input-row">
              <input id="extension-path" :value="info?.extensionPath || ''" readonly class="option-input" />
              <button class="btn btn-copy" type="button" @click="copyValue(info?.extensionPath, 'path')">
                <svg v-if="copied !== 'path'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                  <rect x="9" y="9" width="13" height="13" rx="2"/>
                  <path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/>
                </svg>
                <svg v-else viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                  <path d="M20 6L9 17l-5-5"/>
                </svg>
                {{ copied === 'path' ? '已复制' : '复制' }}
              </button>
            </div>
          </section>

          <div class="action-row">
            <button class="btn primary" type="button" :disabled="busyPreparing" @click="prepareIntegration">
              <svg v-if="!busyPreparing" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                <path d="M12 3v12"/>
                <path d="M7 10l5 5 5-5"/>
                <path d="M5 21h14"/>
              </svg>
              <svg v-else class="spinner" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                <path d="M21 12a9 9 0 1 1-6.2-8.6"/>
              </svg>
              {{ busyPreparing ? '准备中' : '准备浏览器集成' }}
            </button>
            <button class="btn" type="button" @click="revealExtensionDir">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                <path d="M3 7h5l2 2h11v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>
                <path d="M3 7V5a2 2 0 0 1 2-2h4l2 2h4"/>
              </svg>
              打开目录
            </button>
          </div>

          <div class="action-row">
            <button class="btn btn-link" type="button" @click="openExtensions('chrome')">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                <path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/>
                <path d="M15 3h6v6"/>
                <path d="M10 14L21 3"/>
              </svg>
              Chrome 扩展页
            </button>
            <button class="btn btn-link" type="button" @click="openExtensions('edge')">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                <path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/>
                <path d="M15 3h6v6"/>
                <path d="M10 14L21 3"/>
              </svg>
              Edge 扩展页
            </button>
          </div>

          <p v-if="statusText" class="status-message">{{ statusText }}</p>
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
  width: min(560px, 100%);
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
  font-size: 14px;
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
  gap: 14px;
  padding: 18px 20px;
}

.status-row,
.status-grid,
.option-section {
  border: 1px solid rgba(255, 255, 255, 0.1);
  border-radius: var(--radius-md);
  background: rgba(255, 255, 255, 0.055);
}

.status-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 12px;
}

.status-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
}

.status-cell {
  display: flex;
  flex-direction: column;
  gap: 5px;
  padding: 12px;
}

.status-cell + .status-cell {
  border-left: 1px solid rgba(255, 255, 255, 0.08);
}

.eyebrow,
.option-label {
  color: var(--color-text-muted);
  font-size: 10px;
  font-weight: 400;
  letter-spacing: 0.7px;
  text-transform: uppercase;
}

strong {
  color: white;
  font-family: var(--font-mono);
  font-size: 12px;
  font-weight: 500;
  overflow-wrap: anywhere;
}

strong.muted {
  color: var(--color-text-muted);
}

.option-section {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 12px;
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

.action-row {
  display: flex;
  flex-wrap: wrap;
  gap: 9px;
}

.dialog-footer {
  display: flex;
  justify-content: flex-end;
  padding: 16px 20px 18px;
  border-top: 1px solid rgba(255, 255, 255, 0.09);
}

.btn,
.icon-btn {
  height: 36px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 7px;
  border: 1px solid rgba(255, 255, 255, 0.12);
  border-radius: var(--radius-md);
  color: var(--color-text-secondary);
  background: rgba(255, 255, 255, 0.07);
  cursor: pointer;
  transition: background 0.16s ease, border-color 0.16s ease, color 0.16s ease, box-shadow 0.16s ease;
}

.btn {
  padding: 0 14px;
}

.icon-btn {
  width: 36px;
  padding: 0;
  flex: 0 0 auto;
}

.btn svg,
.icon-btn svg {
  width: 15px;
  height: 15px;
}

.btn:hover:not(:disabled),
.icon-btn:hover:not(:disabled) {
  color: white;
  background: rgba(255, 255, 255, 0.11);
}

.btn:disabled {
  color: var(--color-text-disabled);
  cursor: wait;
}

.primary {
  color: white;
  border-color: rgba(45, 212, 191, 0.24);
  background: linear-gradient(135deg, rgba(45, 212, 191, 0.22), rgba(59, 130, 246, 0.16));
}

.btn-link {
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

.status-message {
  min-height: 18px;
  color: var(--color-text-secondary);
  font-size: 11px;
  overflow-wrap: anywhere;
}

.spinner {
  animation: spin 1s linear infinite;
}

@keyframes spin {
  to {
    transform: rotate(360deg);
  }
}
</style>

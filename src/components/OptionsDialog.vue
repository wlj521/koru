<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'

const emit = defineEmits<{ close: [] }>()

interface BrowserIntegrationInfo {
  extensionPath: string
  extensionInstalled: boolean
  nativeHostPath: string
  nativeManifestPath: string
  chromeRegistered: boolean
  edgeRegistered: boolean
}

const info = ref<BrowserIntegrationInfo | null>(null)
const checking = ref(false)
const statusText = ref('')
const extensionUpdated = ref(false)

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

async function checkStatus() {
  checking.value = true
  statusText.value = ''
  try {
    info.value = await invoke<BrowserIntegrationInfo>('browser_integration_info')
    statusText.value = '状态已刷新'
  } catch (error) {
    statusText.value = String(error)
  } finally {
    checking.value = false
  }
}

async function revealExtensionDir() {
  try {
    await invoke('reveal_browser_extension_dir')
    await refreshInfo()
  } catch (error) {
    statusText.value = String(error)
  }
}

async function openBrowserChrome() {
  try {
    await invoke('open_browser_extensions', { browser: 'chrome' })
  } catch (error) {
    statusText.value = String(error)
  }
}

async function openBrowserEdge() {
  try {
    await invoke('open_browser_extensions', { browser: 'edge' })
  } catch (error) {
    statusText.value = String(error)
  }
}

onMounted(async () => {
  await refreshInfo()
  try {
    extensionUpdated.value = await invoke<boolean>('check_extension_update')
  } catch {}
})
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
            <h2 id="options-title">浏览器集成状态</h2>
          </div>
        </header>

        <div class="dialog-body">
          <div v-if="extensionUpdated" class="update-banner">
            检测到新版本扩展，请重启浏览器以完成更新。
          </div>

          <!-- Status grid -->
          <div class="status-grid">
            <div class="status-cell">
              <span class="eyebrow">扩展目录</span>
              <strong :class="{ muted: !info?.extensionInstalled }">
                {{ info?.extensionInstalled ? '✓ 已就绪' : '✗ 未安装' }}
              </strong>
            </div>
            <div class="status-cell">
              <span class="eyebrow">Chrome</span>
              <strong :class="{ muted: !info?.chromeRegistered }">
                {{ info?.chromeRegistered ? '✓ 已注册' : '✗ 未注册' }}
              </strong>
            </div>
            <div class="status-cell">
              <span class="eyebrow">NMH</span>
              <strong :class="{ muted: !(info?.nativeHostPath) }">
                {{ info?.nativeHostPath ? '✓ 已安装' : '✗ 未找到' }}
              </strong>
            </div>
            <div class="status-cell">
              <span class="eyebrow">Edge</span>
              <strong :class="{ muted: !info?.edgeRegistered }">
                {{ info?.edgeRegistered ? '✓ 已注册' : '✗ 未注册' }}
              </strong>
            </div>
          </div>

          <p class="guide-text">
            安装程序已完成集成配置。在浏览器中打开扩展管理页面，开启「开发者模式」，
            点击「加载已解压的扩展程序」，选择下方目录即可。
          </p>

          <div class="action-row">
            <button class="btn primary" type="button" :disabled="checking" @click="checkStatus">
              <svg v-if="!checking" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                <path d="M23 4v6h-6"/>
                <path d="M20.49 15a9 9 0 1 1-2.12-9.36L23 10"/>
              </svg>
              <svg v-else class="spinner" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                <path d="M21 12a9 9 0 1 1-6.2-8.6"/>
              </svg>
              {{ checking ? '检查中...' : '检查状态' }}
            </button>
          </div>

          <section class="option-section">
            <label class="option-label" for="extension-path">加载已解压扩展时选择这个目录</label>
            <div class="option-input-row">
              <input id="extension-path" :value="info?.extensionPath || ''" readonly class="option-input" />
              <button class="btn primary" type="button" @click="revealExtensionDir">
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                  <path d="M3 7h5l2 2h11v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>
                  <path d="M3 7V5a2 2 0 0 1 2-2h4l2 2h4"/>
                </svg>
                打开
              </button>
            </div>
          </section>

          <div class="action-row">
            <button class="btn btn-link" type="button" @click="openBrowserChrome">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                <path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/>
                <path d="M15 3h6v6"/>
                <path d="M10 14L21 3"/>
              </svg>
              打开 Chrome
            </button>
            <button class="btn btn-link" type="button" @click="openBrowserEdge">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                <path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/>
                <path d="M15 3h6v6"/>
                <path d="M10 14L21 3"/>
              </svg>
              打开 Edge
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
  background: var(--color-overlay);
  backdrop-filter: blur(16px);
  -webkit-backdrop-filter: blur(16px);
}

.dialog {
  width: min(560px, 100%);
  overflow: hidden;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-lg);
  background: var(--color-dialog-bg);
  box-shadow: var(--shadow-lg), inset 0 1px 0 var(--color-panel-strong);
}

.dialog-header {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 18px 20px;
  border-bottom: 1px solid var(--color-border);
}

.dialog-icon {
  width: 40px;
  height: 40px;
  display: grid;
  place-items: center;
  flex: 0 0 auto;
  border-radius: var(--radius-md);
  color: var(--color-text);
  background: var(--color-primary-soft);
  border: 1px solid var(--color-primary-soft);
}

.dialog-icon svg {
  width: 20px;
  height: 20px;
}

.dialog-header h2 {
  color: var(--color-text);
  font-size: 14px;
  line-height: 1.2;
}

.dialog-body {
  display: flex;
  flex-direction: column;
  gap: 14px;
  padding: 18px 20px;
}

.status-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  border: 1px solid var(--color-border);
  border-radius: var(--radius-md);
  background: var(--color-panel);
}

.status-cell {
  display: flex;
  flex-direction: column;
  gap: 5px;
  padding: 12px;
}

.status-cell + .status-cell {
  border-left: 1px solid var(--color-border);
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
  color: var(--color-text);
  font-family: var(--font-mono);
  font-size: 12px;
  font-weight: 500;
  overflow-wrap: anywhere;
}

strong.muted {
  color: var(--color-text-muted);
}

.guide-text {
  margin: 0;
  padding: 10px 12px;
  border-radius: var(--radius-md);
  background: var(--color-panel);
  border: 1px solid var(--color-border);
  color: var(--color-text-muted);
  font-size: 11px;
  line-height: 1.7;
}

.guide-text .hl {
  color: var(--color-primary);
}

.update-banner {
  padding: 10px 12px;
  border-radius: var(--radius-md);
  background: var(--color-primary-soft);
  border: 1px solid var(--color-primary-soft);
  color: var(--color-primary);
  font-size: 12px;
  line-height: 1.6;
}

.option-section {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 12px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-md);
  background: var(--color-panel);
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
  border: 1px solid var(--color-input-border);
  border-radius: var(--radius-md);
  outline: none;
  color: var(--color-text);
  background: var(--color-input-bg);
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
  border-top: 1px solid var(--color-border);
}

.btn {
  height: 36px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 7px;
  padding: 0 14px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-md);
  color: var(--color-text-secondary);
  background: var(--color-panel);
  cursor: pointer;
  transition: background 0.16s ease, border-color 0.16s ease, color 0.16s ease, box-shadow 0.16s ease;
}

.btn svg {
  width: 15px;
  height: 15px;
}

.btn:hover:not(:disabled) {
  color: var(--color-text);
  background: var(--color-panel-hover);
}

.btn:disabled {
  color: var(--color-text-disabled);
  cursor: wait;
}

.primary {
  color: var(--color-text-secondary);
  border-color: var(--color-border);
  background: var(--color-panel);
}

.primary:hover:not(:disabled) {
  color: var(--color-text);
  border-color: var(--color-accent-teal);
  background: var(--color-primary-soft);
}

.btn-link {
  color: var(--color-text-secondary);
  border-color: var(--color-border);
  background: var(--color-panel);
}

.btn-link:hover:not(:disabled) {
  color: var(--color-text);
  border-color: var(--color-accent-teal);
  background: var(--color-primary-soft);
}

.btn-close {
  color: var(--color-text-secondary);
  border-color: var(--color-border);
  background: var(--color-panel);
}

.btn-close:hover {
  color: var(--color-primary-text);
  border-color: var(--color-primary);
  background: var(--color-primary);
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

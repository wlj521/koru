<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'

const emit = defineEmits<{ close: [] }>()

// ===== Tabs =====
const activeTab = ref<'browser' | 'intercept' | 'license'>('browser')

type LicenseState = 'trial' | 'trial_ended' | 'activated' | 'expired'

interface LicenseStatus {
  state: LicenseState
  trial_started_at: string
  trial_days_used: number
  trial_days_remaining: number
  trial_completed_downloads: number
  trial_completed_downloads_remaining: number
  plan: string | null
  order: string | null
  expires_at: string | null
}

// ===== File type management =====
const fileTypes = ref<string[]>([])
const interceptEnabled = ref(true)
const newFileType = ref('')

const VIDEO_EXTS = new Set(['3gp','asf','avi','m4v','mkv','mov','mp4','mpe','mpeg','mpg','ogv','qt','rm','rmvb','wmv','flv','webm'])
const AUDIO_EXTS = new Set(['aac','aif','m4a','mp3','mpa','ogg','ra','wav','wma','flac'])
const ARCHIVE_EXTS = new Set(['7z','ace','arj','bz2','gz','gzip','iso','lzh','r0*','r1*','rar','sea','sit','sitx','tar','z','zip'])
const DOCUMENT_EXTS = new Set(['pdf','plj','pps','ppt','tif','tiff','doc','docx','xls','xlsx','txt','md'])

function fileCategory(ext: string): string {
  const lower = ext.toLowerCase().replace(/\*$/, '')
  if (VIDEO_EXTS.has(lower) || VIDEO_EXTS.has(ext)) return 'video'
  if (AUDIO_EXTS.has(lower) || AUDIO_EXTS.has(ext)) return 'audio'
  if (ARCHIVE_EXTS.has(lower) || ARCHIVE_EXTS.has(ext)) return 'archive'
  if (DOCUMENT_EXTS.has(lower) || DOCUMENT_EXTS.has(ext)) return 'document'
  return 'program'
}

async function loadFileTypes() {
  try {
    const config = await invoke<{ file_types: string[]; intercept_enabled: boolean }>('get_file_types')
    fileTypes.value = config.file_types
    interceptEnabled.value = config.intercept_enabled
  } catch (e) {
    console.error('Failed to load file types:', e)
  }
}

async function saveFileTypes() {
  try {
    await invoke('save_file_types', {
      config: { file_types: fileTypes.value, intercept_enabled: interceptEnabled.value },
    })
  } catch (e) {
    console.error('Failed to save file types:', e)
  }
}

function addFileType() {
  const ext = newFileType.value.trim().toLowerCase().replace(/^\./, '')
  if (!ext || fileTypes.value.includes(ext)) return
  fileTypes.value.push(ext)
  newFileType.value = ''
  saveFileTypes()
}

function removeFileType(index: number) {
  fileTypes.value.splice(index, 1)
  saveFileTypes()
}

function resetFileTypes() {
  fileTypes.value = [
    '3gp', '7z', 'aac', 'ace', 'aif', 'apk', 'arj', 'asf', 'avi',
    'bin', 'bz2', 'exe', 'gz', 'gzip', 'img', 'iso', 'lzh',
    'm4a', 'm4v', 'mkv', 'mov', 'mp3', 'mp4', 'mpa', 'mpe', 'mpeg',
    'mpg', 'msi', 'msu', 'ogg', 'ogv', 'pdf', 'plj', 'pps', 'ppt',
    'qt', 'r0*', 'r1*', 'ra', 'rar', 'rm', 'rmvb', 'sea', 'sit',
    'sitx', 'tar', 'tif', 'tiff', 'wav', 'wma', 'wmv', 'z', 'zip',
  ]
  saveFileTypes()
}

function toggleIntercept() {
  interceptEnabled.value = !interceptEnabled.value
  saveFileTypes()
}

// ===== License =====
const licenseStatus = ref<LicenseStatus | null>(null)
const licenseCode = ref('')
const licenseMessage = ref('')
const activatingLicense = ref(false)

function licenseStateText(state: LicenseState) {
  if (state === 'activated') return '已激活'
  if (state === 'expired') return '授权已过期'
  if (state === 'trial_ended') return '试用已结束'
  return '试用中'
}

function licenseHint(status: LicenseStatus | null) {
  if (!status) return '正在读取授权状态...'
  if (status.state === 'activated') return status.expires_at ? `Pro 授权，到期时间 ${status.expires_at}` : 'Pro 永久授权'
  if (status.state === 'expired') return '授权已过期，请输入新的激活码'
  if (status.state === 'trial_ended') return '试用额度已用完，请激活后继续创建下载任务'
  return `剩余 ${status.trial_days_remaining} 天，剩余 ${status.trial_completed_downloads_remaining} 次成功下载`
}

async function loadLicenseStatus() {
  try {
    licenseStatus.value = await invoke<LicenseStatus>('get_license_status')
  } catch (error) {
    licenseMessage.value = String(error)
  }
}

async function activateLicense() {
  const code = licenseCode.value.trim()
  if (!code || activatingLicense.value) return
  activatingLicense.value = true
  licenseMessage.value = ''
  try {
    licenseStatus.value = await invoke<LicenseStatus>('activate_license', { code })
    licenseCode.value = ''
    licenseMessage.value = '激活成功'
  } catch (error) {
    licenseMessage.value = String(error)
  } finally {
    activatingLicense.value = false
  }
}

// ===== Browser integration =====
interface BrowserIntegrationInfo {
  extensionPath: string
  extensionInstalled: boolean
  nativeHostPath: string
  nativeManifestPath: string
  chromeRegistered: boolean
  edgeRegistered: boolean
}

const info = ref<BrowserIntegrationInfo | null>(null)
const statusText = ref('')
const extensionUpdated = ref(false)

async function refreshInfo() {
  info.value = await invoke<BrowserIntegrationInfo>('browser_integration_info')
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
  await loadFileTypes()
  await loadLicenseStatus()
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
            <h2 id="options-title">设置</h2>
          </div>
        </header>

        <!-- Tabs -->
        <div class="tab-bar">
          <button
            class="tab-item"
            :class="{ active: activeTab === 'browser' }"
            type="button"
            @click="activeTab = 'browser'"
          >
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" class="tab-icon">
              <circle cx="12" cy="12" r="10"/>
              <line x1="2" y1="12" x2="22" y2="12"/>
              <path d="M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z"/>
            </svg>
            浏览器集成
          </button>
          <button
            class="tab-item"
            :class="{ active: activeTab === 'intercept' }"
            type="button"
            @click="activeTab = 'intercept'"
          >
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" class="tab-icon">
              <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/>
              <polyline points="7 10 12 15 17 10"/>
              <line x1="12" y1="15" x2="12" y2="3"/>
            </svg>
            下载拦截
          </button>
          <button
            class="tab-item"
            :class="{ active: activeTab === 'license' }"
            type="button"
            @click="activeTab = 'license'"
          >
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" class="tab-icon">
              <rect x="3" y="11" width="18" height="10" rx="2"/>
              <path d="M7 11V7a5 5 0 0 1 10 0v4"/>
            </svg>
            授权
          </button>
        </div>

        <!-- Tab: Browser Integration -->
        <div v-if="activeTab === 'browser'" class="dialog-body">
          <p class="guide-text">
            安装程序已完成集成配置。在浏览器中打开扩展管理页面，开启「开发者模式」，
            点击「加载已解压的扩展程序」，选择下方目录即可。
          </p>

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
        </div>

        <!-- Tab: Download Intercept -->
        <div v-if="activeTab === 'intercept'" class="dialog-body">
          <div class="intercept-header">
            <label class="toggle-label">
              <input type="checkbox" :checked="interceptEnabled" @change="toggleIntercept" />
              <span>启用浏览器下载自动拦截</span>
            </label>
          </div>

          <div class="file-types-toolbar">
            <span class="file-types-count">{{ fileTypes.length }} 个文件类型</span>
            <button class="btn-text" type="button" @click="resetFileTypes">恢复默认</button>
          </div>

          <div class="file-types-list">
            <span v-for="(ext, i) in fileTypes" :key="i" class="file-type-tag" :class="fileCategory(ext)">
              <span class="tag-icon" :class="fileCategory(ext)">
                <svg v-if="fileCategory(ext) === 'video'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                  <path d="M23 7l-7 5 7 5V7z"/><rect x="1" y="5" width="15" height="14" rx="2"/>
                </svg>
                <svg v-else-if="fileCategory(ext) === 'audio'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                  <path d="M9 18V5l12-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/>
                </svg>
                <svg v-else-if="fileCategory(ext) === 'archive'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                  <rect x="2" y="3" width="20" height="18" rx="2"/>
                  <path d="M8 3v4"/><path d="M12 3v4"/><path d="M16 3v4"/>
                  <path d="M8 11h8"/>
                </svg>
                <svg v-else-if="fileCategory(ext) === 'document'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                  <path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><path d="M14 2v6h6"/>
                </svg>
                <svg v-else viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                  <polyline points="16 18 22 12 16 6"/><polyline points="8 6 2 12 8 18"/>
                </svg>
              </span>
              <span class="tag-ext">.{{ ext }}</span>
              <button class="tag-remove" type="button" @click="removeFileType(i)" title="移除">×</button>
            </span>
          </div>

          <div class="file-type-add">
            <input
              v-model="newFileType"
              placeholder="输入扩展名，如 exe"
              class="option-input"
              @keydown.enter="addFileType"
            />
            <button class="btn" type="button" @click="addFileType">添加</button>
          </div>
        </div>

        <!-- Tab: License -->
        <div v-if="activeTab === 'license'" class="dialog-body">
          <p class="guide-text">
            未激活版本可试用 7 天，或成功完成 50 次下载。任一额度用完后，需要激活 Koru 才能继续创建新的下载任务。
          </p>

          <section class="option-section">
            <label class="option-label">授权状态</label>
            <div class="license-status-row">
              <span class="license-badge" :class="licenseStatus?.state || 'trial'">
                {{ licenseStatus ? licenseStateText(licenseStatus.state) : '读取中' }}
              </span>
              <span class="license-hint">{{ licenseHint(licenseStatus) }}</span>
            </div>
          </section>

          <section v-if="licenseStatus && licenseStatus.state !== 'activated'" class="option-section license-grid">
            <div>
              <span class="option-label">试用天数</span>
              <strong>{{ licenseStatus.trial_days_used }} / 7</strong>
            </div>
            <div>
              <span class="option-label">成功下载</span>
              <strong>{{ licenseStatus.trial_completed_downloads }} / 50</strong>
            </div>
          </section>

          <section v-if="licenseStatus && licenseStatus.state === 'activated'" class="option-section license-grid">
            <div v-if="licenseStatus.order">
              <span class="option-label">订单</span>
              <strong>{{ licenseStatus.order }}</strong>
            </div>
            <div v-if="licenseStatus.plan">
              <span class="option-label">版本</span>
              <strong>{{ licenseStatus.plan }}</strong>
            </div>
          </section>

          <section class="option-section">
            <label class="option-label" for="license-code">激活码</label>
            <textarea
              id="license-code"
              v-model="licenseCode"
              class="license-input"
              placeholder="粘贴 KORU1 开头的激活码"
              rows="4"
            />
            <div class="action-row">
              <button class="btn primary" type="button" :disabled="!licenseCode.trim() || activatingLicense" @click="activateLicense">
                {{ activatingLicense ? '激活中...' : '激活' }}
              </button>
              <button class="btn" type="button" @click="loadLicenseStatus">刷新状态</button>
            </div>
            <p v-if="licenseMessage" class="license-message">{{ licenseMessage }}</p>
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
  background: var(--color-overlay);
  backdrop-filter: blur(16px);
  -webkit-backdrop-filter: blur(16px);
}

.dialog {
  width: min(580px, 100%);
  max-height: 80vh;
  display: flex;
  flex-direction: column;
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
  padding: 18px 20px 14px;
  border-bottom: 1px solid var(--color-border);
  flex-shrink: 0;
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
  margin: 0;
  color: var(--color-text);
  font-size: 14px;
  line-height: 1.2;
}

/* ===== Tabs ===== */
.tab-bar {
  display: flex;
  gap: 0;
  border-bottom: 1px solid var(--color-border);
  padding: 0 20px;
  flex-shrink: 0;
}

.tab-item {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 10px 14px;
  border: none;
  border-bottom: 2px solid transparent;
  background: none;
  color: var(--color-text-muted);
  font-size: 12px;
  font-weight: 500;
  cursor: pointer;
  transition: color 0.15s, border-color 0.15s;
  margin-bottom: -1px;
}

.tab-item:hover {
  color: var(--color-text-secondary);
}

.tab-item.active {
  color: var(--color-primary);
  border-bottom-color: var(--color-primary);
}

.tab-icon {
  width: 14px;
  height: 14px;
  flex-shrink: 0;
}

/* ===== Dialog body ===== */
.dialog-body {
  display: flex;
  flex-direction: column;
  gap: 12px;
  padding: 18px 20px;
  overflow-y: auto;
  flex: 1;
  min-height: 0;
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

.option-section {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 12px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-md);
  background: var(--color-panel);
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
  height: 32px;
  padding: 0 10px;
  border: 1px solid var(--color-input-border);
  border-radius: var(--radius-md);
  outline: none;
  color: var(--color-text);
  background: var(--color-input-bg);
  font-family: var(--font-mono);
  font-size: 11px;
}

.option-input:focus {
  border-color: var(--color-primary);
}

.action-row {
  display: flex;
  flex-wrap: wrap;
  gap: 9px;
}

/* ===== Intercept tab ===== */
.intercept-header {
  display: flex;
  align-items: center;
}

.toggle-label {
  display: flex;
  align-items: center;
  gap: 8px;
  color: var(--color-text-secondary);
  font-size: 12px;
  cursor: pointer;
}

.toggle-label input[type="checkbox"] {
  width: 15px;
  height: 15px;
  accent-color: var(--color-primary);
  cursor: pointer;
}

.file-types-toolbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.file-types-count {
  color: var(--color-text-muted);
  font-size: 11px;
}

.btn-text {
  border: none;
  background: none;
  color: var(--color-primary);
  font-size: 11px;
  cursor: pointer;
  padding: 0;
}

.btn-text:hover {
  text-decoration: underline;
}

/* ===== File type tags ===== */
.file-types-list {
  display: flex;
  flex-wrap: wrap;
  gap: 5px;
}

.file-type-tag {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  padding: 3px 7px 3px 5px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-sm, 4px);
  background: var(--color-input-bg);
  color: var(--color-text-secondary);
  font-family: var(--font-mono);
  font-size: 11px;
  transition: border-color 0.12s;
}

.file-type-tag:hover {
  border-color: var(--color-primary);
}

.tag-icon {
  width: 14px;
  height: 14px;
  display: grid;
  place-items: center;
  flex-shrink: 0;
  opacity: 0.7;
}

.tag-icon svg {
  width: 12px;
  height: 12px;
}

.tag-icon.video { color: var(--color-file-video); }
.tag-icon.audio { color: var(--color-file-audio); }
.tag-icon.archive { color: var(--color-file-archive); }
.tag-icon.document { color: var(--color-file-document); }
.tag-icon.program { color: var(--color-file-program); }

.tag-ext {
  line-height: 1;
}

.tag-remove {
  border: none;
  background: none;
  color: var(--color-text-muted);
  cursor: pointer;
  padding: 0;
  font-size: 13px;
  line-height: 1;
  opacity: 0;
  transition: opacity 0.12s, color 0.12s;
}

.file-type-tag:hover .tag-remove {
  opacity: 1;
}

.tag-remove:hover {
  color: #ef4444;
}

.file-type-add {
  display: flex;
  gap: 6px;
}

.file-type-add .option-input {
  flex: 1;
  height: 30px;
  font-size: 11px;
}

/* ===== License tab ===== */
.license-status-row {
  display: flex;
  align-items: center;
  gap: 10px;
}

.license-badge {
  padding: 4px 8px;
  border-radius: 999px;
  color: var(--color-primary);
  background: var(--color-primary-soft);
  font-size: 11px;
  white-space: nowrap;
}

.license-badge.trial_ended,
.license-badge.expired {
  color: var(--color-error-light);
  background: var(--color-error-btn-bg);
}

.license-hint {
  color: var(--color-text-muted);
  font-size: 12px;
  line-height: 1.5;
}

.license-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 12px;
}

.license-grid strong {
  display: block;
  margin-top: 4px;
  color: var(--color-text);
  font-size: 13px;
}

.license-input {
  min-height: 86px;
  resize: vertical;
  padding: 10px;
  border: 1px solid var(--color-input-border);
  border-radius: var(--radius-md);
  outline: none;
  color: var(--color-text);
  background: var(--color-input-bg);
  font-family: var(--font-mono);
  font-size: 11px;
  line-height: 1.5;
}

.license-input:focus {
  border-color: var(--color-primary);
}

.license-message {
  margin: 0;
  color: var(--color-text-muted);
  font-size: 12px;
}

/* ===== Footer ===== */
.dialog-footer {
  display: flex;
  justify-content: flex-end;
  padding: 14px 20px 16px;
  border-top: 1px solid var(--color-border);
  flex-shrink: 0;
}

.btn {
  height: 34px;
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
  transition: border-color 0.15s ease, color 0.15s ease;
  font-size: 12px;
}

.btn svg {
  width: 15px;
  height: 15px;
}

.btn:hover:not(:disabled) {
  color: var(--color-text);
  border-color: var(--color-primary);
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
  border-color: var(--color-primary);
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
  color: var(--color-text);
  border-color: var(--color-primary);
}
</style>

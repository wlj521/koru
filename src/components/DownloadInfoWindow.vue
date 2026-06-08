<script setup lang="ts">
import { computed, nextTick, onMounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { LogicalSize } from '@tauri-apps/api/dpi'
import { useCategoryState, withTrailingSeparator, directoryFromSaveAs } from '../composables/useCategory'

interface PendingDownload {
  id: string
  url: string
  filename: string | null
  save_path: string | null
  platform: string | null
  page_url: string | null
  content_length: number | null
  subtitle_urls: string | null
  subtitle_mode: string | null
  subtitle_langs: string | null
}

interface FileInfo {
  size: number
  accept_ranges: boolean
  mime_type: string | null
}

interface SubtitleTrack {
  lang: string
  label: string
  url: string
  format: string
}

const currentWindow = getCurrentWindow()
const requestId = currentWindow.label.replace(/^download-request-/, '')

const {
  categories, categoryPaths, addingCategory, categoryDraft,
  saveCategoryPathForCurrent: saveCategoryPathRaw,
  openCategoryDialog, closeCategoryDialog, confirmCategory: confirmCategoryRaw,
} = useCategoryState()

const loading = ref(true)
const submitting = ref(false)
const fetchingInfo = ref(false)
const error = ref('')
const infoHint = ref('')

const url = ref('')
const category = ref('视频')
const platform = ref<string | null>(null)
const saveAs = ref('')
const categoryPath = ref('')
const useCategoryPath = ref(true)
const fileSize = ref(0)
const mimeType = ref<string | null>(null)
const acceptRanges = ref(false)
const pendingHadSavePath = ref(false)
const pageUrl = ref<string | null>(null)

const subtitleTracks = ref<SubtitleTrack[]>([])
const subtitleEnabled = ref(false)
const selectedSubtitleLangs = ref<string[]>([])

const supportsSubtitles = computed(() => {
  return platform.value && ['youtube', 'bilibili'].includes(platform.value)
})

const canSubmit = computed(() => {
  return url.value.trim().length > 0 && saveAs.value.trim().length > 0 && !loading.value && !submitting.value
})

const metaLine = computed(() => {
  const parts = [formatSize(fileSize.value), mimeType.value || '未知类型']
  if (acceptRanges.value) parts.push('支持续传')
  return parts.join(' · ')
})

const currentFilename = computed(() => fileNameFromSaveAs(saveAs.value) || fileNameFromUrl(url.value))
const canAddCategory = computed(() => categoryDraft.value.trim().length > 0)

function saveCategoryPathForCurrent() {
  saveCategoryPathRaw(category.value, categoryPath.value, useCategoryPath.value)
}

function formatSize(bytes: number) {
  if (!bytes || bytes <= 0) return '未知大小'
  const units = ['B', 'KB', 'MB', 'GB', 'TB']
  let size = bytes
  let unitIndex = 0
  while (size >= 1024 && unitIndex < units.length - 1) {
    size /= 1024
    unitIndex += 1
  }
  return `${size.toFixed(size >= 100 || unitIndex === 0 ? 0 : 2)} ${units[unitIndex]}`
}

function decodeName(value: string) {
  try {
    return decodeURIComponent(value)
  } catch {
    return value
  }
}

function sanitizeFilename(value: string) {
  const cleaned = value.trim().replace(/[<>:"/\\|?*\u0000-\u001f]/g, '_')
  return cleaned || 'download'
}

function fileNameFromUrl(rawUrl: string) {
  try {
    const parsed = new URL(rawUrl)
    const last = parsed.pathname.split('/').filter(Boolean).pop()
    return sanitizeFilename(decodeName(last || 'download.mp4'))
  } catch {
    const last = rawUrl.split('/').pop()?.split('?')[0] || 'download.mp4'
    return sanitizeFilename(decodeName(last))
  }
}

function fileNameFromSaveAs(path: string) {
  const name = path.split(/[\\/]/).filter(Boolean).pop() || ''
  return name ? sanitizeFilename(name) : ''
}


function pathLooksLikeFile(path: string, filename: string) {
  return path.split(/[\\/]/).pop()?.toLowerCase() === filename.toLowerCase()
}

function inferCategory(name: string, type?: string | null) {
  const ext = name.split('.').pop()?.toLowerCase() || ''
  const mime = (type || '').toLowerCase()
  if (mime.startsWith('video/') || ['mp4', 'mkv', 'avi', 'mov', 'wmv', 'flv', 'webm', 'm3u8'].includes(ext)) return '视频'
  if (mime.startsWith('audio/') || ['mp3', 'wav', 'flac', 'aac', 'ogg', 'm4a'].includes(ext)) return '音乐'
  if (['zip', 'rar', '7z', 'tar', 'gz'].includes(ext)) return '压缩文件'
  if (['exe', 'msi', 'dmg', 'deb', 'rpm'].includes(ext)) return '程序'
  if (['pdf', 'doc', 'docx', 'xls', 'xlsx', 'ppt', 'pptx', 'txt', 'md'].includes(ext)) return '文档'
  return '常规'
}

function syncSaveAsFromCategoryPath() {
  if (!useCategoryPath.value) return
  const name = currentFilename.value
  saveAs.value = `${withTrailingSeparator(categoryPath.value)}${name}`
  saveCategoryPathForCurrent()
}

function applyCategoryPath() {
  const savedPath = categoryPaths.value[category.value]
  if (!savedPath || !useCategoryPath.value) return
  categoryPath.value = withTrailingSeparator(savedPath)
  syncSaveAsFromCategoryPath()
}

function confirmCategory() {
  confirmCategoryRaw(category)
}

function pickerInitialDir() {
  return directoryFromSaveAs(saveAs.value) || categoryPath.value
}

async function chooseFolder() {
  try {
    const selected = await invoke<string | null>('choose_download_dir', { initialDir: pickerInitialDir() })
    if (!selected) return
    categoryPath.value = withTrailingSeparator(selected)
    useCategoryPath.value = true
    syncSaveAsFromCategoryPath()
  } catch (e) {
    error.value = String(e)
  }
}

function toggleSubtitleLang(lang: string) {
  const idx = selectedSubtitleLangs.value.indexOf(lang)
  if (idx >= 0) {
    selectedSubtitleLangs.value.splice(idx, 1)
  } else {
    selectedSubtitleLangs.value.push(lang)
  }
}

async function loadPending() {
  loading.value = true
  error.value = ''
  infoHint.value = ''

  try {
    const [pending, defaultDir] = await Promise.all([
      invoke<PendingDownload>('get_pending_download', { requestId }),
      invoke<string>('default_download_dir').catch(() => ''),
    ])

    url.value = pending.url
    platform.value = pending.platform
    pageUrl.value = pending.page_url
    fileSize.value = pending.content_length || 0
    mimeType.value = null

    const name = sanitizeFilename(pending.filename || fileNameFromUrl(pending.url))
    const basePath = pending.save_path || defaultDir || ''
    pendingHadSavePath.value = Boolean(pending.save_path?.trim())
    if (basePath && pathLooksLikeFile(basePath, name)) {
      saveAs.value = basePath
      categoryPath.value = directoryFromSaveAs(basePath)
    } else {
      categoryPath.value = withTrailingSeparator(basePath)
      saveAs.value = `${categoryPath.value}${name}`
    }
    category.value = inferCategory(name)
    if (!pendingHadSavePath.value) applyCategoryPath()

    // Load subtitles from pending data
    let tracks: SubtitleTrack[] = []
    if (pending.subtitle_urls) {
      try { tracks = JSON.parse(pending.subtitle_urls) } catch { /* ignore */ }
      console.log('[subtitle] from pending.subtitle_urls:', tracks.length, 'tracks')
    }
    subtitleTracks.value = tracks
    if (tracks.length > 0) {
      subtitleEnabled.value = true
      selectedSubtitleLangs.value = tracks.map(t => t.lang)
    }
  } catch (e) {
    error.value = String(e)
  } finally {
    loading.value = false
  }

  if (!url.value) return

  fetchingInfo.value = true
  try {
    const info = await invoke<FileInfo>('fetch_pending_file_info', { requestId })
    fileSize.value = info.size || fileSize.value
    mimeType.value = info.mime_type
    acceptRanges.value = info.accept_ranges
    category.value = inferCategory(currentFilename.value, info.mime_type)
    if (!pendingHadSavePath.value) applyCategoryPath()
  } catch {
    infoHint.value = '无法提前读取大小或类型，仍可下载；开始后会自动更新进度。'
  } finally {
    fetchingInfo.value = false
    void resizeToFitContent()
  }

  // Fallback: try list_subtitles IPC if no subtitles from pending
  if (subtitleTracks.value.length === 0 && platform.value && ['youtube', 'bilibili'].includes(platform.value)) {
    console.log('[subtitle] calling list_subtitles for', platform.value, pageUrl.value || url.value)
    try {
      const tracks = await invoke<SubtitleTrack[]>('list_subtitles', {
        url: url.value,
        platform: platform.value,
        pageUrl: pageUrl.value || undefined,
      })
      console.log('[subtitle] list_subtitles returned:', tracks.length, 'tracks')
      subtitleTracks.value = tracks
      if (tracks.length > 0) {
        subtitleEnabled.value = true
        selectedSubtitleLangs.value = tracks.map(t => t.lang)
      }
    } catch (e) {
      console.warn('[subtitle] list_subtitles failed:', e)
    }
  } else if (subtitleTracks.value.length === 0) {
    console.log('[subtitle] skipping list_subtitles, platform:', platform.value)
  }
}

async function confirmDownload(startImmediately: boolean) {
  if (!canSubmit.value) return
  submitting.value = true
  error.value = ''

  try {
    await invoke<number>('confirm_pending_download', {
      requestId,
      url: url.value.trim(),
      filename: currentFilename.value,
      savePath: saveAs.value.trim(),
      platform: platform.value || undefined,
      startImmediately,
      subtitleMode: subtitleEnabled.value && subtitleTracks.value.length > 0
        ? 'standalone'
        : undefined,
      subtitleLangs: subtitleEnabled.value && selectedSubtitleLangs.value.length > 0
        ? JSON.stringify(selectedSubtitleLangs.value)
        : undefined,
    })
    await currentWindow.close()
  } catch (e) {
    error.value = String(e)
  } finally {
    submitting.value = false
  }
}

async function cancel() {
  try {
    await invoke('cancel_pending_download', { requestId })
  } finally {
    await currentWindow.close()
  }
}

const INITIAL_HEIGHT = 420

async function resizeToFitContent() {
  await nextTick()
  const panel = document.querySelector('.request-panel') as HTMLElement | null
  if (!panel) return
  const clone = panel.cloneNode(true) as HTMLElement
  clone.style.position = 'fixed'
  clone.style.visibility = 'hidden'
  clone.style.height = 'auto'
  clone.style.maxHeight = 'none'
  clone.style.flex = 'none'
  clone.style.width = `${panel.clientWidth}px`
  clone.style.overflow = 'visible'
  document.body.appendChild(clone)
  const measured = Math.ceil(clone.scrollHeight) + 16
  document.body.removeChild(clone)
  const height = Math.max(INITIAL_HEIGHT, measured)
  const scaleFactor = await currentWindow.scaleFactor()
  const current = await currentWindow.innerSize()
  const logicalHeight = Math.round(current.height / scaleFactor)
  if (Math.abs(logicalHeight - height) > 4) {
    const logicalWidth = Math.round(current.width / scaleFactor)
    await currentWindow.setSize(new LogicalSize(logicalWidth, height))
    await currentWindow.center()
  }
}

onMounted(() => {
  void loadPending().then(() => { void resizeToFitContent() })
})
</script>

<template>
  <main class="download-request">
    <section class="request-panel">
      <header class="panel-header">
        <div class="mark" aria-hidden="true">↓</div>
        <div class="heading">
          <div class="title" :title="currentFilename">{{ currentFilename || '待确认文件' }}</div>
          <div class="subtitle">{{ fetchingInfo ? '正在读取文件信息...' : metaLine }}</div>
        </div>
      </header>

      <form class="form-body" @submit.prevent="confirmDownload(true)">
        <label class="field-row">
          <span class="field-label">URL</span>
          <input v-model="url" class="field-control mono" :title="url" />
        </label>

        <div class="field-row category-row">
          <span class="field-label">分类</span>
          <select v-model="category" class="field-control" @change="applyCategoryPath">
            <option v-for="item in categories" :key="item" :value="item">{{ item }}</option>
          </select>
          <button class="icon-button" type="button" title="添加分类" @click="openCategoryDialog">+</button>
        </div>

        <div class="field-row save-row">
          <span class="field-label">另存为</span>
          <input v-model="saveAs" class="field-control" :title="saveAs" />
          <button class="icon-button" type="button" title="选择保存文件夹" @click="chooseFolder">...</button>
        </div>

        <label class="check-row">
          <input v-model="useCategoryPath" type="checkbox" @change="syncSaveAsFromCategoryPath" />
          <span>让“{{ category }}”分类使用该路径</span>
        </label>

        <label class="path-row">
          <span class="field-label"></span>
          <input
            v-model="categoryPath"
            class="field-control muted"
            :disabled="!useCategoryPath"
            :title="categoryPath"
            @input="syncSaveAsFromCategoryPath"
          />
        </label>

        <div v-if="supportsSubtitles" class="subtitle-section">
          <label class="check-row subtitle-toggle">
            <input v-model="subtitleEnabled" type="checkbox" :disabled="subtitleTracks.length === 0" />
            <span>下载字幕{{ subtitleTracks.length > 0 ? ` (${subtitleTracks.length} 个可用)` : '' }}</span>
          </label>
          <template v-if="subtitleEnabled && subtitleTracks.length > 0">
            <div class="subtitle-langs">
              <label v-for="track in subtitleTracks" :key="track.lang" class="lang-check">
                <input
                  type="checkbox"
                  :value="track.lang"
                  :checked="selectedSubtitleLangs.includes(track.lang)"
                  @change="toggleSubtitleLang(track.lang)"
                />
                <span>{{ track.label }} ({{ track.lang }})</span>
              </label>
            </div>
          </template>
          <div v-if="subtitleTracks.length === 0 && !loading && !fetchingInfo" class="subtitle-hint">未检测到可用字幕</div>
        </div>

        <div v-if="infoHint" class="hint-box">{{ infoHint }}</div>
        <div v-if="error" class="error-box">{{ error }}</div>
      </form>

      <footer class="actions">
        <button class="action-button" type="button" :disabled="submitting || loading" @click="confirmDownload(false)">
          稍后下载(L)
        </button>
        <button class="action-button primary" type="button" :disabled="!canSubmit" @click="confirmDownload(true)">
          {{ submitting ? '创建中...' : '开始下载(S)' }}
        </button>
        <button class="action-button" type="button" @click="cancel">取消</button>
      </footer>
    </section>

    <div v-if="addingCategory" class="category-layer" @click.stop>
      <form class="category-dialog" role="dialog" aria-modal="true" aria-labelledby="category-title" @submit.prevent="confirmCategory">
        <header class="category-header">
          <h3 id="category-title">添加分类</h3>
        </header>
        <label class="category-field">
          <span>分类名称</span>
          <input v-model="categoryDraft" class="field-control" autofocus />
        </label>
        <footer class="category-actions">
          <button class="action-button" type="button" @click="closeCategoryDialog">取消</button>
          <button class="action-button primary" type="submit" :disabled="!canAddCategory">添加</button>
        </footer>
      </form>
    </div>
  </main>
</template>

<style>
.download-request,
.download-request * {
  box-sizing: border-box;
}

.download-request {
  width: 100vw;
  height: 100vh;
  display: flex;
  align-items: stretch;
  justify-content: center;
  overflow: hidden;
  padding: 8px;
  color: var(--color-text);
  background: var(--bg-gradient);
  font-family: var(--font-sans);
  font-size: 13px;
}

.download-request .request-panel {
  width: min(900px, 100%);
  max-height: 100%;
  display: flex;
  flex-direction: column;
  justify-content: center;
  overflow: hidden;
  border: 1px solid var(--glass-border);
  border-radius: 10px;
  background: var(--glass-bg);
  box-shadow: var(--shadow-lg), var(--glass-shadow);
}

.download-request .panel-header {
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 12px 18px 10px;
  border-bottom: 1px solid var(--color-border);
  background: var(--color-dialog-header-bg);
}

.download-request .mark {
  width: 32px;
  height: 32px;
  display: grid;
  place-items: center;
  border-radius: 8px;
  color: var(--color-primary-text);
  background: var(--color-primary);
  font-size: 16px;
  font-weight: 700;
  line-height: 1;
}

.download-request .heading {
  min-width: 0;
}

.download-request .title {
  display: -webkit-box;
  overflow: hidden;
  color: var(--color-text);
  font-size: 15px;
  font-weight: 600;
  line-height: 1.3;
  -webkit-box-orient: vertical;
  word-break: break-all;
}

.download-request .subtitle {
  max-width: 100%;
  overflow: hidden;
  margin-top: 3px;
  color: var(--color-text-muted);
  font-size: 12px;
  line-height: 1.3;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.download-request .form-body {
  min-height: 0;
  display: flex;
  flex-direction: column;
  gap: 6px;
  overflow-y: auto;
  padding: 10px 18px;
}

.download-request .field-row,
.download-request .path-row {
  display: grid;
  grid-template-columns: 72px minmax(0, 1fr);
  align-items: center;
  gap: 10px;
}

.download-request .category-row {
  grid-template-columns: 72px minmax(0, 330px) 36px;
}

.download-request .save-row {
  grid-template-columns: 72px minmax(0, 1fr) 36px;
}

.download-request .field-label {
  color: var(--color-text-secondary);
  font-size: 13px;
  text-align: right;
  white-space: nowrap;
}

.download-request .field-control {
  width: 100%;
  min-width: 0;
  height: 32px;
  padding: 0 10px;
  border: 1px solid var(--color-input-border);
  border-radius: 6px;
  outline: none;
  color: var(--color-text);
  background: var(--color-input-bg);
  font: 13px/32px var(--font-sans);
}

.download-request .field-control.mono {
  font-family: var(--font-mono);
  font-size: 12px;
}

.download-request .field-control.muted {
  color: var(--color-text-secondary);
}

.download-request .field-control:focus {
  border-color: var(--color-input-focus-border);
  box-shadow: 0 0 0 3px var(--color-input-focus-ring);
}

.download-request .field-control:disabled {
  color: var(--color-text-disabled);
  background: var(--color-panel);
}

.download-request select.field-control {
  appearance: none;
  padding-right: 28px;
  background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='12' height='12' viewBox='0 0 12 12'%3E%3Cpath fill='%2371717a' d='M2.5 4.5L6 8l3.5-3.5'/%3E%3C/svg%3E");
  background-repeat: no-repeat;
  background-position: right 10px center;
  cursor: pointer;
}

.download-request select.field-control option {
  color: var(--color-text);
  background: var(--color-dialog-bg);
}

.download-request .icon-button {
  width: 36px;
  height: 32px;
  border: 1px solid var(--color-input-border);
  border-radius: 6px;
  color: var(--color-text);
  background: var(--color-input-bg);
  cursor: pointer;
  font: 600 13px/1 var(--font-sans);
}

.download-request .icon-button:hover {
  background: var(--color-panel-hover);
}

.download-request .check-row {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-left: 82px;
  color: var(--color-text-secondary);
  font-size: 13px;
  line-height: 1.3;
}

.download-request .check-row input {
  width: 16px;
  height: 16px;
  flex: 0 0 auto;
  accent-color: var(--color-primary);
}

.download-request .hint-box,
.download-request .error-box {
  margin-left: 82px;
  padding: 9px 10px;
  border-radius: 5px;
  font-size: 12px;
  line-height: 1.45;
}

.download-request .hint-box {
  border: 1px solid var(--color-warning-box-border);
  color: var(--color-status-paused);
  background: var(--color-warning-box-bg);
}

.download-request .error-box {
  border: 1px solid var(--color-error-btn-border);
  color: var(--color-status-failed);
  background: var(--color-error-btn-bg);
}

.download-request .actions {
  flex: 0 0 auto;
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 10px;
  padding: 8px 18px 10px;
  border-top: 1px solid var(--color-border);
  background: var(--color-dialog-footer-bg);
}

.download-request .action-button {
  height: 32px;
  border: 1px solid var(--color-input-border);
  border-radius: 6px;
  color: var(--color-text-secondary);
  background: var(--color-input-bg);
  cursor: pointer;
  font-size: 13px;
  font-weight: 500;
  transition: border-color 0.15s ease, color 0.15s ease;
}

.download-request .action-button:hover:not(:disabled) {
  color: var(--color-text);
  border-color: var(--color-primary);
}

.download-request .action-button:disabled {
  cursor: not-allowed;
  opacity: 0.48;
}

.download-request .action-button.primary {
  color: var(--color-text-secondary);
  border-color: var(--color-input-border);
  background: var(--color-input-bg);
}

.download-request .action-button.primary:hover:not(:disabled) {
  color: var(--color-text);
  border-color: var(--color-primary);
}

.download-request .category-layer {
  position: fixed;
  inset: 0;
  z-index: 10;
  display: grid;
  place-items: center;
  padding: 18px;
  background: var(--color-overlay);
}

.download-request .category-dialog {
  width: min(380px, 100%);
  overflow: hidden;
  border: 1px solid var(--color-border);
  border-radius: 10px;
  background: var(--color-dialog-bg);
  box-shadow: var(--shadow-md);
}

.download-request .category-header {
  padding: 12px 16px 10px;
  border-bottom: 1px solid var(--color-border);
}

.download-request .category-header h3 {
  margin: 0;
  color: var(--color-text);
  font-size: 14px;
  font-weight: 600;
}

.download-request .category-field {
  display: grid;
  gap: 8px;
  padding: 14px 16px;
}

.download-request .category-field span {
  color: var(--color-text-secondary);
  font-size: 12px;
}

.download-request .category-actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  padding: 0 16px 14px;
}

.download-request .category-actions .action-button {
  min-width: 80px;
}

@media (max-width: 720px) {
  .download-request {
    padding: 10px;
  }

  .download-request .field-row,
  .download-request .path-row,
  .download-request .category-row,
  .download-request .save-row {
    grid-template-columns: 62px minmax(0, 1fr);
  }

  .download-request .category-row .icon-button,
  .download-request .save-row .icon-button {
    grid-column: 2;
    width: 100%;
  }

  .download-request .check-row,
  .download-request .hint-box,
  .download-request .error-box {
    margin-left: 72px;
  }
}

.download-request .subtitle-section {
  margin-left: 82px;
  padding: 8px 12px;
  border: 1px solid var(--color-border);
  border-radius: 6px;
  background: var(--color-panel);
}

.download-request .subtitle-toggle {
  margin-left: 0;
}

.download-request .subtitle-langs {
  display: flex;
  flex-wrap: wrap;
  gap: 4px 12px;
  margin: 4px 0 0 24px;
  max-height: 100px;
  overflow-y: auto;
}

.download-request .lang-check {
  display: flex;
  align-items: center;
  gap: 4px;
  color: var(--color-text-secondary);
  font-size: 12px;
  cursor: pointer;
}

.download-request .lang-check input {
  width: 14px;
  height: 14px;
  accent-color: var(--color-primary);
}

.download-request .subtitle-hint {
  margin: 4px 0 0 24px;
  color: var(--color-text-muted);
  font-size: 12px;
}
</style>

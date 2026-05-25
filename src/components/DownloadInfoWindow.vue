<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'

interface PendingDownload {
  id: string
  url: string
  filename: string | null
  save_path: string | null
  platform: string | null
  content_length: number | null
}

interface FileInfo {
  size: number
  accept_ranges: boolean
  mime_type: string | null
}

const currentWindow = getCurrentWindow()
const requestId = currentWindow.label.replace(/^download-request-/, '')

const defaultCategories = ['常规', '视频', '音乐', '文档', '压缩文件', '程序']
const categories = ref(loadCategories())
const categoryPaths = ref(loadCategoryPaths())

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
const description = ref('')
const fileSize = ref(0)
const mimeType = ref<string | null>(null)
const acceptRanges = ref(false)
const pendingHadSavePath = ref(false)
const addingCategory = ref(false)
const categoryDraft = ref('')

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

function loadCategories() {
  try {
    const raw = window.localStorage.getItem('video-tool.categories')
    const saved = raw ? JSON.parse(raw) : []
    if (Array.isArray(saved)) {
      return [...new Set([...defaultCategories, ...saved.filter(item => typeof item === 'string' && item.trim())])]
    }
  } catch {
  }
  return [...defaultCategories]
}

function saveCategories() {
  window.localStorage.setItem('video-tool.categories', JSON.stringify(categories.value))
}

function loadCategoryPaths() {
  try {
    const raw = window.localStorage.getItem('video-tool.categoryPaths')
    const saved = raw ? JSON.parse(raw) : {}
    if (saved && typeof saved === 'object' && !Array.isArray(saved)) {
      return saved as Record<string, string>
    }
  } catch {
  }
  return {}
}

function saveCategoryPathForCurrent() {
  if (!useCategoryPath.value || !categoryPath.value.trim()) return
  categoryPaths.value = {
    ...categoryPaths.value,
    [category.value]: withTrailingSeparator(categoryPath.value.trim()),
  }
  window.localStorage.setItem('video-tool.categoryPaths', JSON.stringify(categoryPaths.value))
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

function directoryFromSaveAs(path: string) {
  const index = Math.max(path.lastIndexOf('\\'), path.lastIndexOf('/'))
  return index >= 0 ? path.slice(0, index + 1) : ''
}

function withTrailingSeparator(path: string) {
  if (!path) return ''
  return /[\\/]$/.test(path) ? path : `${path}\\`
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

function openCategoryDialog() {
  categoryDraft.value = ''
  addingCategory.value = true
}

function closeCategoryDialog() {
  categoryDraft.value = ''
  addingCategory.value = false
}

function confirmCategory() {
  const name = categoryDraft.value.trim()
  if (!name) return
  if (!categories.value.includes(name)) {
    categories.value.push(name)
    saveCategories()
  }
  category.value = name
  closeCategoryDialog()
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

onMounted(() => {
  void loadPending()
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

        <label class="field-row">
          <span class="field-label">描述</span>
          <input v-model="description" class="field-control" placeholder="可选" />
        </label>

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
  display: grid;
  place-items: center;
  overflow: hidden;
  padding: 14px;
  color: #f8fafc;
  background:
    linear-gradient(135deg, rgba(255, 138, 61, 0.16), transparent 34%),
    linear-gradient(215deg, rgba(45, 212, 191, 0.12), transparent 36%),
    linear-gradient(135deg, #10111d 0%, #171728 52%, #11131f 100%);
  font-family: "Aptos", "Segoe UI Variable", "Segoe UI", "Microsoft YaHei UI", sans-serif;
  font-size: 13px;
}

.download-request .request-panel {
  width: min(900px, 100%);
  max-height: 100%;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  border: 1px solid rgba(255, 255, 255, 0.13);
  border-radius: 10px;
  background: linear-gradient(145deg, rgba(255, 255, 255, 0.12), rgba(255, 255, 255, 0.055));
  box-shadow:
    0 24px 58px rgba(0, 0, 0, 0.38),
    inset 0 1px 0 rgba(255, 255, 255, 0.18);
}

.download-request .panel-header {
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 16px 18px 12px;
  border-bottom: 1px solid rgba(255, 255, 255, 0.1);
  background: rgba(255, 255, 255, 0.04);
}

.download-request .mark {
  width: 30px;
  height: 30px;
  display: grid;
  place-items: center;
  border-radius: 8px;
  color: #fff;
  background: linear-gradient(135deg, #ff8a3d, #a78bfa);
  font-size: 18px;
  font-weight: 800;
  line-height: 1;
}

.download-request .heading {
  min-width: 0;
}

.download-request .title {
  display: -webkit-box;
  overflow: hidden;
  color: #fff;
  font-size: 18px;
  font-weight: 760;
  line-height: 1.2;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  word-break: break-all;
}

.download-request .subtitle {
  max-width: 100%;
  overflow: hidden;
  margin-top: 4px;
  color: rgba(255, 255, 255, 0.58);
  font-size: 12px;
  line-height: 1.25;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.download-request .form-body {
  min-height: 0;
  display: flex;
  flex-direction: column;
  gap: 10px;
  overflow-y: auto;
  padding: 16px 18px;
}

.download-request .field-row,
.download-request .path-row {
  display: grid;
  grid-template-columns: 72px minmax(0, 1fr);
  align-items: center;
  gap: 10px;
}

.download-request .category-row {
  grid-template-columns: 72px minmax(0, 330px) 40px;
}

.download-request .save-row {
  grid-template-columns: 72px minmax(0, 1fr) 40px;
}

.download-request .field-label {
  color: rgba(255, 255, 255, 0.78);
  font-size: 13px;
  text-align: right;
  white-space: nowrap;
}

.download-request .field-control {
  width: 100%;
  min-width: 0;
  height: 34px;
  padding: 0 10px;
  border: 1px solid rgba(255, 255, 255, 0.17);
  border-radius: 5px;
  outline: none;
  color: #fff;
  background: rgba(255, 255, 255, 0.075);
  font: 13px/34px "Aptos", "Segoe UI Variable", "Segoe UI", "Microsoft YaHei UI", sans-serif;
}

.download-request .field-control.mono {
  font-family: "Cascadia Mono", Consolas, monospace;
  font-size: 12px;
}

.download-request .field-control.muted {
  color: rgba(255, 255, 255, 0.72);
}

.download-request .field-control:focus {
  border-color: rgba(255, 138, 61, 0.7);
  box-shadow: 0 0 0 3px rgba(255, 138, 61, 0.13);
}

.download-request .field-control:disabled {
  color: rgba(255, 255, 255, 0.32);
  background: rgba(255, 255, 255, 0.045);
}

.download-request select.field-control {
  appearance: auto;
}

.download-request select.field-control option {
  color: #111827;
}

.download-request .icon-button {
  width: 40px;
  height: 34px;
  border: 1px solid rgba(255, 255, 255, 0.17);
  border-radius: 5px;
  color: #fff;
  background: rgba(255, 255, 255, 0.075);
  cursor: pointer;
  font: 700 13px/1 "Aptos", "Segoe UI", sans-serif;
}

.download-request .icon-button:hover {
  background: rgba(255, 255, 255, 0.13);
}

.download-request .check-row {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-left: 82px;
  color: rgba(255, 255, 255, 0.76);
  font-size: 13px;
  line-height: 1.3;
}

.download-request .check-row input {
  width: 16px;
  height: 16px;
  flex: 0 0 auto;
  accent-color: #ff8a3d;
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
  border: 1px solid rgba(245, 158, 11, 0.25);
  color: #fde68a;
  background: rgba(245, 158, 11, 0.11);
}

.download-request .error-box {
  border: 1px solid rgba(239, 68, 68, 0.34);
  color: #fecaca;
  background: rgba(239, 68, 68, 0.12);
}

.download-request .actions {
  flex: 0 0 auto;
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 12px;
  padding: 14px 18px 16px;
  border-top: 1px solid rgba(255, 255, 255, 0.1);
  background: rgba(8, 10, 23, 0.42);
}

.download-request .action-button {
  height: 36px;
  border: 1px solid rgba(255, 255, 255, 0.17);
  border-radius: 5px;
  color: rgba(255, 255, 255, 0.78);
  background: rgba(255, 255, 255, 0.075);
  cursor: pointer;
  font-size: 13px;
  font-weight: 650;
}

.download-request .action-button:hover:not(:disabled) {
  color: #fff;
  background: rgba(255, 255, 255, 0.13);
}

.download-request .action-button:disabled {
  cursor: not-allowed;
  opacity: 0.48;
}

.download-request .action-button.primary {
  color: #fff;
  border-color: rgba(255, 255, 255, 0.2);
  background: linear-gradient(135deg, #ff8a3d, #f97316);
  box-shadow: 0 10px 24px rgba(255, 138, 61, 0.24);
}

.download-request .category-layer {
  position: fixed;
  inset: 0;
  z-index: 10;
  display: grid;
  place-items: center;
  padding: 18px;
  background: rgba(4, 6, 16, 0.42);
}

.download-request .category-dialog {
  width: min(380px, 100%);
  overflow: hidden;
  border: 1px solid rgba(255, 255, 255, 0.15);
  border-radius: 8px;
  background: linear-gradient(145deg, rgba(38, 40, 58, 0.98), rgba(24, 25, 39, 0.98));
  box-shadow: 0 22px 48px rgba(0, 0, 0, 0.36);
}

.download-request .category-header {
  padding: 14px 16px 10px;
  border-bottom: 1px solid rgba(255, 255, 255, 0.1);
}

.download-request .category-header h3 {
  margin: 0;
  color: #fff;
  font-size: 14px;
  font-weight: 700;
}

.download-request .category-field {
  display: grid;
  gap: 8px;
  padding: 16px;
}

.download-request .category-field span {
  color: rgba(255, 255, 255, 0.76);
  font-size: 12px;
}

.download-request .category-actions {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
  padding: 0 16px 16px;
}

.download-request .category-actions .action-button {
  min-width: 84px;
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
</style>

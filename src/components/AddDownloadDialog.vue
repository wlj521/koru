<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { useDownloadStore } from '../stores/download'
import appIcon from '../../src-tauri/icons/32x32.png'

const store = useDownloadStore()
const emit = defineEmits<{ close: [] }>()

const step = ref<'url' | 'info'>('url')
const url = ref('')
const category = ref('常规')
const saveAs = ref('')
const categoryPath = ref('下载\\')
const useCategoryPath = ref(true)
const description = ref('')
const loading = ref(false)
const error = ref('')
const fileSize = ref(0)
const mimeType = ref<string | null>(null)
const addingCategory = ref(false)
const categoryDraft = ref('')

const defaultCategories = ['常规', '视频', '音乐', '文档', '压缩文件', '程序']
const categories = ref(loadCategories())
const categoryPaths = ref(loadCategoryPaths())

const displaySize = computed(() => formatSize(fileSize.value))
const canConfirmUrl = computed(() => url.value.trim().length > 0 && !loading.value)
const canCreateTask = computed(() => saveAs.value.trim().length > 0 && !loading.value)
const currentFilename = computed(() => fileNameFromPath(saveAs.value) || fileNameFromUrl(url.value))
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

function fileNameFromUrl(rawUrl: string) {
  try {
    const parsed = new URL(rawUrl)
    const last = parsed.pathname.split('/').filter(Boolean).pop()
    if (!last) return 'download.html'
    const decoded = decodeURIComponent(last)
    return decoded.includes('.') ? decoded : `${decoded}.html`
  } catch {
    const last = rawUrl.split('/').pop()?.split('?')[0] || 'download'
    const decoded = decodeURIComponent(last)
    return decoded.includes('.') ? decoded : `${decoded}.html`
  }
}

function fileNameFromSaveAs(path: string) {
  return path.split(/[\\/]/).filter(Boolean).pop() || 'download'
}

function fileNameFromPath(path: string) {
  return path.split(/[\\/]/).filter(Boolean).pop() || ''
}

function directoryFromSaveAs(path: string) {
  const index = Math.max(path.lastIndexOf('\\'), path.lastIndexOf('/'))
  return index >= 0 ? path.slice(0, index + 1) : ''
}

function withTrailingSeparator(path: string) {
  if (!path) return ''
  return /[\\/]$/.test(path) ? path : `${path}\\`
}

function inferCategory(name: string) {
  const ext = name.split('.').pop()?.toLowerCase() || ''
  if (['mp4', 'mkv', 'avi', 'mov', 'wmv', 'flv', 'webm'].includes(ext)) return '视频'
  if (['mp3', 'wav', 'flac', 'aac', 'ogg'].includes(ext)) return '音乐'
  if (['zip', 'rar', '7z', 'tar', 'gz'].includes(ext)) return '压缩文件'
  if (['exe', 'msi', 'dmg', 'deb', 'rpm'].includes(ext)) return '程序'
  if (['pdf', 'doc', 'docx', 'xls', 'xlsx', 'ppt', 'pptx', 'txt', 'md', 'html'].includes(ext)) return '文档'
  return '常规'
}

function detectPlatform(rawUrl: string) {
  const lower = rawUrl.toLowerCase()
  if (lower.includes('bilibili.com')) return 'bilibili'
  if (lower.includes('youtube.com') || lower.includes('youtu.be')) return 'youtube'
  if (lower.includes('douyin.com')) return 'douyin'
  if (lower.includes('xiaohongshu.com')) return 'xiaohongshu'
  return 'generic'
}

function estimatePreviewSize(name: string) {
  const ext = name.split('.').pop()?.toLowerCase()
  if (ext === 'html') return 71_762
  if (['mp4', 'mkv', 'webm'].includes(ext || '')) return 48_234_496
  return 0
}

function formatSize(bytes: number) {
  if (bytes <= 0) return '未知'
  const units = ['B', 'KB', 'MB', 'GB', 'TB']
  let size = bytes
  let unitIndex = 0
  while (size >= 1024 && unitIndex < units.length - 1) {
    size /= 1024
    unitIndex += 1
  }
  return `${size.toFixed(size >= 100 || unitIndex === 0 ? 0 : 2)} ${units[unitIndex]}`
}

function syncSaveAsFromCategoryPath() {
  if (!useCategoryPath.value) return
  saveAs.value = `${withTrailingSeparator(categoryPath.value)}${currentFilename.value}`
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
  loading.value = true
  error.value = ''
  try {
    const selected = await invoke<string | null>('choose_download_dir', { initialDir: pickerInitialDir() })
    if (!selected) return
    categoryPath.value = withTrailingSeparator(selected)
    useCategoryPath.value = true
    syncSaveAsFromCategoryPath()
  } catch (e) {
    error.value = String(e)
  } finally {
    loading.value = false
  }
}

async function confirmUrl() {
  if (!canConfirmUrl.value) return
  loading.value = true
  error.value = ''

  try {
    const name = fileNameFromUrl(url.value.trim())
    if (!store.isPreviewMode) {
      try {
        const info = await invoke<{ size: number; mime_type: string | null }>('fetch_file_info', { url: url.value.trim() })
        fileSize.value = info.size
        mimeType.value = info.mime_type
      } catch (e) {
        fileSize.value = 0
        mimeType.value = null
        error.value = `无法预取文件信息，将在下载时重试：${String(e)}`
      }
    } else {
      fileSize.value = estimatePreviewSize(name)
      mimeType.value = name.endsWith('.html') ? 'text/html' : null
    }

    category.value = inferCategory(name)
    applyCategoryPath()
    saveAs.value = `${withTrailingSeparator(categoryPath.value)}${name}`
    step.value = 'info'
  } catch (e) {
    error.value = String(e)
  } finally {
    loading.value = false
  }
}

async function createTask(startImmediately: boolean) {
  if (!canCreateTask.value) return
  loading.value = true
  error.value = ''

  try {
    await store.addTask(
      url.value.trim(),
      fileNameFromSaveAs(saveAs.value.trim()),
      saveAs.value.trim(),
      detectPlatform(url.value),
      startImmediately,
    )
    emit('close')
  } catch (e) {
    error.value = String(e)
  } finally {
    loading.value = false
  }
}

onMounted(async () => {
  if (store.isPreviewMode) return
  try {
    categoryPath.value = withTrailingSeparator(await invoke<string>('default_download_dir'))
  } catch {
    categoryPath.value = '下载\\'
  }
})
</script>

<template>
  <Teleport to="body">
    <div class="overlay" @click.self="emit('close')">
      <section v-if="step === 'url'" class="dialog url-dialog" role="dialog" aria-modal="true" aria-label="新建任务">
        <form class="url-body" @submit.prevent="confirmUrl">
          <h3 class="dialog-title">输入新任务地址</h3>
          <label class="url-field">
            <input v-model="url" class="text-input" placeholder="输入链接" autofocus />
          </label>

          <div v-if="error" class="dialog-error">{{ error }}</div>

          <footer class="url-footer">
            <button class="btn" type="button" @click="emit('close')">取消</button>
            <button class="btn primary" type="submit" :disabled="!canConfirmUrl">{{ loading ? '获取中...' : '确定' }}</button>
          </footer>
        </form>
      </section>

      <section v-else class="dialog file-dialog" role="dialog" aria-modal="true" aria-labelledby="file-info-title">
        <header class="dialog-titlebar">
          <h2 id="file-info-title">下载文件信息</h2>
        </header>

        <div class="file-info-body">
          <div class="form-area">
            <label class="form-row">
              <span class="form-label">URL</span>
              <input v-model="url" class="text-input" />
            </label>

            <div class="form-row compact">
              <span class="form-label">分类</span>
              <select v-model="category" class="text-input select-input" @change="applyCategoryPath">
                <option v-for="item in categories" :key="item" :value="item">{{ item }}</option>
              </select>
              <button class="square-btn" type="button" title="添加分类" @click="openCategoryDialog">+</button>
            </div>

            <div class="form-row save-row">
              <span class="form-label">另存为</span>
              <input v-model="saveAs" class="text-input" />
              <button class="square-btn" type="button" title="浏览路径" :disabled="loading" @click="chooseFolder">...</button>
            </div>

            <label class="checkbox-row">
              <input v-model="useCategoryPath" type="checkbox" @change="syncSaveAsFromCategoryPath" />
              <span>让“{{ category }}”分类使用该路径</span>
            </label>

            <input
              v-model="categoryPath"
              class="text-input path-input"
              :disabled="!useCategoryPath"
              @input="syncSaveAsFromCategoryPath"
            />

          </div>
        </div>

        <div v-if="error" class="dialog-error info-error">{{ error }}</div>

        <footer class="file-footer">
          <button class="btn" type="button" :disabled="loading" @click="createTask(false)">稍后下载(L)</button>
          <button class="btn primary" type="button" :disabled="!canCreateTask" @click="createTask(true)">
            {{ loading ? '创建中...' : '开始下载(S)' }}
          </button>
          <button class="btn" type="button" @click="emit('close')">取消</button>
        </footer>
      </section>

      <div v-if="addingCategory" class="category-layer" @click.stop>
        <form class="category-dialog" role="dialog" aria-modal="true" aria-labelledby="category-title" @submit.prevent="confirmCategory">
          <header class="category-header">
            <h3 id="category-title">添加分类</h3>
          </header>
          <label class="category-field">
            <span>分类名称</span>
            <input v-model="categoryDraft" class="text-input" autofocus />
          </label>
          <footer class="category-actions">
            <button class="btn" type="button" @click="closeCategoryDialog">取消</button>
            <button class="btn primary" type="submit" :disabled="!canAddCategory">添加</button>
          </footer>
        </form>
      </div>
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
  overflow: hidden;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-md);
  background: var(--color-dialog-bg);
  box-shadow: var(--shadow-lg), inset 0 1px 0 var(--color-panel-strong);
}

.url-dialog {
  width: min(560px, 100%);
}

.dialog-title {
  font-size: 11px;
  font-weight: 400;
  color: var(--color-text);
  margin: 0 0 12px 0;
  padding: 0 4px 8px;
}

.file-dialog {
  width: min(600px, 100%);
}

.dialog-titlebar {
  height: 48px;
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 0 16px;
  color: var(--color-text);
  background: var(--color-dialog-header-bg);
  border-bottom: 1px solid var(--color-border);
}

.dialog-titlebar img {
  width: 26px;
  height: 26px;
}

.dialog-titlebar h2 {
  font-size: 11px;
  font-weight: 450;
}

.url-body {
  padding: 8px;
}

.url-field {
  display: grid;
  gap: 0;
}

.url-field .text-input {
  grid-column: 1 / -1;
}

.url-field span,
.form-label {
  color: var(--color-text);
  font-size: 11px;
  font-weight: 400;
  text-align: left;
}

.text-input {
  width: 100%;
  height: 36px;
  padding: 0 10px;
  border: 1px solid var(--color-input-border);
  border-radius: 4px;
  outline: none;
  color: var(--color-text);
  background: var(--color-input-bg);
  font-size: 11px;
  font-weight: 400;
}

.text-input:focus {
  border-color: var(--color-input-focus-border);
  box-shadow: 0 0 0 3px var(--color-input-focus-ring);
}

.text-input:disabled {
  opacity: 0.55;
}

.url-footer,
.file-footer {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
  margin-top: 18px;
}

.btn {
  min-width: 90px;
  height: 30px;
  border: 1px solid var(--color-border);
  border-radius: 4px;
  color: var(--color-text-secondary);
  background: var(--color-panel);
  cursor: pointer;
  font-size: 11px;
  font-weight: 400;
  transition: border-color 0.15s ease, color 0.15s ease;
}

.btn:hover:not(:disabled) {
  color: var(--color-text);
  border-color: var(--color-primary);
}

.btn:disabled {
  opacity: 0.52;
  cursor: not-allowed;
}

.btn.primary {
  color: var(--color-text-secondary);
  border-color: var(--color-border);
  background: var(--color-panel);
}

.btn.primary:hover:not(:disabled) {
  color: var(--color-text);
  border-color: var(--color-primary);
}

.file-info-body {
  gap: 18px;
  padding: 18px;
}

.form-area {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.form-row {
  display: grid;
  grid-template-columns: 70px minmax(0, 1fr);
  align-items: center;
  gap: 10px;
}

.form-row.compact {
  grid-template-columns: 70px minmax(180px, 1fr) 46px;
}

.save-row {
  grid-template-columns: 70px minmax(0, 1fr) 46px;
}

.select-input {
  appearance: none;
  padding-right: 28px;
  background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='12' height='12' viewBox='0 0 12 12'%3E%3Cpath fill='%2371717a' d='M2.5 4.5L6 8l3.5-3.5'/%3E%3C/svg%3E");
  background-repeat: no-repeat;
  background-position: right 10px center;
  cursor: pointer;
}

.select-input option {
  color: var(--color-text);
  background: var(--color-dialog-bg);
}

.square-btn {
  height: 36px;
  border: 1px solid var(--color-input-border);
  border-radius: 4px;
  color: var(--color-text);
  background: var(--color-input-bg);
  cursor: pointer;
  font-size: 11px;
  font-weight: 400;
}

.square-btn:hover {
  background: var(--color-panel-hover);
}

.checkbox-row {
  width: fit-content;
  display: flex;
  align-items: center;
  gap: 8px;
  margin-left: 80px;
  color: var(--color-text-secondary);
  font-size: 11px;
}

.checkbox-row input {
  width: 18px;
  height: 18px;
  accent-color: var(--color-primary);
}

.path-input {
  margin-left: 80px;
  width: calc(100% - 80px);
}

.file-preview {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 12px;
  min-height: 190px;
  color: var(--color-text);
}

.file-preview img {
  width: 56px;
  height: 56px;
}

.file-preview strong {
  font-family: var(--font-mono);
  font-size: 18px;
}

.file-preview span {
  max-width: 130px;
  overflow: hidden;
  color: var(--color-text-muted);
  font-size: 12px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.dialog-error {
  margin-top: 12px;
  padding: 10px 12px;
  border: 1px solid var(--color-status-failed-border);
  border-radius: 4px;
  color: var(--color-status-failed);
  background: var(--color-status-failed-bg);
  font-size: 12px;
  line-height: 1.4;
}

.info-error {
  margin: 0 18px;
}

.file-footer {
  justify-content: center;
  margin: 0;
  padding: 0 18px 18px;
}

.category-layer {
  position: absolute;
  inset: 0;
  z-index: 3;
  display: grid;
  place-items: center;
  padding: 18px;
  background: var(--color-overlay);
}

.category-dialog {
  width: min(380px, 100%);
  overflow: hidden;
  border: 1px solid var(--color-border);
  border-radius: 8px;
  background: var(--color-dialog-bg);
  box-shadow: var(--shadow-md);
}

.category-header {
  padding: 14px 16px 10px;
  border-bottom: 1px solid var(--color-border);
}

.category-header h3 {
  margin: 0;
  color: var(--color-text);
  font-size: 14px;
  font-weight: 700;
}

.category-field {
  display: grid;
  gap: 8px;
  padding: 16px;
}

.category-field span {
  color: var(--color-text-secondary);
  font-size: 12px;
}

.category-actions {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
  padding: 0 16px 16px;
}
</style>

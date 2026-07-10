<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { useDownloadStore } from '../stores/download'
import { useCategoryState, withTrailingSeparator, directoryFromSaveAs } from '../composables/useCategory'

const store = useDownloadStore()
const emit = defineEmits<{ close: [] }>()

const step = ref<'url' | 'info'>('url')
const url = ref('')
const category = ref('常规')
const saveAs = ref('')
const categoryPath = ref('下载\\')
const useCategoryPath = ref(true)
const loading = ref(false)
const error = ref('')
const fileSize = ref(0)
const mimeType = ref<string | null>(null)
const {
  categories, categoryPaths, addingCategory, categoryDraft,
  saveCategoryPathForCurrent: saveCategoryPathRaw,
  openCategoryDialog, closeCategoryDialog, confirmCategory: confirmCategoryRaw,
} = useCategoryState()

const displaySize = computed(() => formatSize(fileSize.value))
const canConfirmUrl = computed(() => url.value.trim().length > 0 && !loading.value)
const canCreateTask = computed(() => saveAs.value.trim().length > 0 && !loading.value)
const currentFilename = computed(() => fileNameFromPath(saveAs.value) || fileNameFromUrl(url.value))
const canAddCategory = computed(() => categoryDraft.value.trim().length > 0)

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

function fileNameFromPath(path: string, fallback = '') {
  return path.split(/[\\/]/).filter(Boolean).pop() || fallback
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
  if (lower.includes('kuaishou.com') || lower.includes('gifshow.com')) return 'kuaishou'
  if (lower.includes('tiktok.com')) return 'tiktok'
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

function saveCategoryPathForCurrent() {
  saveCategoryPathRaw(category.value, categoryPath.value, useCategoryPath.value)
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

function confirmCategory() {
  confirmCategoryRaw(category)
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
      fileNameFromPath(saveAs.value.trim(), 'download'),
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
    <div class="k-overlay" @click.self="emit('close')">
      <section v-if="step === 'url'" class="k-dialog k-dialog--md" role="dialog" aria-modal="true" aria-label="新建任务">
        <header class="k-dialog__header">
          <h3 class="k-dialog__title">输入新任务地址</h3>
        </header>

        <div class="k-dialog__body">
          <input v-model="url" class="k-input" placeholder="输入链接" autofocus @keyup.enter="confirmUrl" />
          <div v-if="error" class="k-error">{{ error }}</div>
        </div>

        <footer class="k-dialog__footer">
          <button class="k-btn" type="button" @click="emit('close')">取消</button>
          <button class="k-btn k-btn--primary" type="button" :disabled="!canConfirmUrl" @click="confirmUrl">
            {{ loading ? '获取中...' : '确定' }}
          </button>
        </footer>
      </section>

      <section v-else class="k-dialog k-dialog--lg" role="dialog" aria-modal="true" aria-labelledby="file-info-title">
        <header class="k-dialog__header">
          <h2 id="file-info-title" class="k-dialog__title">下载文件信息</h2>
        </header>

        <div class="k-dialog__body">
          <div class="form-area">
            <label class="form-row">
              <span class="form-label">URL</span>
              <input v-model="url" class="k-input" />
            </label>

            <div class="form-row compact">
              <span class="form-label">分类</span>
              <select v-model="category" class="k-input select-input" @change="applyCategoryPath">
                <option v-for="item in categories" :key="item" :value="item">{{ item }}</option>
              </select>
              <button class="square-btn" type="button" title="添加分类" @click="openCategoryDialog">+</button>
            </div>

            <div class="form-row save-row">
              <span class="form-label">另存为</span>
              <input v-model="saveAs" class="k-input" />
              <button class="square-btn" type="button" title="浏览路径" :disabled="loading" @click="chooseFolder">...</button>
            </div>

            <label class="checkbox-row">
              <input v-model="useCategoryPath" type="checkbox" @change="syncSaveAsFromCategoryPath" />
              <span>让“{{ category }}”分类使用该路径</span>
            </label>

            <input
              v-model="categoryPath"
              class="k-input path-input"
              :disabled="!useCategoryPath"
              @input="syncSaveAsFromCategoryPath"
            />
          </div>

          <div v-if="error" class="k-error">{{ error }}</div>
        </div>

        <footer class="k-dialog__footer">
          <button class="k-btn" type="button" :disabled="loading" @click="createTask(false)">稍后下载(L)</button>
          <button class="k-btn k-btn--primary" type="button" :disabled="!canCreateTask" @click="createTask(true)">
            {{ loading ? '创建中...' : '开始下载(S)' }}
          </button>
          <button class="k-btn" type="button" @click="emit('close')">取消</button>
        </footer>
      </section>

      <div v-if="addingCategory" class="category-layer" @click.stop>
        <section class="k-dialog k-dialog--sm" role="dialog" aria-modal="true" aria-labelledby="category-title">
          <header class="k-dialog__header">
            <h3 id="category-title" class="k-dialog__title">添加分类</h3>
          </header>
          <div class="k-dialog__body">
            <label class="category-field">
              <span class="k-label">分类名称</span>
              <input v-model="categoryDraft" class="k-input" autofocus @keyup.enter="confirmCategory" />
            </label>
          </div>
          <footer class="k-dialog__footer">
            <button class="k-btn" type="button" @click="closeCategoryDialog">取消</button>
            <button class="k-btn k-btn--primary" type="button" :disabled="!canAddCategory" @click="confirmCategory">添加</button>
          </footer>
        </section>
      </div>
    </div>
  </Teleport>
</template>

<style scoped>
.form-area {
  display: flex;
  flex-direction: column;
  gap: var(--spacing-3);
}

.form-row {
  display: grid;
  grid-template-columns: 70px minmax(0, 1fr);
  align-items: center;
  gap: var(--spacing-3);
}

.form-row.compact {
  grid-template-columns: 70px minmax(180px, 1fr) 46px;
}

.save-row {
  grid-template-columns: 70px minmax(0, 1fr) 46px;
}

.form-label {
  color: var(--color-text);
  font-size: var(--font-size-xs);
  font-weight: 400;
  text-align: left;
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
  height: 34px;
  border: 1px solid var(--color-input-border);
  border-radius: var(--radius-sm);
  color: var(--color-text);
  background: var(--color-input-bg);
  cursor: pointer;
  font-size: var(--font-size-sm);
}

.square-btn:hover {
  background: var(--color-panel-hover);
}

.checkbox-row {
  width: fit-content;
  display: flex;
  align-items: center;
  gap: var(--spacing-2);
  margin-left: 80px;
  color: var(--color-text-secondary);
  font-size: var(--font-size-xs);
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

.category-layer {
  position: absolute;
  inset: 0;
  z-index: 3;
  display: grid;
  place-items: center;
  padding: var(--spacing-5);
  background: var(--color-overlay);
}

.category-field {
  display: grid;
  gap: var(--spacing-2);
}
</style>

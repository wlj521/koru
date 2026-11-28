<script setup lang="ts">
import { computed, nextTick, onMounted, ref, watch } from 'vue'
import { formatSize as formatSizeValue } from '../utils/format'
import { categoryOfFile } from '../utils/fileKind'
import { invoke } from '@tauri-apps/api/core'
import { useDownloadStore } from '../stores/download'
import { useCategoryState, withTrailingSeparator, directoryFromSaveAs } from '../composables/useCategory'
import { useModalBehavior } from '../composables/useModalBehavior'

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

const overlayRef = ref<HTMLElement | null>(null)
const categoryLayerRef = ref<HTMLElement | null>(null)
const categoryInputRef = ref<HTMLInputElement | null>(null)
const addCategoryButtonRef = ref<HTMLButtonElement | null>(null)

// Esc 关闭、Tab 不跑到遮罩后面。「添加分类」是嵌在同一个 overlay 里的二级层：
// 它打开时把焦点陷阱收敛到那一层，Esc 也只关它。
useModalBehavior({
  container: () => (addingCategory.value ? categoryLayerRef.value : overlayRef.value),
  onEscape: () => {
    if (addingCategory.value) closeCategoryDialog()
    else emit('close')
  },
})

// 二级层是 v-if 动态插入的，autofocus 不一定被浏览器执行，显式聚焦；
// 关闭后把焦点还给「+」按钮，避免焦点掉到 body。
watch(addingCategory, (isOpen, wasOpen) => {
  if (isOpen) void nextTick(() => categoryInputRef.value?.focus())
  else if (wasOpen) void nextTick(() => addCategoryButtonRef.value?.focus())
})

const displaySize = computed(() => formatSize(fileSize.value))
const canConfirmUrl = computed(() => url.value.trim().length > 0 && !loading.value && urlHint.value.kind !== 'extension-only' && urlHint.value.kind !== 'invalid')
const canCreateTask = computed(() => saveAs.value.trim().length > 0 && !loading.value)
const currentFilename = computed(() => fileNameFromPath(saveAs.value) || fileNameFromUrl(url.value))
const canAddCategory = computed(() => categoryDraft.value.trim().length > 0)
const urlHint = computed(() => describeInput(url.value.trim()))

type InputKind = 'empty' | 'direct' | 'hls' | 'youtube' | 'bilibili' | 'tiktok' | 'cntv' | 'extension-only' | 'page' | 'invalid'

interface InputHint {
  kind: InputKind
  tone: 'neutral' | 'ok' | 'warning' | 'error'
  title: string
  detail: string
}

function describeInput(rawUrl: string): InputHint {
  if (!rawUrl) {
    return {
      kind: 'empty',
      tone: 'neutral',
      title: '粘贴直链或受支持的视频页面地址',
      detail: '普通文件、HLS（.m3u8）、Bilibili / YouTube / TikTok / 央视网页面可直接下载。',
    }
  }

  let parsed: URL
  try {
    parsed = new URL(rawUrl)
  } catch {
    return {
      kind: 'invalid',
      tone: 'error',
      title: '链接格式不完整',
      detail: '请输入以 http:// 或 https:// 开头的完整链接。',
    }
  }

  if (parsed.protocol !== 'http:' && parsed.protocol !== 'https:') {
    return {
      kind: 'invalid',
      tone: 'error',
      title: '暂不支持这种链接',
      detail: '仅支持 http / https 链接。blob: 等浏览器内部地址无法下载。',
    }
  }

  const host = parsed.hostname.toLowerCase().replace(/^www\./, '')
  const path = parsed.pathname.toLowerCase()
  const isVideoPage = /\.(shtml|html?)$/.test(path)
  const isDirectFile = /\.[a-z0-9]{2,6}$/.test(path) && !isVideoPage
  const isHls = path.endsWith('.m3u8') || path.includes('/m3u8/')

  if (host === 'douyin.com' || host.endsWith('.douyin.com') || host === 'iesdouyin.com' || host.endsWith('.iesdouyin.com')) {
    return {
      kind: 'extension-only',
      tone: 'warning',
      title: '抖音请用浏览器扩展下载',
      detail: '直接粘贴抖音页面地址只能下载网页。请打开视频页面，点击视频旁的 Koru 下载按钮。',
    }
  }
  if (host === 'xiaohongshu.com' || host.endsWith('.xiaohongshu.com')) {
    return {
      kind: 'extension-only',
      tone: 'warning',
      title: '小红书请用浏览器扩展下载',
      detail: '直接粘贴笔记地址无法解析视频。请在笔记页面点击 Koru 浮动下载按钮。',
    }
  }
  if (host === 'kuaishou.com' || host.endsWith('.kuaishou.com') || host === 'gifshow.com' || host.endsWith('.gifshow.com')) {
    return {
      kind: 'extension-only',
      tone: 'warning',
      title: '快手请用浏览器扩展下载',
      detail: '直接粘贴快手页面地址无法解析视频。请打开视频页面，使用 Koru 浮动下载按钮。',
    }
  }
  if (host === 'youtube.com' || host.endsWith('.youtube.com') || host === 'youtu.be') {
    return {
      kind: 'youtube',
      tone: 'ok',
      title: 'YouTube 页面链接，可以下载',
      detail: '将使用 yt-dlp 获取最高画质并合并音视频。',
    }
  }
  if (host === 'bilibili.com' || host.endsWith('.bilibili.com') || host === 'b23.tv') {
    if (path.includes('/video/') || path.includes('/bangumi/play/')) {
      return {
        kind: 'bilibili',
        tone: 'ok',
        title: 'Bilibili 页面链接，可以下载',
        detail: '将解析 DASH 流并自动选择可用的最高画质。',
      }
    }
    return {
      kind: 'page',
      tone: 'warning',
      title: '这不是 Bilibili 视频页',
      detail: '请复制具体视频或番剧页面地址，例如 bilibili.com/video/BV...。',
    }
  }
  if (host === 'tiktok.com' || host.endsWith('.tiktok.com')) {
    return {
      kind: 'tiktok',
      tone: 'ok',
      title: 'TikTok 页面链接，可以下载',
      detail: '将使用 yt-dlp 获取视频。',
    }
  }
  if (host.endsWith('cctv.com') || host.endsWith('cntv.cn') || host.endsWith('cntv.com')) {
    return {
      kind: 'cntv',
      tone: 'ok',
      title: '央视网页面链接，可以下载',
      detail: '将自动解析页面中的 HLS 视频流。',
    }
  }
  if (isHls) {
    return {
      kind: 'hls',
      tone: 'ok',
      title: 'HLS（.m3u8）链接，可以下载',
      detail: '将并发下载分片并合并为 MP4。',
    }
  }
  if (isDirectFile) {
    return {
      kind: 'direct',
      tone: 'ok',
      title: '文件直链，可以下载',
      detail: '支持视频、音频、压缩包、安装包、文档等普通文件。',
    }
  }
  return {
    kind: 'page',
    tone: 'warning',
    title: '这是普通网页地址',
    detail: '可能只能下载到网页文件。视频页面请使用浏览器扩展；其他平台可尝试右键链接 →「Koru 下载」。',
  }
}

function fileNameFromUrl(rawUrl: string) {
  const normalizeManifestName = (name: string) => name.replace(/\.(mpd|m3u8)$/i, '.mp4')
  try {
    const parsed = new URL(rawUrl)
    const last = parsed.pathname.split('/').filter(Boolean).pop()
    if (!last) return 'download.html'
    const decoded = decodeURIComponent(last)
    return normalizeManifestName(decoded.includes('.') ? decoded : `${decoded}.html`)
  } catch {
    const last = rawUrl.split('/').pop()?.split('?')[0] || 'download'
    const decoded = decodeURIComponent(last)
    return normalizeManifestName(decoded.includes('.') ? decoded : `${decoded}.html`)
  }
}

function fileNameFromPath(path: string, fallback = '') {
  return path.split(/[\\/]/).filter(Boolean).pop() || fallback
}


function inferCategory(name: string) {
  return categoryOfFile(name)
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

// 统一实现见 src/utils/format.ts（此前 7 个组件各有一份）
function formatSize(bytes: number): string {
  return formatSizeValue(bytes, { empty: '未知' })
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
    <div ref="overlayRef" class="k-overlay" @click.self="emit('close')">
      <section v-if="step === 'url'" class="k-dialog k-dialog--md" role="dialog" aria-modal="true" aria-label="新建任务">
        <header class="k-dialog__header">
          <h3 class="k-dialog__title">输入新任务地址</h3>
        </header>

        <div class="k-dialog__body">
          <input v-model="url" class="k-input" placeholder="粘贴直链或视频页面地址" autofocus @keyup.enter="confirmUrl" />
          <div class="url-hint" :class="`url-hint--${urlHint.tone}`" aria-live="polite">
            <span class="url-hint__icon" aria-hidden="true">
              <svg v-if="urlHint.tone === 'ok'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M20 6L9 17l-5-5"/></svg>
              <svg v-else-if="urlHint.tone === 'warning'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 9v4"/><path d="M12 17h.01"/><path d="M10.3 3.9L2.6 17.2A2 2 0 0 0 4.3 20h15.4a2 2 0 0 0 1.7-2.8L13.7 3.9a2 2 0 0 0-3.4 0z"/></svg>
              <svg v-else-if="urlHint.tone === 'error'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><path d="M12 8v4"/><path d="M12 16h.01"/></svg>
              <svg v-else viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><path d="M12 16v-4"/><path d="M12 8h.01"/></svg>
            </span>
            <span>
              <strong>{{ urlHint.title }}</strong>
              <small>{{ urlHint.detail }}</small>
            </span>
          </div>
          <div class="input-guide">
            <div class="input-guide__title">新建任务适合这些内容</div>
            <div class="input-guide__items">
              <span><b>文件直链</b> MP4 / MP3 / ZIP / PDF / EXE</span>
              <span><b>视频页面</b> Bilibili / YouTube / TikTok / 央视网</span>
              <span><b>HLS 流</b> .m3u8 地址</span>
              <span class="is-warning"><b>需要扩展</b> 抖音 / 小红书 / 快手</span>
            </div>
          </div>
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
              <button ref="addCategoryButtonRef" class="square-btn" type="button" title="添加分类" @click="openCategoryDialog">+</button>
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

      <div v-if="addingCategory" ref="categoryLayerRef" class="category-layer" @click.stop>
        <section class="k-dialog k-dialog--sm" role="dialog" aria-modal="true" aria-labelledby="category-title">
          <header class="k-dialog__header">
            <h3 id="category-title" class="k-dialog__title">添加分类</h3>
          </header>
          <div class="k-dialog__body">
            <label class="category-field">
              <span class="k-label">分类名称</span>
              <input ref="categoryInputRef" v-model="categoryDraft" class="k-input" autofocus @keyup.enter="confirmCategory" />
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
.url-hint {
  display: flex;
  align-items: flex-start;
  gap: var(--spacing-2);
  padding: 9px 11px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-sm);
  background: var(--color-panel);
}

.url-hint__icon {
  width: 18px;
  height: 18px;
  display: grid;
  place-items: center;
  flex: 0 0 auto;
  margin-top: 1px;
  color: var(--color-text-muted);
}

.url-hint__icon svg {
  width: 15px;
  height: 15px;
}

.url-hint strong {
  display: block;
  color: var(--color-text-secondary);
  font-size: var(--font-size-xs);
  font-weight: 600;
}

.url-hint small {
  display: block;
  margin-top: 2px;
  color: var(--color-text-muted);
  font-size: var(--font-size-xxs);
  line-height: 1.55;
}

.url-hint--ok {
  border-color: var(--color-status-completed-border);
  background: var(--color-status-completed-bg);
}

.url-hint--ok .url-hint__icon,
.url-hint--ok strong {
  color: var(--color-status-completed);
}

.url-hint--warning {
  border-color: var(--color-status-paused-border);
  background: var(--color-status-paused-bg);
}

.url-hint--warning .url-hint__icon,
.url-hint--warning strong {
  color: var(--color-status-paused);
}

.url-hint--error {
  border-color: var(--color-status-failed-border);
  background: var(--color-status-failed-bg);
}

.url-hint--error .url-hint__icon,
.url-hint--error strong {
  color: var(--color-status-failed);
}

.input-guide {
  padding: 10px 11px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-sm);
  background: var(--color-panel);
}

.input-guide__title {
  margin-bottom: 6px;
  color: var(--color-text-muted);
  font-size: var(--font-size-xxs);
  font-weight: 600;
  letter-spacing: 0.04em;
}

.input-guide__items {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 5px 10px;
}

.input-guide__items span {
  color: var(--color-text-secondary);
  font-size: var(--font-size-xxs);
  line-height: 1.5;
}

.input-guide__items b {
  margin-right: 4px;
  color: var(--color-text);
  font-weight: 600;
}

.input-guide__items .is-warning {
  color: var(--color-status-paused);
}

.input-guide__items .is-warning b {
  color: var(--color-status-paused);
}

.form-area {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.form-row {
  display: grid;
  grid-template-columns: 40px minmax(0, 1fr);
  align-items: center;
  gap: 10px;
}

.form-row.compact {
  grid-template-columns: 40px minmax(180px, 1fr) 34px;
}

.save-row {
  grid-template-columns: 40px minmax(0, 1fr) 34px;
}

.form-label {
  color: var(--color-text-secondary);
  font-size: 13px;
  font-weight: 400;
  text-align: right;
  white-space: nowrap;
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
  width: 34px;
  height: 34px;
  display: grid;
  place-items: center;
  border: 1px solid var(--color-input-border);
  border-radius: var(--radius-sm);
  color: var(--color-text-secondary);
  background: var(--color-input-bg);
  cursor: pointer;
  font: 600 14px/1 var(--font-sans);
  transition: color 0.15s ease, border-color 0.15s ease, background 0.15s ease;
}

.square-btn:hover {
  color: var(--color-text);
  border-color: var(--color-primary);
  background: var(--color-panel-hover);
}

.checkbox-row {
  width: fit-content;
  display: flex;
  align-items: center;
  gap: 8px;
  margin-left: 50px;
  color: var(--color-text-secondary);
  font-size: var(--font-size-sm);
}

.checkbox-row input {
  width: 15px;
  height: 15px;
  accent-color: var(--color-primary);
}

.path-input {
  margin-left: 50px;
  width: calc(100% - 50px);
}

.category-layer {
  position: absolute;
  inset: 0;
  z-index: 3;
  display: grid;
  place-items: center;
  padding: var(--spacing-5);
  background: var(--color-overlay);
  backdrop-filter: blur(8px);
  -webkit-backdrop-filter: blur(8px);
}

.category-field {
  display: grid;
  gap: var(--spacing-2);
}
</style>

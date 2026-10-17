<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from 'vue'
import { formatSize as formatSizeValue } from '../utils/format'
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

// 分类下拉：菜单 teleport 到 body 并用固定定位。
// 之前是绝对定位在 .w-body 里，而 .w-body 有 overflow-y:auto —— 菜单会被滚动容器直接裁掉，
// 分类多的时候只能看到前几项。挂到 body 后它不再受裁剪，空间不够时向上展开。
const categorySelectRef = ref<HTMLElement | null>(null)
const categoryMenuOpen = ref(false)
const categoryMenuStyle = ref<Record<string, string>>({})
const CATEGORY_MENU_ITEM_HEIGHT = 34
const CATEGORY_MENU_MAX_HEIGHT = 320

function closeCategoryMenu() {
  categoryMenuOpen.value = false
}

function onDocumentClick() {
  closeCategoryMenu()
}

function toggleCategoryMenu() {
  if (categoryMenuOpen.value) {
    closeCategoryMenu()
    return
  }
  const trigger = categorySelectRef.value?.querySelector<HTMLElement>('.w-select-trigger')
  if (!trigger) return

  const rect = trigger.getBoundingClientRect()
  const viewportHeight = window.innerHeight
  const estimated = Math.min(
    categories.value.length * CATEGORY_MENU_ITEM_HEIGHT + 12,
    CATEGORY_MENU_MAX_HEIGHT,
  )
  const spaceBelow = viewportHeight - rect.bottom - 10
  const spaceAbove = rect.top - 10
  // 下方放不下且上方更宽裕时向上展开，避免又贴着窗口底边被裁
  const openUp = spaceBelow < estimated && spaceAbove > spaceBelow
  const maxHeight = Math.max(140, Math.min(CATEGORY_MENU_MAX_HEIGHT, openUp ? spaceAbove : spaceBelow))

  categoryMenuStyle.value = {
    left: `${Math.round(rect.left)}px`,
    width: `${Math.round(rect.width)}px`,
    maxHeight: `${Math.round(maxHeight)}px`,
    ...(openUp
      ? { bottom: `${Math.round(viewportHeight - rect.top + 6)}px` }
      : { top: `${Math.round(rect.bottom + 6)}px` }),
  }
  categoryMenuOpen.value = true
}

function onCategoryKeydown(event: KeyboardEvent) {
  if (event.key === 'Escape' && categoryMenuOpen.value) {
    event.stopPropagation()
    closeCategoryMenu()
  }
}

function selectCategory(item: string) {
  category.value = item
  closeCategoryMenu()
  applyCategoryPath()
}

/** 打开「添加分类」层之前先收起下拉：它的 z-index 比分类层高，会浮在上面。 */
function openCategoryDialogFromMenu() {
  closeCategoryMenu()
  openCategoryDialog()
}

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

// 统一实现见 src/utils/format.ts（此前 7 个组件各有一份）
function formatSize(bytes: number): string {
  return formatSizeValue(bytes, { empty: '未知大小' })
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

const INITIAL_HEIGHT = 360

async function resizeToFitContent() {
  await nextTick()
  const panel = document.querySelector('.w-window') as HTMLElement | null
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
  document.addEventListener('click', onDocumentClick)
  document.addEventListener('keydown', onCategoryKeydown)
  // 窗口尺寸变了，固定定位的下拉位置就失效了，直接收起
  window.addEventListener('resize', closeCategoryMenu)
  void loadPending().then(() => { void resizeToFitContent() })
})

onBeforeUnmount(() => {
  document.removeEventListener('click', onDocumentClick)
  document.removeEventListener('keydown', onCategoryKeydown)
  window.removeEventListener('resize', closeCategoryMenu)
})
</script>

<template>
  <main class="w-window-wrap">
    <section class="w-window">
      <header class="w-header">
        <div class="w-heading">
          <div class="w-title" :title="currentFilename">{{ currentFilename || '待确认文件' }}</div>
          <div class="w-subtitle">{{ fetchingInfo ? '正在读取文件信息...' : metaLine }}</div>
        </div>
      </header>

      <form class="w-body" @submit.prevent="confirmDownload(true)" @scroll="closeCategoryMenu">
        <div class="w-field">
          <span class="w-label">URL</span>
          <input :value="url" class="w-control mono" :title="url" readonly />
        </div>

        <div class="w-field">
          <span class="w-label">分类</span>
          <div class="w-control-group">
            <div ref="categorySelectRef" class="w-select" :class="{ open: categoryMenuOpen }">
              <button
                type="button"
                class="w-select-trigger"
                aria-haspopup="listbox"
                :aria-expanded="categoryMenuOpen"
                @click.stop="toggleCategoryMenu"
              >
                <span class="w-select-value">{{ category }}</span>
                <span class="w-select-arrow"></span>
              </button>
            </div>
            <button class="w-icon-btn" type="button" title="添加分类" @click.stop="openCategoryDialogFromMenu">+</button>
          </div>
        </div>

        <div class="w-field">
          <span class="w-label">另存为</span>
          <div class="w-control-group">
            <input v-model="saveAs" class="w-control mono" :title="saveAs" />
            <button class="w-icon-btn" type="button" title="选择保存文件夹" @click="chooseFolder">...</button>
          </div>
        </div>

        <div class="w-field">
          <span></span>
          <label class="w-check">
            <input v-model="useCategoryPath" type="checkbox" @change="syncSaveAsFromCategoryPath" />
            <span>让“{{ category }}”分类使用该路径</span>
          </label>
        </div>

        <div class="w-field">
          <span></span>
          <input
            v-model="categoryPath"
            class="w-control muted mono"
            :disabled="!useCategoryPath"
            :title="categoryPath"
            @input="syncSaveAsFromCategoryPath"
          />
        </div>

        <div v-if="supportsSubtitles" class="w-subtitles">
          <label class="w-check">
            <input v-model="subtitleEnabled" type="checkbox" :disabled="subtitleTracks.length === 0" />
            <span>下载字幕{{ subtitleTracks.length > 0 ? ` (${subtitleTracks.length} 个可用)` : '' }}</span>
          </label>
          <template v-if="subtitleEnabled && subtitleTracks.length > 0">
            <div class="w-sub-langs">
              <label v-for="track in subtitleTracks" :key="track.lang">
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
          <div v-if="subtitleTracks.length === 0 && !loading && !fetchingInfo" class="w-sub-hint">未检测到可用字幕</div>
        </div>

        <div v-if="infoHint" class="w-hint">{{ infoHint }}</div>
        <div v-if="error" class="w-error">{{ error }}</div>
      </form>

      <footer class="w-footer">
        <button class="w-btn" type="button" :disabled="submitting || loading" @click="confirmDownload(false)">
          稍后下载(L)
        </button>
        <button class="w-btn w-btn--primary" type="button" :disabled="!canSubmit" @click="confirmDownload(true)">
          {{ submitting ? '创建中...' : '开始下载(S)' }}
        </button>
        <button class="w-btn" type="button" @click="cancel">取消</button>
      </footer>
    </section>

    <div v-if="addingCategory" class="w-category-layer" @click.stop>
      <form class="w-category-dialog" role="dialog" aria-modal="true" aria-labelledby="category-title" @submit.prevent="confirmCategory">
        <header class="w-category-header">
          <h3 id="category-title">添加分类</h3>
        </header>
        <label class="w-category-field">
          <span>分类名称</span>
          <input v-model="categoryDraft" class="w-control" autofocus />
        </label>
        <footer class="w-category-actions">
          <button class="w-btn" type="button" @click="closeCategoryDialog">取消</button>
          <button class="w-btn w-btn--primary" type="submit" :disabled="!canAddCategory">添加</button>
        </footer>
      </form>
    </div>

    <!-- 分类菜单挂到 body：.w-body 有 overflow-y:auto，留在里面会被裁掉 -->
    <Teleport to="body">
      <ul
        v-if="categoryMenuOpen"
        class="w-select-menu w-select-menu--floating"
        :style="categoryMenuStyle"
        role="listbox"
      >
        <li
          v-for="item in categories"
          :key="item"
          class="w-select-option"
          :class="{ selected: item === category }"
          role="option"
          :aria-selected="item === category"
          @click.stop="selectCategory(item)"
        >
          {{ item }}<span class="tick"></span>
        </li>
      </ul>
    </Teleport>
  </main>
</template>

<style>
/* 样式统一在 src/styles/window.css（w- 体系）中维护 */
</style>

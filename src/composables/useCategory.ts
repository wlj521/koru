import { ref } from 'vue'

const DEFAULT_CATEGORIES = ['常规', '视频', '音乐', '文档', '压缩文件', '程序']

export function loadCategories(): string[] {
  try {
    const raw = window.localStorage.getItem('video-tool.categories')
    const saved = raw ? JSON.parse(raw) : []
    if (Array.isArray(saved)) {
      return [...new Set([...DEFAULT_CATEGORIES, ...saved.filter((item: unknown) => typeof item === 'string' && (item as string).trim())])]
    }
  } catch {}
  return [...DEFAULT_CATEGORIES]
}

export function saveCategories(categories: string[]) {
  window.localStorage.setItem('video-tool.categories', JSON.stringify(categories))
}

export function loadCategoryPaths(): Record<string, string> {
  try {
    const raw = window.localStorage.getItem('video-tool.categoryPaths')
    const saved = raw ? JSON.parse(raw) : {}
    if (saved && typeof saved === 'object' && !Array.isArray(saved)) {
      return saved as Record<string, string>
    }
  } catch {}
  return {}
}

export function saveCategoryPaths(paths: Record<string, string>) {
  window.localStorage.setItem('video-tool.categoryPaths', JSON.stringify(paths))
}

export function withTrailingSeparator(path: string): string {
  if (!path) return ''
  return /[\\/]$/.test(path) ? path : `${path}\\`
}

export function directoryFromSaveAs(path: string): string {
  const index = Math.max(path.lastIndexOf('\\'), path.lastIndexOf('/'))
  return index >= 0 ? path.slice(0, index + 1) : ''
}

export function useCategoryState() {
  const categories = ref(loadCategories())
  const categoryPaths = ref(loadCategoryPaths())
  const addingCategory = ref(false)
  const categoryDraft = ref('')

  function saveCategoryPathForCurrent(
    category: string,
    categoryPath: string,
    useCategoryPath: boolean,
  ) {
    if (!useCategoryPath || !categoryPath.trim()) return
    categoryPaths.value = {
      ...categoryPaths.value,
      [category]: withTrailingSeparator(categoryPath.trim()),
    }
    saveCategoryPaths(categoryPaths.value)
  }

  function openCategoryDialog() {
    categoryDraft.value = ''
    addingCategory.value = true
  }

  function closeCategoryDialog() {
    categoryDraft.value = ''
    addingCategory.value = false
  }

  function confirmCategory(currentCategory: { value: string }) {
    const name = categoryDraft.value.trim()
    if (!name) return
    if (!categories.value.includes(name)) {
      categories.value.push(name)
      saveCategories(categories.value)
    }
    currentCategory.value = name
    closeCategoryDialog()
  }

  return {
    categories,
    categoryPaths,
    addingCategory,
    categoryDraft,
    saveCategoryPathForCurrent,
    openCategoryDialog,
    closeCategoryDialog,
    confirmCategory,
  }
}

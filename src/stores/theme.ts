import { defineStore } from 'pinia'
import { ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'

export type ThemeName = 'yanhui' | 'wubai'

export interface ThemeMeta {
  name: ThemeName
  label: string
  description: string
  bgPreview: string
  accentPreview: string
  textPreview: string
}

const THEME_COLORS: Record<ThemeName, { background: [number, number, number]; text: [number, number, number]; primary: [number, number, number] }> = {
  yanhui: { background: [12, 13, 17], text: [240, 241, 244], primary: [96, 165, 250] },
  wubai:  { background: [247, 248, 250], text: [26, 29, 33], primary: [37, 99, 235] },
}

export const THEMES: ThemeMeta[] = [
  {
    name: 'yanhui',
    label: '深色',
    description: 'Dark Mode',
    bgPreview: '#0C0D11',
    accentPreview: '#60A5FA',
    textPreview: '#F0F1F4',
  },
  {
    name: 'wubai',
    label: '浅色',
    description: 'Light Mode',
    bgPreview: '#F7F8FA',
    accentPreview: '#2563EB',
    textPreview: '#1A1D21',
  },
]

const STORAGE_KEY = 'video-tool.theme'

function applyTheme(name: ThemeName) {
  const root = document.documentElement
  if (name === 'yanhui') {
    root.removeAttribute('data-theme')
  } else {
    root.setAttribute('data-theme', name)
  }
  syncNativeTitlebar(name)
}

function syncNativeTitlebar(name: ThemeName) {
  if (typeof window === 'undefined' || !('__TAURI_INTERNALS__' in window)) return
  const colors = THEME_COLORS[name]
  invoke('apply_native_titlebar_theme', { theme: colors }).catch(() => {})
}

export const useThemeStore = defineStore('theme', () => {
  const theme = ref<ThemeName>('wubai')

  function setTheme(name: ThemeName) {
    theme.value = name
    applyTheme(name)
    try {
      localStorage.setItem(STORAGE_KEY, name)
    } catch {}
  }

  function initTheme() {
    try {
      const saved = localStorage.getItem(STORAGE_KEY) as ThemeName | null
      if (saved && THEMES.some(t => t.name === saved)) {
        theme.value = saved
      }
    } catch {}
    applyTheme(theme.value)
  }

  return { theme, setTheme, initTheme }
})

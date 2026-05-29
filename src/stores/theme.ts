import { defineStore } from 'pinia'
import { ref } from 'vue'

export type ThemeName = 'yanhui' | 'wubai'

export interface ThemeMeta {
  name: ThemeName
  label: string
  description: string
  bgPreview: string
  accentPreview: string
  textPreview: string
}

export const THEMES: ThemeMeta[] = [
  {
    name: 'yanhui',
    label: '深色',
    description: 'Dark Mode',
    bgPreview: '#0f0f11',
    accentPreview: '#5b9cf5',
    textPreview: '#ececef',
  },
  {
    name: 'wubai',
    label: '浅色',
    description: 'Light Mode',
    bgPreview: '#f5f5f7',
    accentPreview: '#007aff',
    textPreview: '#1d1d1f',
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
}

export const useThemeStore = defineStore('theme', () => {
  const theme = ref<ThemeName>('yanhui')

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

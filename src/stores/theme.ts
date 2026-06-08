import { defineStore } from 'pinia'
import { ref } from 'vue'

export type ThemeName = 'yanhui' | 'wubai' | 'lumina'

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
  {
    name: 'lumina',
    label: 'Lumina',
    description: 'Cyber Dark',
    bgPreview: '#0c0d12',
    accentPreview: '#00d4ff',
    textPreview: '#ffffff',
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

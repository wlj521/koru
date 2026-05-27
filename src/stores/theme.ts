import { defineStore } from 'pinia'
import { ref } from 'vue'

export type ThemeName = 'dark' | 'moyin' | 'wubai' | 'yanhui' | 'nuansha'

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
    name: 'dark',
    label: '星夜',
    description: '玻璃态深色',
    bgPreview: '#11111b',
    accentPreview: '#ff8a3d',
    textPreview: '#ffffff',
  },
  {
    name: 'moyin',
    label: '墨隐',
    description: '纯净极简',
    bgPreview: '#0a0a0a',
    accentPreview: '#e8e8e8',
    textPreview: '#e8e8e8',
  },
  {
    name: 'wubai',
    label: '雾白',
    description: '柔光浅色',
    bgPreview: '#f5f3f0',
    accentPreview: '#2c2825',
    textPreview: '#2c2825',
  },
  {
    name: 'yanhui',
    label: '岩灰',
    description: '硬朗工业',
    bgPreview: '#161618',
    accentPreview: '#3b82f6',
    textPreview: '#e4e4e7',
  },
  {
    name: 'nuansha',
    label: '暖砂',
    description: '温润深色',
    bgPreview: '#1a1714',
    accentPreview: '#d4a574',
    textPreview: '#e8ddd2',
  },
]

const STORAGE_KEY = 'video-tool.theme'

function applyTheme(name: ThemeName) {
  const root = document.documentElement
  if (name === 'dark') {
    root.removeAttribute('data-theme')
  } else {
    root.setAttribute('data-theme', name)
  }
}

export const useThemeStore = defineStore('theme', () => {
  const theme = ref<ThemeName>('dark')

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

export interface PlatformFormat {
  url?: string
  audioUrl?: string
  audioContentLength?: number
  mimeType?: string
  qualityLabel?: string
  height?: number
  width?: number
  fps?: number
  bandwidth?: number
  bitrate?: number
  contentLength?: number
  format?: string
  itag?: number | string
  formatSelector?: string
}

export interface PlatformVideoDetail {
  platform?: string
  awemeId?: string
  current?: boolean
  title?: string
  pageUrl?: string
  url?: string
  audioUrl?: string
  formats?: PlatformFormat[]
  subtitles?: Array<{ lang: string; label: string; url: string; format: string }>
}

export const BUTTON_CLASS = 'video-tool-download-button'
export const MENU_CLASS = 'video-tool-candidate-menu'
export const MIN_VIDEO_WIDTH = 180
export const MIN_VIDEO_HEIGHT = 120
export const MENU_OPTION_LIMIT = 10

import type { Candidate } from './types.js'
import type { PlatformVideoDetail } from './content-types.js'
import { youtubePageUrl, youtubeVideoId, youtubePageKey } from './youtube-helpers.js'
import { filenameFromPage } from './shared-candidate-utils.js'

export const youtubeDetailCache = new Map<string, PlatformVideoDetail>()

export function currentYouTubeVideoId() {
  const hrefId = youtubeVideoId(window.location.href)
  if (hrefId) return hrefId

  const watchFlexy = document.querySelector<HTMLElement>('ytd-watch-flexy')
  const flexyId = String(
    watchFlexy?.getAttribute('video-id')
      || watchFlexy?.getAttribute('current-video-id')
      || '',
  ).trim()
  if (flexyId) return flexyId

  const metaId = document.querySelector<HTMLMetaElement>('meta[itemprop="videoId"]')?.content?.trim()
  if (metaId) return metaId

  try {
    const videoData = (window as any).movie_player?.getVideoData?.()
    const playerId = String(videoData?.video_id || videoData?.videoId || '').trim()
    if (playerId) return playerId
  } catch {
    // ignore player access errors
  }

  const direct = String((window as any).ytInitialPlayerResponse?.videoDetails?.videoId || '').trim()
  if (direct) return direct

  return ''
}

export function currentYouTubePageUrl() {
  const canonical = document.querySelector<HTMLLinkElement>('link[rel="canonical"]')?.href
  const currentVideoId = currentYouTubeVideoId()
  if (currentVideoId) return `https://www.youtube.com/watch?v=${currentVideoId}`
  return youtubePageUrl(window.location.href) || youtubePageUrl(canonical)
}

export function currentYouTubePageKey() {
  const currentVideoId = currentYouTubeVideoId()
  if (currentVideoId) return `youtube:${currentVideoId}`
  return youtubePageKey(currentYouTubePageUrl()) || youtubePageKey(window.location.href)
}

export function youtubePageCandidate(): Candidate | null {
  const pageUrl = currentYouTubePageUrl()
  if (!pageUrl) return null
  const pageKey = currentYouTubePageKey()
  return {
    url: pageUrl,
    filename: filenameFromPage('youtube'),
    mimeType: 'text/html',
    source: 'youtube',
    pageUrl,
    referer: pageUrl,
    pageKey: pageKey || undefined,
    qualityLabel: '\u6700\u4f73',
    captureSource: 'page',
  }
}

export function cacheYoutubeDetail(detail: PlatformVideoDetail) {
  const pageKey = youtubePageKey(detail.pageUrl)
  if (!pageKey) return
  youtubeDetailCache.delete(pageKey)
  youtubeDetailCache.set(pageKey, detail)
  while (youtubeDetailCache.size > 8) {
    const oldestKey = youtubeDetailCache.keys().next().value
    if (!oldestKey) break
    youtubeDetailCache.delete(oldestKey)
  }
  try {
    sessionStorage.setItem('vt_yt_player', JSON.stringify({
      detail,
      capturedAt: Date.now(),
      href: window.location.href,
    }))
  } catch {
    // storage may be full
  }
}

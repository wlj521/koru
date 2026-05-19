import { Candidate } from './types'

export function detectDouyin(): Candidate[] {
  const candidates: Candidate[] = []

  const videoEl = document.querySelector('video')
  if (videoEl?.src) {
    candidates.push({
      url: videoEl.src,
      filename: `douyin_${Date.now()}.mp4`,
      mimeType: 'video/mp4',
      source: 'douyin',
    })
  }

  const awemeMatch = /aweme_id["']:\s*["'](\d+)["']/.exec(document.documentElement.innerHTML)
  if (awemeMatch) {
    candidates.push({
      url: window.location.href,
      filename: `douyin_${awemeMatch[1]}.mp4`,
      mimeType: 'video/mp4',
      source: 'douyin',
    })
  }

  const seen = new Set<string>()
  return candidates.filter(c => {
    if (seen.has(c.url)) return false
    seen.add(c.url)
    return true
  })
}

import { Candidate } from './types'

export function detectXiaohongshu(): Candidate[] {
  const candidates: Candidate[] = []

  const videoEl = document.querySelector('video')
  if (videoEl?.src) {
    candidates.push({
      url: videoEl.src,
      filename: `xiaohongshu_${Date.now()}.mp4`,
      mimeType: 'video/mp4',
      source: 'xiaohongshu',
    })
  }

  const noteMatch = /\/explore\/([a-f0-9]+)/.exec(window.location.pathname)
  if (noteMatch) {
    candidates.push({
      url: window.location.href,
      filename: `xiaohongshu_${noteMatch[1]}.mp4`,
      mimeType: 'video/mp4',
      source: 'xiaohongshu',
    })
  }

  const seen = new Set<string>()
  return candidates.filter(c => {
    if (seen.has(c.url)) return false
    seen.add(c.url)
    return true
  })
}

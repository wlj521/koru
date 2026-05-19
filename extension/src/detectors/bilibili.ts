import { Candidate } from './types'

export function detectBilibili(): Candidate[] {
  const candidates: Candidate[] = []

  const meta = document.querySelector('meta[name="title"]')
  const title = meta?.getAttribute('content')?.trim() || document.title.replace(/ - 哔哩哔哩.*$/, '') || 'bilibili_video'

  const videoEl = document.querySelector('video')
  if (videoEl?.src) {
    candidates.push({
      url: videoEl.src,
      filename: `${title}.mp4`,
      mimeType: 'video/mp4',
      source: 'bilibili',
    })
  }

  const aidMatch = /aid=(\d+)/.exec(document.documentElement.innerHTML)
  const bvidMatch = /bvid["']:\s*["'](BV[\w]+)["']/.exec(document.documentElement.innerHTML)

  if (aidMatch || bvidMatch) {
    const pageUrl = window.location.href.replace(/\?.*$/, '') + (bvidMatch ? `?bvid=${bvidMatch[1]}` : `?aid=${aidMatch![1]}`)
    candidates.push({
      url: pageUrl,
      filename: `${title}.mp4`,
      mimeType: 'video/mp4',
      source: 'bilibili',
    })
  }

  const seen = new Set<string>()
  return candidates.filter(c => {
    if (seen.has(c.url)) return false
    seen.add(c.url)
    return true
  })
}

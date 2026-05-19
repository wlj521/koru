import { Candidate } from './types'

export function detectYouTube(): Candidate[] {
  const candidates: Candidate[] = []

  const script = document.querySelector('script#__NEXT_DATA__')
  if (script?.textContent) {
    try {
      const data = JSON.parse(script.textContent)
      const videoId = data?.props?.pageProps?.videoData?.id
      if (videoId) {
        candidates.push({
          url: `https://www.youtube.com/watch?v=${videoId}`,
          filename: `youtube_${videoId}.mp4`,
          mimeType: 'video/mp4',
          source: 'youtube',
        })
      }
    } catch { /* ignore */ }
  }

  const ytInitialMatch = /var\s+ytInitialPlayerResponse\s*=\s*({.+?});/.exec(document.documentElement.innerHTML)
  if (ytInitialMatch) {
    try {
      const player = JSON.parse(ytInitialMatch[1])
      const details = player?.videoDetails
      if (details?.videoId) {
        const title = (details.title || details.videoId).replace(/[<>:"/\\|?*]/g, '_')
        candidates.push({
          url: `https://www.youtube.com/watch?v=${details.videoId}`,
          filename: `${title}.mp4`,
          mimeType: 'video/mp4',
          source: 'youtube',
        })
      }
    } catch { /* ignore */ }
  }

  const urlMatch = /\/watch\?v=([\w-]{11})/.exec(window.location.href)
  if (urlMatch) {
    const titleEl = document.querySelector('h1 yt-formatted-string')
    const title = titleEl?.textContent?.trim()?.replace(/[<>:"/\\|?*]/g, '_') || urlMatch[1]
    candidates.push({
      url: window.location.href,
      filename: `${title}.mp4`,
      mimeType: 'video/mp4',
      source: 'youtube',
    })
  }

  const seen = new Set<string>()
  return candidates.filter(c => {
    if (seen.has(c.url)) return false
    seen.add(c.url)
    return true
  })
}

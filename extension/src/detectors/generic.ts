import { Candidate } from './types'

export function detectGeneric(): Candidate[] {
  const candidates: Candidate[] = []
  const dlExtensions = ['.mp4', '.mkv', '.mp3', '.zip', '.pdf']

  document.querySelectorAll<HTMLSourceElement>('video > source').forEach(s => {
    if (s.src) {
      candidates.push({
        url: s.src,
        filename: s.src.split('/').pop() || 'video.mp4',
        mimeType: s.type || 'video/mp4',
        source: 'video',
      })
    }
  })

  document.querySelectorAll<HTMLVideoElement>('video[src]').forEach(v => {
    if (v.src) {
      candidates.push({
        url: v.src,
        filename: v.src.split('/').pop() || 'video.mp4',
        mimeType: 'video/mp4',
        source: 'video',
      })
    }
  })

  document.querySelectorAll<HTMLAnchorElement>('a[href]').forEach(a => {
    const href = a.href.split('?')[0].toLowerCase()
    const ext = '.' + (href.split('.').pop() || '')
    if (dlExtensions.includes(ext)) {
      candidates.push({
        url: a.href,
        filename: a.download || a.href.split('/').pop() || 'download',
        mimeType: 'application/octet-stream',
        source: 'link',
      })
    }
  })

  const seen = new Set<string>()
  return candidates.filter(c => {
    if (seen.has(c.url)) return false
    seen.add(c.url)
    return true
  })
}

export function youtubePageUrl(url?: string) {
  if (!url) return undefined
  try {
    const parsed = new URL(url)
    const host = parsed.hostname.replace(/^www\./, '')
    if (host === 'youtu.be') {
      const id = parsed.pathname.split('/').filter(Boolean)[0]
      return id ? `https://youtu.be/${id}` : undefined
    }
    if (!host.endsWith('youtube.com')) return undefined
    if (parsed.pathname === '/watch') {
      const id = parsed.searchParams.get('v')
      return id ? `https://www.youtube.com/watch?v=${id}` : undefined
    }
    const match = /^\/(shorts|live|embed)\/([\w-]{6,})/.exec(parsed.pathname)
    if (match) return `https://www.youtube.com/${match[1]}/${match[2]}`
  } catch {
    // fall through
  }
  return undefined
}

export function youtubeVideoId(url?: string) {
  if (!url) return undefined
  try {
    const parsed = new URL(url)
    const host = parsed.hostname.replace(/^www\./, '')
    if (host === 'youtu.be') {
      return parsed.pathname.split('/').filter(Boolean)[0] || undefined
    }
    if (!host.endsWith('youtube.com')) return undefined
    if (parsed.pathname === '/watch') {
      return parsed.searchParams.get('v') || undefined
    }
    const match = /^\/(shorts|live|embed)\/([\w-]{6,})/.exec(parsed.pathname)
    return match?.[2] || undefined
  } catch {
    return undefined
  }
}

export function youtubePageKey(url?: string) {
  const videoId = youtubeVideoId(url)
  return videoId ? `youtube:${videoId}` : undefined
}

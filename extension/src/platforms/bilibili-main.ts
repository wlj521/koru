interface BiliDashStream {
  baseUrl?: string
  base_url?: string
  width?: number
  height?: number
  id?: number
  bandwidth?: number
  codecs?: string
}

function readBilibiliPlayInfo(): any {
  const direct = (window as any).__playinfo__
  if (direct) return direct

  for (const script of document.querySelectorAll('script')) {
    const text = script.textContent || ''
    if (!text.includes('__playinfo__')) continue
    const match = /__playinfo__\s*=\s*(\{[\s\S]*?\})\s*[;<]/.exec(text)
    if (!match) continue
    try {
      return JSON.parse(match[1])
    } catch {
      // keep scanning
    }
  }

  return null
}

function qualityLabel(stream: BiliDashStream) {
  const height = stream.height || stream.id || 0
  if (height >= 2160) return '4K'
  if (height >= 1440) return '2K'
  if (height >= 1080) return '1080P'
  if (height >= 720) return '720P'
  if (height >= 480) return '480P'
  return height > 0 ? `${height}P` : '默认'
}

function dispatchBilibiliVideo() {
  if (!/bilibili\.com$/i.test(location.hostname) && !/\.bilibili\.com$/i.test(location.hostname)) return

  const playInfo = readBilibiliPlayInfo()
  const data = playInfo?.data || playInfo
  const dash = data?.dash
  if (!dash) return

  const formats = (dash.video || [])
    .map((stream: BiliDashStream) => ({
      url: stream.baseUrl || stream.base_url || '',
      qualityLabel: qualityLabel(stream),
      height: stream.height || stream.id || 0,
      width: stream.width || 0,
      bandwidth: stream.bandwidth || 0,
      codecs: stream.codecs || '',
      format: 'mp4',
    }))
    .filter((format: { url: string }) => Boolean(format.url))
    .sort((a: { height: number; bandwidth: number }, b: { height: number; bandwidth: number }) =>
      (b.height || 0) - (a.height || 0) || (b.bandwidth || 0) - (a.bandwidth || 0)
    )

  const audio = (dash.audio || [])
    .map((stream: BiliDashStream) => ({
      url: stream.baseUrl || stream.base_url || '',
      bandwidth: stream.bandwidth || 0,
    }))
    .filter((stream: { url: string }) => Boolean(stream.url))
    .sort((a: { bandwidth: number }, b: { bandwidth: number }) => (b.bandwidth || 0) - (a.bandwidth || 0))[0]

  if (formats.length === 0) return

  const detail = {
    platform: 'bilibili',
    title: document.title.replace(/\s*[-_]\s*(哔哩哔哩|bilibili).*$/i, ''),
    audioUrl: audio?.url || '',
    formats,
  }
  window.dispatchEvent(new CustomEvent('__video_tool_platform_video', { detail }))
  window.postMessage({ source: 'video-tool-platform-video', detail }, '*')
}

dispatchBilibiliVideo()
window.setTimeout(dispatchBilibiliVideo, 300)
window.setTimeout(dispatchBilibiliVideo, 1200)
window.setTimeout(dispatchBilibiliVideo, 3000)

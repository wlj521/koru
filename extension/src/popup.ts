interface Candidate {
  url: string
  filename: string
  mimeType: string
  source: string
  audioUrl?: string
  requestHeaders?: Record<string, string>
  audioRequestHeaders?: Record<string, string>
  pageUrl?: string
  referer?: string
  contentLength?: number
  height?: number
  bitrate?: number
  qualityLabel?: string
  captureSource?: string
  formatSelector?: string
}

function escapeHtml(value?: string) {
  return String(value || '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
}

function popupYoutubePageUrl(url?: string) {
  if (!url) return ''
  try {
    const parsed = new URL(url)
    const host = parsed.hostname.replace(/^www\./, '')
    if (host === 'youtu.be') {
      const id = parsed.pathname.split('/').filter(Boolean)[0]
      return id ? `https://youtu.be/${id}` : ''
    }
    if (!host.endsWith('youtube.com')) return ''
    if (parsed.pathname === '/watch') {
      const id = parsed.searchParams.get('v')
      return id ? `https://www.youtube.com/watch?v=${id}` : ''
    }
    const match = /^\/(shorts|live|embed)\/([\w-]{6,})/.exec(parsed.pathname)
    if (match) return `https://www.youtube.com/${match[1]}/${match[2]}`
  } catch {
    // fall through
  }
  return ''
}

function compactCandidates(items: Candidate[]) {
  const youtubePages = items.filter(candidate => candidate.source === 'youtube' && popupYoutubePageUrl(candidate.url))
  const nonYoutubePages = items.filter(candidate => !(candidate.source === 'youtube' && popupYoutubePageUrl(candidate.url)))
  if (youtubePages.length > 0) {
    const latestByPage = new Map<string, Candidate>()
    youtubePages.forEach(candidate => {
      const pageUrl = popupYoutubePageUrl(candidate.url)
      latestByPage.set(pageUrl, {
        ...candidate,
        url: pageUrl,
        pageUrl,
        referer: pageUrl,
        audioUrl: undefined,
        requestHeaders: undefined,
        audioRequestHeaders: undefined,
      })
    })
    return [...latestByPage.values(), ...dedupeCandidates(nonYoutubePages)]
  }

  return dedupeCandidates(items)
}

function dedupeCandidates(items: Candidate[]) {
  const seen = new Set<string>()
  return items.filter(candidate => {
    const key = `${candidate.source}:${candidate.url}`
    if (seen.has(key)) return false
    seen.add(key)
    return true
  })
}

function popupFormatBytes(bytes?: number) {
  if (!bytes || bytes <= 0) return ''
  const units = ['B', 'KB', 'MB', 'GB']
  let value = bytes
  let index = 0
  while (value >= 1024 && index < units.length - 1) {
    value /= 1024
    index += 1
  }
  return `${value >= 10 || index === 0 ? value.toFixed(0) : value.toFixed(1)} ${units[index]}`
}

function candidateMeta(candidate: Candidate) {
  return [
    candidate.qualityLabel || (candidate.height ? `${candidate.height}P` : ''),
    popupFormatBytes(candidate.contentLength),
    candidate.captureSource === 'network' ? '\u6d4f\u89c8\u5668\u76f4\u94fe' : '',
  ].filter(Boolean).join(' / ')
}

function sendDownload(candidate: Candidate) {
  const ext = (candidate.filename || '').split('.').pop()?.toLowerCase() || ''
  const outputFormat = (ext === 'mkv' || ext === 'mp4') ? ext : undefined
  chrome.runtime.sendMessage({
    type: 'DOWNLOAD_NOW',
    url: candidate.url,
    filename: candidate.filename,
    platform: candidate.source,
    audioUrl: candidate.audioUrl,
    requestHeaders: candidate.requestHeaders,
    audioRequestHeaders: candidate.audioRequestHeaders,
    pageUrl: candidate.pageUrl,
    referer: candidate.referer,
    formatSelector: candidate.formatSelector,
    contentLength: candidate.contentLength,
    outputFormat,
  })
}

chrome.storage.local.get(['candidates'], (result) => {
  const candidates = compactCandidates(Array.isArray(result.candidates) ? result.candidates as Candidate[] : [])
  const container = document.getElementById('candidates')
  const tabCount = document.getElementById('tabCount')
  if (!container) return

  if (tabCount) {
    tabCount.textContent = candidates.length > 0 ? `(${candidates.length})` : ''
  }

  if (candidates.length === 0) {
    container.innerHTML = '<div class="empty">&#26410;&#26816;&#27979;&#21040;&#21487;&#19979;&#36733;&#20869;&#23481;</div>'
    return
  }

  container.innerHTML = candidates
    .map((c, index) =>
      `<div class="item" data-index="${index}">
        <div class="name">${escapeHtml(c.filename)}</div>
        <div class="meta">
          <span class="source">${escapeHtml(c.source)}</span>
          <span>${escapeHtml(candidateMeta(c))}</span>
          <span>${escapeHtml(c.url)}</span>
        </div>
      </div>`
    ).join('')

  container.querySelectorAll('.item').forEach((el) => {
    el.addEventListener('click', () => {
      const index = Number((el as HTMLElement).dataset.index)
      const candidate = candidates[index]
      if (candidate?.url) {
        sendDownload(candidate)
        window.close()
      }
    })
  })
})

document.getElementById('downloadAll')?.addEventListener('click', () => {
  chrome.storage.local.get(['candidates'], (result) => {
    const candidates = compactCandidates(Array.isArray(result.candidates) ? result.candidates as Candidate[] : [])
    candidates.forEach(c => {
      sendDownload(c)
    })
    window.close()
  })
})

document.getElementById('refresh')?.addEventListener('click', () => {
  chrome.tabs.query({ active: true, currentWindow: true }, (tabs) => {
    if (tabs[0]?.id) {
      chrome.tabs.sendMessage(tabs[0].id, { type: 'REFRESH_CANDIDATES' }).catch(() => {})
    }
  })
  window.close()
})

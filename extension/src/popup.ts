interface Candidate {
  url: string
  filename: string
  mimeType: string
  source: string
  audioUrl?: string
  pageUrl?: string
  referer?: string
}

chrome.storage.local.get(['candidates'], (result) => {
  const candidates = Array.isArray(result.candidates) ? result.candidates as Candidate[] : []
  const container = document.getElementById('candidates')
  const tabCount = document.getElementById('tabCount')
  if (!container) return

  if (tabCount) {
    tabCount.textContent = candidates.length > 0 ? `(${candidates.length})` : ''
  }

  if (candidates.length === 0) {
    container.innerHTML = '<div class="empty">未检测到可下载内容</div>'
    return
  }

  container.innerHTML = candidates
    .map((c) =>
      `<div class="item" data-url="${c.url}" data-filename="${c.filename}" data-platform="${c.source}" data-audio-url="${c.audioUrl || ''}" data-page-url="${c.pageUrl || ''}" data-referer="${c.referer || ''}">
        <div class="name">${c.filename}</div>
        <div class="meta">
          <span class="source">${c.source}</span>
          <span>${c.url}</span>
        </div>
      </div>`
    ).join('')

  container.querySelectorAll('.item').forEach((el) => {
    el.addEventListener('click', () => {
      const url = (el as HTMLElement).dataset.url
      const filename = (el as HTMLElement).dataset.filename
      const platform = (el as HTMLElement).dataset.platform
      const audioUrl = (el as HTMLElement).dataset.audioUrl || undefined
      const pageUrl = (el as HTMLElement).dataset.pageUrl || undefined
      const referer = (el as HTMLElement).dataset.referer || undefined
      if (url) {
        chrome.runtime.sendMessage({ type: 'DOWNLOAD_NOW', url, filename, platform, audioUrl, pageUrl, referer })
        window.close()
      }
    })
  })
})

document.getElementById('downloadAll')?.addEventListener('click', () => {
  chrome.storage.local.get(['candidates'], (result) => {
    const candidates = Array.isArray(result.candidates) ? result.candidates as Candidate[] : []
    candidates.forEach(c => {
      chrome.runtime.sendMessage({ type: 'DOWNLOAD_NOW', url: c.url, filename: c.filename, platform: c.source, audioUrl: c.audioUrl, pageUrl: c.pageUrl, referer: c.referer })
    })
    window.close()
  })
})

document.getElementById('refresh')?.addEventListener('click', () => {
  chrome.tabs.query({ active: true, currentWindow: true }, (tabs) => {
    if (tabs[0]?.id) {
      chrome.tabs.sendMessage(tabs[0].id, { type: 'REFRESH_CANDIDATES' })
    }
  })
  window.close()
})

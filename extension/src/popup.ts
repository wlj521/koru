interface Candidate {
  url: string
  filename: string
  mimeType: string
  source: string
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
      `<div class="item" data-url="${c.url}" data-filename="${c.filename}">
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
      if (url) {
        chrome.runtime.sendMessage({ type: 'DOWNLOAD_NOW', url, filename })
        window.close()
      }
    })
  })
})

document.getElementById('downloadAll')?.addEventListener('click', () => {
  chrome.storage.local.get(['candidates'], (result) => {
    const candidates = Array.isArray(result.candidates) ? result.candidates as Candidate[] : []
    candidates.forEach(c => {
      chrome.runtime.sendMessage({ type: 'DOWNLOAD_NOW', url: c.url, filename: c.filename })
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

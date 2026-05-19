import { detectCandidates, detectPlatform } from './detectors/index'
import { Candidate } from './detectors/types'

let candidates = detectCandidates()

if (candidates.length > 0) {
  chrome.runtime.sendMessage({ type: 'DOWNLOAD_CANDIDATES', candidates })

  const btn = document.createElement('div')
  btn.textContent = '⬇ 下载'
  btn.style.cssText = `
    position: fixed; bottom: 20px; right: 20px;
    background: #d94526; color: white; padding: 8px 16px;
    border-radius: 6px; cursor: pointer; z-index: 2147483647;
    font-family: sans-serif; font-size: 13px;
    box-shadow: 0 2px 8px rgba(0,0,0,0.3);
  `
  btn.addEventListener('click', () => {
    const sorted = [...candidates]
    const platform = detectPlatform()
    if (platform !== 'generic' && platform !== '') {
      sorted.sort((a, b) => (a.source === platform ? -1 : 1))
    }
    const best = sorted[0]
    chrome.runtime.sendMessage({
      type: 'DOWNLOAD_NOW',
      url: best.url,
      filename: best.filename,
    })
  })
  document.body.appendChild(btn)
}

chrome.runtime.onMessage.addListener((msg) => {
  if (msg.type === 'REFRESH_CANDIDATES') {
    candidates = detectCandidates()
    if (candidates.length > 0) {
      chrome.runtime.sendMessage({ type: 'DOWNLOAD_CANDIDATES', candidates })
    }
  }
})

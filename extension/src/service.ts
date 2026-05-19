let nativePort: chrome.runtime.Port | null = null

function connectNative() {
  try {
    nativePort = chrome.runtime.connectNative('com.videotool.native')
    nativePort.onMessage.addListener((msg) => console.log('NMH:', msg))
    nativePort.onDisconnect.addListener(() => {
      nativePort = null
      setTimeout(connectNative, 3000)
    })
  } catch {
    setTimeout(connectNative, 5000)
  }
}

chrome.runtime.onMessage.addListener((msg, sender, sendResponse) => {
  if (msg.type === 'DOWNLOAD_CANDIDATES') {
    if (nativePort) {
      nativePort.postMessage({
        type: 'candidates',
        candidates: msg.candidates,
        tabId: sender.tab?.id,
      })
    }
    chrome.storage.local.set({ candidates: msg.candidates })
  }

  if (msg.type === 'DOWNLOAD_NOW') {
    if (nativePort) {
      nativePort.postMessage({
        type: 'download',
        url: msg.url,
        filename: msg.filename,
      })
    }
    chrome.storage.local.set({ lastDownload: { url: msg.url, filename: msg.filename } })
  }

  if (msg.type === 'FETCH_INFO') {
    fetch(msg.url)
      .then(r => r.text())
      .then(text => {
        const contentType = msg.url.includes('youtube') ? 'text/html' : 'application/json'
        sendResponse({ text, contentType })
      })
      .catch(e => sendResponse({ error: String(e) }))
    return true
  }
  return true
})

chrome.runtime.onStartup.addListener(connectNative)
chrome.runtime.onInstalled.addListener(connectNative)
connectNative()

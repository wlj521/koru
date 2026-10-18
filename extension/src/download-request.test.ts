import { describe, expect, it } from 'vitest'
import { buildDownloadRequest } from './download-request.js'

describe('buildDownloadRequest', () => {
  it('把扩展的 camelCase 字段映射成桌面 API 的键', () => {
    const body = buildDownloadRequest({
      url: 'https://x/a.mp4',
      filename: 'a.mp4',
      platform: 'bilibili',
      pageUrl: 'https://x/page',
      audioUrl: 'https://x/a.m4a',
      referer: 'https://x/page',
      requestHeaders: { cookie: 'k=v' },
      audioRequestHeaders: { referer: 'https://x' },
      formatSelector: 'bestvideo',
      contentLength: 123,
      outputFormat: 'mp3',
      subtitles: [{ lang: 'zh', label: '中文', url: 'https://x/zh.vtt', format: 'vtt' }],
    })

    expect(body).toEqual({
      url: 'https://x/a.mp4',
      filename: 'a.mp4',
      platform: 'bilibili',
      pageUrl: 'https://x/page',
      audioUrl: 'https://x/a.m4a',
      referer: 'https://x/page',
      requestHeaders: { cookie: 'k=v' },
      audioRequestHeaders: { referer: 'https://x' },
      formatSelector: 'bestvideo',
      contentLength: 123,
      outputFormat: 'mp3',
      subtitleUrls:
        '[{"lang":"zh","label":"中文","url":"https://x/zh.vtt","format":"vtt"}]',
    })
  })

  it('省略未提供的可选字段，不发送 undefined', () => {
    const body = buildDownloadRequest({ url: 'https://x/a.mp4', platform: 'browser' })

    expect(body).toEqual({ url: 'https://x/a.mp4', platform: 'browser' })
    expect('audioUrl' in body).toBe(false)
    expect('subtitleUrls' in body).toBe(false)
  })

  it('subtitleLangs 与 subtitles 同时给出时一并发送', () => {
    const body = buildDownloadRequest({
      url: 'https://x/a.mp4',
      platform: 'youtube',
      subtitles: [{ lang: 'zh', label: '中文', url: 'https://x/zh.vtt', format: 'vtt' }],
      subtitleLangs: 'zh',
    })

    expect(body.subtitleLangs).toBe('zh')
    expect(JSON.parse(body.subtitleUrls!)).toEqual([
      { lang: 'zh', label: '中文', url: 'https://x/zh.vtt', format: 'vtt' },
    ])
  })
})

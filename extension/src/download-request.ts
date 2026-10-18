import type { SubtitleInfo } from './types.js'

/**
 * 发往桌面端 `POST /download` 的请求体。
 *
 * 键名必须与 Rust 侧 `DownloadRequest`（src-tauri/src/api/server.rs）一致。
 * 这个类型和构造函数是**唯一**的构造入口：以前三处各自拼 body，结果 nmh 那条
 * 路径静默漏掉了 `outputFormat` / `subtitleUrls`，表现为「选 mp3 却下到网页」。
 *
 * serde 默认忽略未知字段、缺失的 Option 变 None——漏字段不会报错，只会静默降级。
 * 所以新增字段时必须同时改这里和 Rust 侧的 `DownloadRequest`。
 */
export interface DownloadRequestBody {
  url: string
  filename?: string
  platform?: string
  pageUrl?: string
  audioUrl?: string
  requestHeaders?: Record<string, string>
  audioRequestHeaders?: Record<string, string>
  referer?: string
  formatSelector?: string
  contentLength?: number
  outputFormat?: string
  /** JSON 字符串化的字幕轨列表（Rust 侧是 String，不是数组）。 */
  subtitleUrls?: string
  subtitleLangs?: string
}

export interface DownloadRequestInput {
  url: string
  filename?: string
  platform?: string
  pageUrl?: string
  audioUrl?: string
  requestHeaders?: Record<string, string>
  audioRequestHeaders?: Record<string, string>
  referer?: string
  formatSelector?: string
  contentLength?: number
  outputFormat?: string
  subtitles?: SubtitleInfo[]
  subtitleLangs?: string
}

/** 构造请求体，省略所有未提供的可选字段。 */
export function buildDownloadRequest(input: DownloadRequestInput): DownloadRequestBody {
  const body: DownloadRequestBody = { url: input.url }

  if (input.filename !== undefined) body.filename = input.filename
  if (input.platform !== undefined) body.platform = input.platform
  if (input.pageUrl !== undefined) body.pageUrl = input.pageUrl
  if (input.audioUrl !== undefined) body.audioUrl = input.audioUrl
  if (input.requestHeaders !== undefined) body.requestHeaders = input.requestHeaders
  if (input.audioRequestHeaders !== undefined) body.audioRequestHeaders = input.audioRequestHeaders
  if (input.referer !== undefined) body.referer = input.referer
  if (input.formatSelector !== undefined) body.formatSelector = input.formatSelector
  if (input.contentLength !== undefined) body.contentLength = input.contentLength
  if (input.outputFormat !== undefined) body.outputFormat = input.outputFormat
  if (input.subtitles && input.subtitles.length > 0) {
    body.subtitleUrls = JSON.stringify(input.subtitles)
  }
  if (input.subtitleLangs !== undefined) body.subtitleLangs = input.subtitleLangs

  return body
}

import { describe, expect, it } from 'vitest'
import { describeDownloadError, downloadErrorTag } from './downloadError'

describe('downloadError', () => {
  it('recognizes YouTube login and bot checks before generic HTTP errors', () => {
    const error = describeDownloadError(
      'ERROR: [youtube] sign in to confirm you are not a bot; HTTP Error 403: Forbidden',
    )
    expect(error.tag).toBe('需要登录')
    expect(error.title).toContain('登录')
  })

  it('recognizes unavailable videos from yt-dlp output', () => {
    const error = describeDownloadError(
      'yt-dlp failed with exit code Some(1): ERROR: [youtube] This video is unavailable',
    )
    expect(error.tag).toBe('视频不可用')
    expect(error.action).toContain('浏览器')
  })

  it('maps common HTTP status codes', () => {
    expect(downloadErrorTag('HEAD request got HTTP 403 (Forbidden)')).toBe('访问被拒')
    expect(downloadErrorTag('HTTP Error 404: Not Found')).toBe('链接失效')
    expect(downloadErrorTag('server returned HTTP 429 Too Many Requests')).toBe('请求过频')
    expect(downloadErrorTag('HTTP Error 503: Service Unavailable')).toBe('站点异常')
  })

  it('recognizes disk and permission failures', () => {
    expect(downloadErrorTag('No space left on device (os error 112)')).toBe('磁盘不足')
    expect(downloadErrorTag('Access is denied. (os error 5)')).toBe('文件不可写')
  })

  it('recognizes proxy failures before connection refused', () => {
    expect(
      downloadErrorTag('代理连接失败: connection refused (os error 10061)（代理 127.0.0.1:7897）'),
    ).toBe('代理失败')
  })

  it('preserves the full raw error and provides a fallback', () => {
    const raw = 'something exotic happened\nwith a second line'
    const error = describeDownloadError(raw)
    expect(error.tag).toBe('下载失败')
    expect(error.raw).toBe(raw)
    expect(error.description).toContain('技术信息')
  })
})

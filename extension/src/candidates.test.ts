import { describe, expect, it } from 'vitest'
import {
  filenameFromContentDisposition,
  isMediaFilename,
  mediaFilename,
  responseHeaderRawValue,
  shouldCaptureRequestHeaders,
} from './candidates.js'
import { candidateExtension, menuCandidateFlagsLabel } from './content-candidates.js'
import { detectDashDrm, detectM3u8Drm } from './shared-candidate-utils.js'

describe('filenameFromContentDisposition', () => {
  it('解析普通带引号文件名', () => {
    expect(filenameFromContentDisposition('attachment; filename="clip.mp4"')).toBe('clip.mp4')
  })

  it('优先使用 RFC 5987 的 filename*', () => {
    expect(
      filenameFromContentDisposition(
        "attachment; filename=\"fallback.mp4\"; filename*=UTF-8''%E8%A7%86%E9%A2%91.mp4",
      ),
    ).toBe('视频.mp4')
  })

  it('去掉路径并清理非法字符', () => {
    expect(filenameFromContentDisposition('attachment; filename="../../a:b.mp4"')).toBe('a_b.mp4')
  })

  it('没有文件名时返回 undefined', () => {
    expect(filenameFromContentDisposition('attachment')).toBeUndefined()
  })
})

describe('响应头与请求头捕获', () => {
  it('原始响应头保留文件名大小写', () => {
    expect(
      responseHeaderRawValue(
        [{ name: 'Content-Disposition', value: 'attachment; filename="Clip.MP4"' }],
        'content-disposition',
      ),
    ).toBe('attachment; filename="Clip.MP4"')
  })

  it('识别媒体文件名', () => {
    expect(isMediaFilename('clip.mpd')).toBe(true)
    expect(isMediaFilename('clip.m3u8')).toBe(true)
    expect(isMediaFilename('clip.txt')).toBe(false)
  })

  it('HLS/DASH 清单文件名落到 mp4，不把清单当成品', () => {
    expect(mediaFilename('https://cdn.example.com/playlist.m3u8', 'video')).toBe('playlist.mp4')
    expect(mediaFilename('https://cdn.example.com/manifest.mpd', 'video')).toBe('manifest.mp4')
    expect(mediaFilename('https://cdn.example.com/clip.mp4', 'video')).toBe('clip.mp4')
  })

  it('对无扩展名的 XHR/media 请求也捕获请求头', () => {
    expect(shouldCaptureRequestHeaders('https://cdn.example.com/opaque/id', 'media')).toBe(true)
    expect(shouldCaptureRequestHeaders('https://api.example.com/data', 'xmlhttprequest')).toBe(true)
    expect(shouldCaptureRequestHeaders('https://example.com/pixel.gif', 'image')).toBe(false)
    expect(shouldCaptureRequestHeaders('https://example.com/video.m3u8', 'other')).toBe(true)
  })
})

describe('DRM 检测', () => {
  it('普通 AES-128 HLS 不算 DRM', () => {
    expect(detectM3u8Drm('#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI="key.bin"')).toBe(false)
  })

  it('SAMPLE-AES HLS 算 DRM', () => {
    expect(detectM3u8Drm('#EXTM3U\n#EXT-X-KEY:METHOD=SAMPLE-AES,URI="skd://key"')).toBe(true)
    expect(detectM3u8Drm('#EXTM3U\n#EXT-X-SESSION-KEY:METHOD=SAMPLE-AES-CTR,URI="skd://key"')).toBe(true)
  })

  it('MPD 的 ContentProtection 算 DRM', () => {
    expect(detectDashDrm('<MPD><Period><AdaptationSet><ContentProtection schemeIdUri="urn:uuid:..." /></AdaptationSet></Period></MPD>')).toBe(true)
    expect(detectDashDrm('<MPD><Period></Period></MPD>')).toBe(false)
  })
})

describe('DASH 候选展示', () => {
  const candidate = {
    url: 'https://cdn.example.com/manifest.mpd',
    filename: 'video.mp4',
    mimeType: 'application/dash+xml',
    source: 'generic',
  }

  it('格式显示 DASH 而不是 MPD', () => {
    expect(candidateExtension(candidate)).toBe('DASH')
  })

  it('标记为自动选择清晰度', () => {
    expect(menuCandidateFlagsLabel(candidate)).toBe('自动')
  })
})

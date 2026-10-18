import { describe, expect, it, vi } from 'vitest'

// `intercept.ts` 在模块作用域直接引用 chrome.* 与 fetch，import 前先铺好桩。
const notificationsCreate = vi.fn()
vi.stubGlobal('chrome', {
  notifications: { create: notificationsCreate },
  runtime: { getURL: (path: string) => `chrome-extension://test/${path}`, lastError: undefined },
  downloads: { cancel: vi.fn(), download: vi.fn() },
  storage: {
    local: {
      get: vi.fn(async () => ({ fileTypes: ['mp4'], downloadInterceptEnabled: true })),
      set: vi.fn(async () => {}),
    },
  },
})

const { handleDownloadIntercept } = await import('./intercept.js')
const { setAuthFailureHandler } = await import('./types.js')

function downloadItem(overrides: Record<string, unknown> = {}) {
  return {
    id: 1,
    url: 'https://example.com/video.mp4',
    finalUrl: 'https://example.com/video.mp4',
    referrer: 'https://example.com/page',
    mime: 'video/mp4',
    fileSize: 1024,
    filename: 'video.mp4',
    ...overrides,
  } as never
}

describe('handleDownloadIntercept 的鉴权失败处理', () => {
  it('桌面 API 返回 401 时触发会话刷新，而不是静默降级', async () => {
    const refresh = vi.fn()
    setAuthFailureHandler(refresh)
    vi.stubGlobal(
      'fetch',
      vi.fn(async (url: string) =>
        String(url).endsWith('/health')
          ? new Response('ok', { status: 200 })
          : new Response('invalid api token', { status: 401 }),
      ),
    )

    await handleDownloadIntercept(downloadItem())

    // 401 说明桌面端在运行但令牌过期——必须重新握手，而不是让浏览器接管。
    expect(refresh).toHaveBeenCalledOnce()
  })

  it('桌面 API 不可达（网络错误）时不触发鉴权刷新', async () => {
    const refresh = vi.fn()
    setAuthFailureHandler(refresh)
    vi.stubGlobal(
      'fetch',
      vi.fn(async () => {
        throw new TypeError('Failed to fetch')
      }),
    )

    await handleDownloadIntercept(downloadItem())

    // 连不上是"桌面端没起"，交给原生消息兜底；刷新会话没有意义。
    expect(refresh).not.toHaveBeenCalled()
  })

  it('成功接管时不触发鉴权刷新', async () => {
    const refresh = vi.fn()
    setAuthFailureHandler(refresh)
    vi.stubGlobal('fetch', vi.fn(async () => new Response('{}', { status: 200 })))

    await handleDownloadIntercept(downloadItem())

    expect(refresh).not.toHaveBeenCalled()
  })
})

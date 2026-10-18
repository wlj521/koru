import { invoke } from '@tauri-apps/api/core'

/**
 * 本地 API 的端口与令牌。
 *
 * `/serve` 需要鉴权，但 `<audio>` / `<video>` 的 `src` 无法自定义请求头，
 * 所以令牌只能拼在查询参数上（服务端对 `?token=` 与 `X-Koru-Token` 都接受）。
 */
interface ApiCredentials {
  port: number
  token: string
}

let cached: ApiCredentials | null = null
/**
 * 在途请求（单飞）。切换播放项时可能有两处几乎同时要 `/serve` 地址，
 * 没有单飞时每次都会各发一次 `api_credentials` IPC，且两次响应到达顺序不定。
 */
let inflight: Promise<ApiCredentials> | null = null

function hasTauriRuntime() {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
}

async function load(): Promise<ApiCredentials> {
  if (cached) return cached
  if (!hasTauriRuntime()) {
    // 纯浏览器预览（pnpm dev 直接打开）：没有后端，给个占位避免抛错
    cached = { port: 17320, token: '' }
    return cached
  }
  if (!inflight) {
    // 先写 cached 再返回本地常量：finally 只负责清空 inflight，
    // 不会把已拿到的凭证丢掉，因此后续调用直接命中 cached 快路径。
    inflight = (async () => {
      const credentials = await invoke<ApiCredentials>('api_credentials')
      cached = credentials
      return credentials
    })().finally(() => {
      // 失败时也清空，让下一次调用能重试
      inflight = null
    })
  }
  return inflight
}

/** 拼出带令牌的 `/serve?path=...` 地址。 */
export async function serveUrlFor(filePath: string): Promise<string> {
  const { port, token } = await load()
  const params = new URLSearchParams({ path: filePath })
  if (token) params.set('token', token)
  return `http://127.0.0.1:${port}/serve?${params.toString()}`
}

/** 仅需要基址时使用（例如不带令牌的健康检查）。 */
export async function apiBaseUrl(): Promise<string> {
  const { port } = await load()
  return `http://127.0.0.1:${port}`
}

/** 供需要自行拼查询参数的地方复用令牌。 */
export async function apiTokenValue(): Promise<string> {
  const { token } = await load()
  return token
}

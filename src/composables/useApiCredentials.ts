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
  cached = await invoke<ApiCredentials>('api_credentials')
  return cached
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

export function isLikelyAudioUrl(url: string) {
  const lower = url.toLowerCase()
  return /\.(m4a|mp3|aac|ogg)(\?|$)/i.test(lower)
    || lower.includes('mime=audio')
    || lower.includes('mime_type=audio')
    || /\/audio[/?&._-]/i.test(url)
    || /[?&]audio=/i.test(url)
    || lower.includes('audioonly')
}

export type PlaybackLimitation = 'mse' | 'drm'

/** HLS 的 SAMPLE-AES 属于 DRM；普通 AES-128 仍由现有下载器支持。 */
export function detectM3u8Drm(text: string) {
  return /#EXT-X-(?:SESSION-)?KEY[^\n]*METHOD=SAMPLE-AES(?:-CTR)?\b/i.test(text)
}

/** MPD 里出现 ContentProtection 即视为受 DRM 保护。 */
export function detectDashDrm(text: string) {
  return /<ContentProtection[\s>]/i.test(text)
}

export function isNonVideoMimeType(mimeType?: string) {
  const lower = String(mimeType || '').toLowerCase()
  if (!lower) return false
  return lower.startsWith('text/')
    || lower.startsWith('image/')
    || lower.startsWith('font/')
    || lower.includes('javascript')
    || lower.includes('json')
    || lower.includes('css')
    || lower.includes('html')
    || lower.includes('xml')
}

export function isLikelyStaticAssetUrl(url: string) {
  return /\.(css|js|json|png|jpe?g|gif|webp|avif|svg|ico|woff2?|ttf|otf)(\?|$)/i.test(url.toLowerCase())
}

export function captureSourceRank(value?: string) {
  switch (value) {
    case 'network': return 4
    case 'player': return 3
    case 'dom': return 2
    default: return 1
  }
}

export function isYoutubeMediaUrl(url: string) {
  // 必须按 hostname 判断：`https://evil.com/?u=googlevideo.com` 用子串匹配
  // 会被误判成 YouTube 媒体流，进而被改写成页面 URL 下载到错误内容。
  try {
    const parsed = new URL(url)
    const host = parsed.hostname.toLowerCase()
    return host === 'googlevideo.com'
      || host.endsWith('.googlevideo.com')
      || (host.endsWith('.youtube.com') && parsed.pathname.startsWith('/videoplayback'))
  } catch {
    return false
  }
}

export function youtubeMediaContainer(url: string, mimeType?: string) {
  const lower = `${url} ${mimeType || ''}`.toLowerCase()
  if (lower.includes('webm')) return 'webm'
  return 'mp4'
}

/**
 * YouTube 媒体 URL 中随每次播放请求变化的参数。去重/音视频配对/菜单比较时
 * 必须剔除，否则同一个流会被当成两条。content 与 service 两侧曾各维护一份
 * （分别删 11 个和 5 个），导致跨侧 key 不一致。
 */
export const YOUTUBE_STABLE_MEDIA_PARAMS = [
  'range', 'rn', 'rbuf', 'alr', 'cpn', 'clen', 'lmt', 'expire', 'sig', 'lsig',
] as const

/** 归一化 YouTube 媒体 URL：去掉易变参数；非 YouTube 流原样返回。 */
export function stableYoutubeMediaUrl(url: string): string {
  if (!isYoutubeMediaUrl(url)) return url
  try {
    const parsed = new URL(url)
    for (const key of YOUTUBE_STABLE_MEDIA_PARAMS) parsed.searchParams.delete(key)
    return parsed.toString()
  } catch {
    return url
  }
}

export function trustedContentSize(value?: number) {
  const parsed = Number(value || 0)
  return Number.isFinite(parsed) && parsed >= 100_000 && parsed <= 200 * 1024 * 1024 * 1024 ? parsed : undefined
}

export function youtubeItagFromUrl(url: string) {
  try {
    return new URL(url).searchParams.get('itag') || ''
  } catch {
    return ''
  }
}

const ITAG_QUALITY_MAP: Record<string, string> = {
  '137': '1080p', '399': '1080p',
  '136': '720p', '398': '720p',
  '135': '480p', '397': '480p',
  '134': '360p', '396': '360p',
  '133': '240p', '395': '240p',
  '160': '144p', '394': '144p',
}

export function youtubeQualityFromItag(itag: string) {
  return ITAG_QUALITY_MAP[itag] || ''
}

// yt-dlp format selector string builder. Shared by content-candidates.ts and
// platforms/youtube-main.ts (identical logic).
export function buildYoutubeFormatSelector(input: { height?: number | string; itag?: number | string }) {
  const height = Number(input.height || 0)
  const itag = String(input.itag || '').trim()
  const bestVideoAtHeight = height > 0 ? `bv*[height<=${height}]` : 'bv*'
  const bestAtHeight = height > 0 ? `b[height<=${height}]` : 'b'
  const bestAudio = 'ba/b'
  if (itag) {
    return `${itag}+${bestAudio}/${itag}/${bestVideoAtHeight}+${bestAudio}/${bestAtHeight}`
  }
  return `${bestVideoAtHeight}+${bestAudio}/${bestAtHeight}`
}

export function sanitizeFilename(value: string) {
  const cleaned = value.trim().replace(/[<>:"/\\|?*]/g, '_')
  return cleaned.length > 0 ? cleaned : 'video.mp4'
}

export function filenameFromPage(prefix: string) {
  const title = document.title
    .replace(/\s*[-_]\s*(哔哩哔哩|bilibili|YouTube|抖音|小红书).*$/i, '')
    .trim()
  return `${sanitizeFilename(title || `${prefix}_${Date.now()}`)}.mp4`
}

export function formatBytes(bytes?: number) {
  if (!bytes || bytes <= 0) return ''
  const units = ['B', 'KB', 'MB', 'GB']
  let value = bytes
  let index = 0
  while (value >= 1024 && index < units.length - 1) {
    value /= 1024
    index += 1
  }
  return `${value >= 10 || index === 0 ? value.toFixed(0) : value.toFixed(1)} ${units[index]}`
}

// 把点分 IPv4 拆成四段数字。域名（非四段点分）返回 null。
function ipv4Octets(host: string): number[] | null {
  const parts = host.split('.')
  if (parts.length !== 4) return null
  const octets: number[] = []
  for (const part of parts) {
    if (!/^\d{1,3}$/.test(part)) return null
    const value = Number(part)
    if (value > 255) return null
    octets.push(value)
  }
  return octets
}

// IPv4 里指向本机 / 内网 / 保留段的地址，返回 true 表示必须拦截。
function isBlockedIpv4(octets: number[]): boolean {
  const [a, b, c] = octets
  if (a === 0 || a === 10 || a === 127) return true            // 0.0.0.0/8（含 0.0.0.0）、10/8、127/8
  if (a === 100 && b >= 64 && b <= 127) return true            // 100.64.0.0/10 CGNAT
  if (a === 169 && b === 254) return true                      // 169.254.0.0/16 link-local
  if (a === 172 && b >= 16 && b <= 31) return true             // 172.16.0.0/12
  if (a === 192 && b === 168) return true                      // 192.168.0.0/16
  if (a === 192 && b === 0 && c === 0) return true             // 192.0.0.0/24
  if (a === 198 && (b === 18 || b === 19)) return true         // 198.18.0.0/15
  return false
}

// 把 URL 归一化后的 IPv6 主机名（已去方括号）展开成 8 个 16 位段。
// 例如 `::ffff:7f00:1` => [0, 0, 0, 0, 0, 0xffff, 0x7f00, 1]。
function ipv6Groups(host: string): number[] | null {
  const halves = host.split('::')
  if (halves.length > 2) return null
  const parse = (part: string): number[] | null => {
    if (!part) return []
    const values: number[] = []
    for (const group of part.split(':')) {
      if (!/^[0-9a-f]{1,4}$/.test(group)) return null
      values.push(parseInt(group, 16))
    }
    return values
  }
  const head = parse(halves[0])
  const tail = halves.length === 2 ? parse(halves[1]) : []
  if (!head || !tail) return null
  if (halves.length === 1) return head.length === 8 ? head : null
  const missing = 8 - head.length - tail.length
  if (missing < 1) return null
  return [...head, ...new Array(missing).fill(0), ...tail]
}

// IPv6 里指向本机 / 内网 / 特殊段的地址，返回 true 表示必须拦截。
function isBlockedIpv6(groups: number[]): boolean {
  if (groups.every((group) => group === 0)) return true                          // 未指定地址 `::`
  if (groups[7] === 1 && groups.every((group, i) => i === 7 || group === 0)) return true  // 环回 `::1`
  // IPv4-mapped `::ffff:a.b.c.d` 和已废弃的 IPv4-compatible `::a.b.c.d`：
  // URL 会把它们压成十六进制段（127.0.0.1 => `::ffff:7f00:1`），
  // 必须还原成点分 IPv4 再判断一次，否则本机地址能借这个形式绕过。
  const mapped = groups[5] === 0xffff && groups.slice(0, 5).every((group) => group === 0)
  const compatible = groups.slice(0, 6).every((group) => group === 0)
  if (mapped || compatible) {
    return isBlockedIpv4([groups[6] >> 8, groups[6] & 0xff, groups[7] >> 8, groups[7] & 0xff])
  }
  if ((groups[0] & 0xfe00) === 0xfc00) return true    // fc00::/7 ULA（含 fd00::）
  if ((groups[0] & 0xffc0) === 0xfe80) return true    // fe80::/10 link-local
  if ((groups[0] & 0xff00) === 0xff00) return true    // ff00::/8 multicast
  return false
}

/**
 * 候选 URL 是否安全（防 SSRF）。
 *
 * 桌面端会用这个 URL 发请求，所以必须挡住指向本机 / 内网的地址：
 * 页面上的 `video.src` 完全由页面控制，指向 `http://127.0.0.1:<port>/...`
 * 就能让桌面端替它访问本地服务。
 *
 * 所有候选入口（平台 detail、DOM 发现的 `<video>`、DOWNLOAD_NOW）都要走这一套，
 * 否则等于留了旁路。
 */
export function isSafeCandidateUrl(url: unknown): boolean {
  if (typeof url !== 'string' || !url) return false
  // YouTube 的 itag-only 候选使用这个合成 scheme，下载前会解析成真实页面 URL，
  // 本身不会触发任何网络请求。
  if (url.startsWith('koru://youtube-format/')) return true
  let parsed: URL
  try {
    parsed = new URL(url, 'https://placeholder.invalid')
  } catch {
    return false
  }
  if (parsed.protocol !== 'http:' && parsed.protocol !== 'https:') return false
  const host = parsed.hostname.toLowerCase().replace(/^\[|\]$/g, '')
  if (host === 'localhost' || host.endsWith('.localhost')) return false
  // IPv6 主机名会被归一化成压缩十六进制形式（`::ffff:7f00:1`、`[fd00::1]`），
  // 不能靠字符串前缀判断，必须展开成 16 位段再分类。
  if (host.includes(':')) {
    const groups = ipv6Groups(host)
    return groups ? !isBlockedIpv6(groups) : false
  }
  const octets = ipv4Octets(host)
  if (!octets) return true
  return !isBlockedIpv4(octets)
}

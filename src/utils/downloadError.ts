export interface DownloadErrorInfo {
  /** 列表和状态角标使用的短标签。 */
  tag: string
  /** 用户首先看到的结论。 */
  title: string
  /** 对原因的解释，不包含大段底层日志。 */
  description: string
  /** 用户可以立即尝试的处理方式。 */
  action: string
  /** 完整原始错误，保留用于排查。 */
  raw: string
}

const ANSI_ESCAPE = /\u001B\[[0-?]*[ -/]*[@-~]/g

function clean(message: string): string {
  return (message || '')
    .replace(ANSI_ESCAPE, '')
    .replace(/\r\n?/g, '\n')
    .trim()
}

function makeError(
  raw: string,
  tag: string,
  title: string,
  description: string,
  action: string,
): DownloadErrorInfo {
  return { tag, title, description, action, raw: raw || '（后端没有提供错误详情）' }
}

function hasAny(text: string, patterns: string[]): boolean {
  return patterns.some(pattern => text.includes(pattern))
}

function httpStatus(raw: string): number | null {
  const match =
    /\bHTTP(?:\s+Error)?\s+[:：]?\s*(\d{3})\b/i.exec(raw)
    ?? /\bHTTP\/[\d.]+\s+(\d{3})\b/i.exec(raw)
    ?? /\bstatus(?:\s+code)?\s*[:：]?\s*(\d{3})\b/i.exec(raw)
  return match ? Number(match[1]) : null
}

function httpError(raw: string, code: number): DownloadErrorInfo {
  if (code === 401) {
    return makeError(
      raw,
      '需要登录',
      '下载请求需要登录',
      '服务器返回 HTTP 401，说明当前请求没有被授权。链接可能已过期，或站点要求登录后才能访问。',
      '先在浏览器打开原页面并登录，再重新获取下载链接。',
    )
  }
  if (code === 403) {
    return makeError(
      raw,
      '访问被拒',
      '站点拒绝了下载请求',
      '服务器返回 HTTP 403。常见原因是下载链接已过期、需要登录/会员权限、地区限制，或站点的防盗链校验没有通过。',
      '回到原视频页面重新获取链接；如果页面需要登录，请先在浏览器完成登录后再试。',
    )
  }
  if (code === 404 || code === 410) {
    return makeError(
      raw,
      '链接失效',
      '下载链接已失效',
      `服务器返回 HTTP ${code}，说明资源不存在或已经过期。`,
      '回到原视频页面重新获取下载地址；如果原页面也打不开，视频可能已被删除。',
    )
  }
  if (code === 407) {
    return makeError(
      raw,
      '代理认证失败',
      '代理要求额外认证',
      '服务器返回 HTTP 407，当前代理需要用户名、密码或其他认证信息。',
      '检查代理设置，或暂时关闭代理后重试。',
    )
  }
  if (code === 412) {
    return makeError(
      raw,
      '校验失败',
      '站点拒绝了请求校验',
      '服务器返回 HTTP 412。站点可能要求额外的登录态、Cookie 或防机器人校验。',
      '在浏览器中打开原页面并完成验证，再重新获取下载链接。',
    )
  }
  if (code === 416) {
    return makeError(
      raw,
      '续传失败',
      '断点续传位置无效',
      '服务器返回 HTTP 416，已有的临时文件与服务器上的资源不一致，无法继续续传。',
      '删除该任务后重新下载，或先清理目标目录中的临时文件。',
    )
  }
  if (code === 429) {
    return makeError(
      raw,
      '请求过频',
      '请求过于频繁',
      '服务器返回 HTTP 429，站点正在限制短时间内的高频请求。',
      '等待几分钟后重试；如果同时下载多个任务，先暂停一部分。',
    )
  }
  if (code >= 500) {
    return makeError(
      raw,
      '站点异常',
      '站点服务器暂时异常',
      `服务器返回 HTTP ${code}，这是站点侧的错误，通常不是本地文件或链接格式的问题。`,
      '稍后重试；如果持续出现，可以切换网络或代理节点后再试。',
    )
  }
  return makeError(
    raw,
    '请求被拒',
    '下载请求被拒绝',
    `服务器返回 HTTP ${code}，当前请求没有被接受。`,
    '重新从原页面获取链接；如果仍然失败，请复制原始错误反馈。',
  )
}

/**
 * 把后端/yt-dlp/ffmpeg 的技术错误翻译成用户能执行的中文提示。
 *
 * 判断顺序很重要：先识别“需要登录”“视频不可用”这类最有行动价值的结论，
 * 再回退到 HTTP、磁盘、网络等通用分类。
 */
export function describeDownloadError(message: string): DownloadErrorInfo {
  const raw = clean(message)
  const text = raw.toLowerCase()
  if (!raw) {
    return makeError(
      raw,
      '下载失败',
      '下载失败',
      '没有收到具体错误信息。',
      '请重试；如果仍然失败，请查看应用日志。',
    )
  }

  if (hasAny(text, [
    'sign in to confirm',
    'not a bot',
    'please sign in',
    'please log in',
    'log in to confirm',
    'login required',
    'requires authentication',
    'cookies-from-browser',
    'use --cookies',
    'age-restricted',
    'age restricted',
    'confirm your age',
    '需要登录',
    '人机验证',
    '年龄验证',
  ])) {
    return makeError(
      raw,
      '需要登录',
      '需要登录或完成验证',
      '站点要求登录、年龄确认或人机验证后才能下载该视频。',
      '先在浏览器中打开原视频并完成登录/验证，再从页面重新发起下载。',
    )
  }

  if (hasAny(text, [
    'this video is unavailable',
    'video unavailable',
    'video is not available',
    'this video is not available',
    'video is private',
    'private video',
    'not made this video available',
    'members-only',
    'join this channel',
    'premium members',
    'channel members',
    'has been removed',
    'video has been removed',
    'removed by the uploader',
    'account associated with this video has been terminated',
    'not available in your country',
    'content is not available',
    '视频不可用',
    '视频已删除',
    '地区限制',
  ])) {
    return makeError(
      raw,
      '视频不可用',
      '这个视频当前无法下载',
      '视频可能已删除、设为私密、仅限会员/地区，或站点暂时不可用。',
      '先在浏览器确认视频能正常播放；需要登录或会员权限时，登录后再试。',
    )
  }

  if (hasAny(text, [
    'unsupported url',
    'unsupported site',
    'requested format is not available',
    'no video formats found',
    'no formats found',
    'no suitable formats',
    'no formats available',
    '格式不可用',
    '不支持的链接',
  ])) {
    return makeError(
      raw,
      '格式不支持',
      '没有可用的下载格式',
      '站点返回的格式列表不可用，或当前链接不是受支持的视频页面。',
      '回到原视频页面重新获取链接，或切换到其他清晰度/格式再试。',
    )
  }

  if (hasAny(text, [
    'no space left',
    'disk full',
    'not enough space',
    'os error 112',
    '磁盘空间不足',
    '空间不足',
  ])) {
    return makeError(
      raw,
      '磁盘不足',
      '保存位置空间不足',
      '下载或合并音视频需要更多磁盘空间。',
      '清理磁盘空间，或在“另存为”中选择空间更大的目录。',
    )
  }

  if (hasAny(text, [
    'access is denied',
    'permission denied',
    'os error 5',
    'os error 32',
    'being used by another process',
    'cannot access the file',
    'read-only file system',
    '拒绝访问',
    '另一个程序正在使用',
    '文件正在被使用',
    '只读文件系统',
  ])) {
    return makeError(
      raw,
      '文件不可写',
      '无法写入保存文件',
      '保存目录没有写入权限，或目标文件正被其他程序占用。',
      '关闭正在播放或扫描该文件的程序，或换一个保存目录后重试。',
    )
  }

  if (
    hasAny(text, ['代理连接失败', 'proxy connect', 'proxy connection', 'proxy error'])
    || /代理返回\s*HTTP\s*5\d\d/i.test(raw)
    || text.includes('直连重试也失败')
  ) {
    return makeError(
      raw,
      '代理失败',
      '代理没有正常工作',
      '请求经过本地代理时失败，可能是代理未启动、端口不对，或当前节点无法访问目标站点。',
      '确认代理客户端正在运行，并检查代理地址；也可以暂时关闭代理直连重试。',
    )
  }

  const code = httpStatus(raw)
  if (code !== null) {
    return httpError(raw, code)
  }

  if (
    hasAny(text, ['ffmpeg failed', 'ffmpeg error', 'ffmpeg exited', 'ffmpeg merge'])
    || hasAny(text, [
      'conversion failed',
      'invalid data found when processing input',
      'could not find codec parameters',
      'error while decoding',
      '媒体处理失败',
      '转码失败',
      '合并失败',
    ])
  ) {
    return makeError(
      raw,
      '媒体处理失败',
      '音视频处理失败',
      '下载数据已经到达，但 FFmpeg 在转码、合并或封装时失败。常见原因是源文件损坏、格式组合不受支持，或临时目录空间不足。',
      '重试一次；如果仍然失败，换一种格式/清晰度，或复制原始错误反馈。',
    )
  }

  if (hasAny(text, ['connection refused', '积极拒绝', '10061'])) {
    return makeError(
      raw,
      '连接被拒',
      '无法连接到下载服务器',
      '目标服务器或本地代理端口没有接受连接。',
      '检查网络和代理是否正常运行；如果代理已关闭，请清理系统代理设置后重试。',
    )
  }

  if (hasAny(text, [
    'getaddrinfo',
    'no such host',
    'name or service not known',
    'dns error',
    'failed to lookup',
    '域名解析',
  ])) {
    return makeError(
      raw,
      'DNS 失败',
      '域名解析失败',
      '无法把下载地址解析成服务器地址，通常是网络、DNS 或代理配置问题。',
      '检查网络连接和 DNS；使用代理时确认代理节点可以正常解析目标域名。',
    )
  }

  if (hasAny(text, ['timed out', 'timeout', '10060', '超时'])) {
    return makeError(
      raw,
      '连接超时',
      '连接服务器超时',
      '请求在规定时间内没有收到响应，可能是网络不稳定、服务器无响应，或被防火墙/安全软件拦截。',
      '检查网络后重试；如果使用代理，尝试切换节点。',
    )
  }

  if (hasAny(text, ['certificate', 'tls', 'ssl', 'unknownissuer', 'handshake', '证书'])) {
    return makeError(
      raw,
      'TLS 失败',
      '安全连接建立失败',
      'HTTPS 证书或 TLS 握手没有通过。常见原因是系统时间不正确、代理进行 HTTPS 解密，或证书链不受信任。',
      '检查系统时间、代理设置和证书；暂时关闭 HTTPS 解密后重试。',
    )
  }

  if (hasAny(text, [
    'connection aborted',
    'connection reset',
    'reset by peer',
    'broken pipe',
    '10054',
    '连接被中断',
    '连接重置',
  ])) {
    return makeError(
      raw,
      '连接中断',
      '下载连接被中断',
      '服务器或代理在传输过程中主动断开了连接。',
      '重试下载；如果经常发生，切换网络或代理节点。',
    )
  }

  if (hasAny(text, ['network is unreachable', 'network unreachable', '网络不可达'])) {
    return makeError(
      raw,
      '网络不可达',
      '当前网络无法访问下载服务器',
      '本机没有可用路由到达目标地址。',
      '检查网络连接；需要代理时确认代理节点可用。',
    )
  }

  if (hasAny(text, ['error sending request', 'network error', '网络请求失败'])) {
    return makeError(
      raw,
      '网络错误',
      '无法连接下载服务器',
      '请求没有成功到达服务器，可能是网络、DNS 或代理问题。',
      '检查网络和代理后重试；如果仍然失败，请复制原始错误反馈。',
    )
  }

  return makeError(
    raw,
    '下载失败',
    '下载失败',
    '未能自动识别具体原因。下面保留了完整的技术信息，避免关键线索丢失。',
    '可以先重试；如果仍然失败，请复制原始错误反馈。',
  )
}

export function downloadErrorTag(message: string): string {
  return describeDownloadError(message).tag
}

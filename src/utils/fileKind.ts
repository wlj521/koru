/**
 * 扩展名 → 文件类型的唯一权威表。
 *
 * 之前这套映射散在 6 处（store 的分类计数、列表行图标、详情面板、新建任务、
 * 确认窗口、设置里的文件类型标签），彼此不一致：`.apk/.iso/.html` 在不同地方
 * 会落进不同分类。新增格式只改这里。
 */

export type FileKind = 'video' | 'audio' | 'archive' | 'document' | 'image' | 'program' | 'file'

const EXTENSION_GROUPS: Record<Exclude<FileKind, 'file'>, readonly string[]> = {
  video: [
    'mp4', 'mkv', 'avi', 'mov', 'wmv', 'flv', 'webm', 'ts', 'm4v', 'm3u8',
    'mpg', 'mpeg', 'mpe', '3gp', 'asf', 'ogv', 'qt', 'rm', 'rmvb',
  ],
  audio: ['mp3', 'wav', 'flac', 'aac', 'ogg', 'm4a', 'wma', 'aif', 'mpa', 'ra'],
  archive: ['zip', 'rar', '7z', 'tar', 'gz', 'bz2', 'xz', 'iso', 'img', 'ace', 'arj', 'sit', 'sitx', 'z'],
  document: ['pdf', 'doc', 'docx', 'xls', 'xlsx', 'ppt', 'pptx', 'txt', 'md', 'html', 'htm', 'csv', 'epub'],
  image: ['jpg', 'jpeg', 'png', 'gif', 'svg', 'webp', 'bmp', 'ico', 'tif', 'tiff'],
  program: ['exe', 'msi', 'msu', 'apk', 'bin', 'dmg', 'deb', 'rpm'],
}

const KIND_BY_EXTENSION = new Map<string, FileKind>()
for (const [kind, extensions] of Object.entries(EXTENSION_GROUPS)) {
  for (const extension of extensions) KIND_BY_EXTENSION.set(extension, kind as FileKind)
}

/** 分类树使用的 key（music 对应 audio）。 */
const FILTER_KEY_BY_KIND: Record<FileKind, string> = {
  video: 'video',
  audio: 'music',
  archive: 'archive',
  document: 'document',
  image: 'image',
  program: 'program',
  file: 'file',
}

export function extensionOf(filename: string): string {
  return filename.split('.').pop()?.toLowerCase() || ''
}

export function fileKindOf(filename: string): FileKind {
  return KIND_BY_EXTENSION.get(extensionOf(filename)) ?? 'file'
}

/** 分类树/筛选器使用的 key（audio → music）。 */
export function taskKindOf(filename: string): string {
  return FILTER_KEY_BY_KIND[fileKindOf(filename)]
}

export function isAudioFilename(filename: string): boolean {
  return fileKindOf(filename) === 'audio'
}

export function isVideoFilename(filename: string): boolean {
  return fileKindOf(filename) === 'video'
}

/** 新建任务/确认窗口自动归类时使用的中文分类名（与分类树保持一致）。 */
export function categoryOfFile(filename: string, mimeType?: string | null): string {
  const mime = (mimeType || '').toLowerCase()
  // MIME 比扩展名更可信（扩展名缺失/错误的直链），先看 MIME。
  if (mime.startsWith('video/')) return '视频'
  if (mime.startsWith('audio/')) return '音乐'
  const kind = fileKindOf(filename)
  if (kind === 'video') return '视频'
  if (kind === 'audio') return '音乐'
  if (kind === 'archive') return '压缩文件'
  if (kind === 'program') return '程序'
  if (kind === 'document') return '文档'
  return '常规'
}

/** 文件选择对话框的过滤器列表（播放器「添加文件」用）。 */
export const VIDEO_EXTENSIONS = EXTENSION_GROUPS.video

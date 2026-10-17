/**
 * 文件大小格式化。
 *
 * 之前 7 个组件各写了一份，彼此在「小数位数」和「空值文案」上悄悄分了三种变体
 * （`>=100 ? 0 : 2`、`>=10 ? 0 : 1`、固定 2 位）。这里保留差异但收敛成同一实现。
 */
export interface FormatSizeOptions {
  /** 数值无效或 <= 0 时返回什么。 */
  empty?: string
  /** 小数位数策略。 */
  precision?: 'compact' | 'fixed2'
}

export function formatSize(bytes: number | null | undefined, options: FormatSizeOptions = {}): string {
  const { empty = '—', precision = 'compact' } = options
  if (!bytes || bytes <= 0) return empty

  const units = ['B', 'KB', 'MB', 'GB', 'TB']
  let size = bytes
  let unitIndex = 0
  while (size >= 1024 && unitIndex < units.length - 1) {
    size /= 1024
    unitIndex += 1
  }

  if (precision === 'fixed2') {
    return `${size.toFixed(unitIndex === 0 ? 0 : 2)} ${units[unitIndex]}`
  }
  // compact：大数值不留小数，避免「1023.46 MB」这种噪声
  const digits = size >= 100 || unitIndex === 0 ? 0 : 2
  return `${size.toFixed(digits)} ${units[unitIndex]}`
}

/** 时长（秒）→ `m:ss` / `h:mm:ss`。 */
export function formatTime(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds < 0) return '0:00'
  const total = Math.floor(seconds)
  const h = Math.floor(total / 3600)
  const m = Math.floor((total % 3600) / 60)
  const s = total % 60
  if (h > 0) return `${h}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`
  return `${m}:${String(s).padStart(2, '0')}`
}

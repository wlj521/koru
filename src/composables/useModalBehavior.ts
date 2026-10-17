import { onBeforeUnmount, onMounted } from 'vue'

/**
 * 模态层的键盘行为：Esc 关闭 + Tab 焦点陷阱 + 打开时聚焦、关闭时还原焦点。
 *
 * 只加行为，不碰模板结构：这些对话框各自的 Teleport / overlay / CSS 都有专属样式，
 * 统一改写成 BaseDialog 的风险远大于收益。
 */

/** 常见原生可交互元素 + 显式 tabindex；`tabindex="-1"` 是程序性焦点，不参与 Tab 循环。 */
const FOCUSABLE_SELECTOR = [
  'a[href]',
  'button:not([disabled])',
  'input:not([disabled]):not([type="hidden"])',
  'select:not([disabled])',
  'textarea:not([disabled])',
  '[tabindex]:not([tabindex="-1"])',
].join(',')

/** 容器内当前可见的可聚焦元素。 */
export function focusableWithin(root: HTMLElement | null): HTMLElement[] {
  if (!root) return []
  return Array.from(root.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR))
    .filter(el => el.getClientRects().length > 0)
}

/**
 * Tab 在 `[0, total)` 内循环时的下一格；返回 -1 表示没有可聚焦元素，调用方应保持焦点不动。
 *
 * 单独导出以便脱离 DOM 做边界测试。
 */
export function nextFocusIndex(current: number, total: number, shift: boolean): number {
  if (total <= 0) return -1
  if (current < 0) return shift ? total - 1 : 0
  return shift ? (current - 1 + total) % total : (current + 1) % total
}

export interface ModalBehaviorOptions {
  /**
   * 当前焦点陷阱的范围。对话框若有嵌套层，返回"最顶层"的容器即可，
   * 这样 Tab 会跟着嵌套层走，而不需要反复挂载/卸载监听。
   */
  container: () => HTMLElement | null
  /** Esc 按下时调用。有嵌套层时由调用方决定先关哪一层。 */
  onEscape: () => void
  /** 打开时的聚焦目标；缺省优先 `[autofocus]`，否则容器内第一个可聚焦元素。 */
  initialFocus?: () => HTMLElement | null
}

export function useModalBehavior(options: ModalBehaviorOptions): void {
  let restoredFocus: HTMLElement | null = null

  function onKeydown(event: KeyboardEvent) {
    const root = options.container()
    if (!root) return

    if (event.key === 'Escape') {
      event.preventDefault()
      event.stopPropagation()
      options.onEscape()
      return
    }
    if (event.key !== 'Tab') return

    const items = focusableWithin(root)
    if (items.length === 0) {
      // 没有可聚焦元素时不要让焦点跑到遮罩后面
      event.preventDefault()
      return
    }
    const next = nextFocusIndex(items.indexOf(document.activeElement as HTMLElement), items.length, event.shiftKey)
    event.preventDefault()
    items[next].focus()
  }

  onMounted(() => {
    const active = document.activeElement as HTMLElement | null
    // 只记录"打开对话框之前"的焦点，避免把对话框内部的元素当成还原目标
    if (active && active !== document.body && !options.container()?.contains(active)) {
      restoredFocus = active
    }

    const root = options.container()
    const target = options.initialFocus?.()
      ?? root?.querySelector<HTMLElement>('[autofocus]')
      ?? focusableWithin(root)[0]
      ?? null
    target?.focus()

    // 捕获阶段：优先于组件自己的 keydown，保证 Esc 不会被内部控件吞掉
    document.addEventListener('keydown', onKeydown, true)
  })

  onBeforeUnmount(() => {
    document.removeEventListener('keydown', onKeydown, true)
    if (restoredFocus && document.contains(restoredFocus)) restoredFocus.focus()
    restoredFocus = null
  })
}

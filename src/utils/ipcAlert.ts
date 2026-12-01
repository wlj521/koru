/**
 * 统一的 IPC 失败上报。
 *
 * 之前多处 `invoke` 没有 catch（工具栏按钮、设置页初始化、右键播放），失败时
 * 只在控制台留一条 unhandled rejection，用户看到的是"点了没反应"。
 * 这里统一发一个 `koru-toast` 事件，由 App.vue 渲染成一条 5 秒的提示。
 */
export interface IpcToastDetail {
  action: string
  message: string
  kind?: 'error' | 'info'
}

export function reportIpcError(action: string, error: unknown) {
  const message = error instanceof Error ? error.message : String(error)
  console.error(`[koru] ${action}失败:`, error)
  window.dispatchEvent(
    new CustomEvent<IpcToastDetail>('koru-toast', { detail: { action, message } }),
  )
}

export function notifyInfo(message: string) {
  window.dispatchEvent(
    new CustomEvent<IpcToastDetail>('koru-toast', {
      detail: { action: '', message, kind: 'info' },
    }),
  )
}

export function notifyImportResult(imported: number, skipped: number) {
  if (imported > 0) {
    notifyInfo(skipped > 0 ? `已导入 ${imported} 个视频，跳过 ${skipped} 个` : `已导入 ${imported} 个视频`)
  } else if (skipped > 0) {
    notifyInfo(`没有导入视频，跳过 ${skipped} 个`)
  }
}

/** 包一层：用于模板里直接绑定的异步动作。 */
export async function runIpcAction(action: string, run: () => Promise<unknown>) {
  try {
    return await run()
  } catch (error) {
    reportIpcError(action, error)
    return undefined
  }
}

import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'

const invoke = vi.fn()
vi.mock('@tauri-apps/api/core', () => ({ invoke }))
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn(async () => () => {}) }))

const { useDownloadStore } = await import('./download')

function task(id: number, filename = `file-${id}.mp4`) {
  return {
    id,
    url: `https://example.com/${id}`,
    filename,
    save_path: `C:/tmp/${filename}`,
    total_size: 100,
    downloaded_size: 100,
    status: 'completed' as const,
    segments: 1,
    mime_type: 'video/mp4',
    platform: null,
    created_at: '2026-01-01T00:00:00Z',
    completed_at: '2026-01-01T00:00:01Z',
    error_message: null,
  }
}

describe('批量删除', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    invoke.mockReset()
    // 预览模式会跳过 IPC，这里需要真实调用路径。
    vi.stubGlobal('window', { __TAURI_INTERNALS__: {} })
  })

  it('一次 IPC 删除全部任务，而不是逐条调用', async () => {
    const store = useDownloadStore()
    store.tasks = [task(1), task(2), task(3)]
    invoke.mockResolvedValueOnce([])

    await store.deleteTasks([1, 2, 3], true)

    // 关键：只有一次 invoke，且是批量命令
    expect(invoke).toHaveBeenCalledTimes(1)
    expect(invoke).toHaveBeenCalledWith('delete_tasks', {
      taskIds: [1, 2, 3],
      deleteFiles: true,
    })
  })

  it('后端报告失败的任务保留在列表里', async () => {
    const store = useDownloadStore()
    store.tasks = [task(1), task(2), task(3)]
    // 任务 2 的文件被占用，后端拒绝删除
    invoke.mockResolvedValueOnce([2])

    await store.deleteTasks([1, 2, 3], true)

    expect(store.tasks.map(t => t.id)).toEqual([2])
  })

  it('全部成功时清空列表', async () => {
    const store = useDownloadStore()
    store.tasks = [task(1), task(2)]
    invoke.mockResolvedValueOnce([])

    await store.deleteTasks([1, 2], false)

    expect(store.tasks).toEqual([])
  })
})

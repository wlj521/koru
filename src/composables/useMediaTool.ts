import { ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import type { TaskRow } from '../stores/download'

export type MediaMode = 'convert' | 'extract_audio'

export interface MediaJob {
  id: string
  mode: MediaMode
  filename: string
  progress: number
  status: 'processing' | 'completed' | 'failed'
  error?: string
}

interface ProgressPayload { jobId: string; progress: number }
interface DonePayload { jobId: string; ok: boolean; cancelled: boolean; error: string | null; taskId: number | null }

// 模块级单例状态：整个主窗口共享同一份任务列表
const jobs = ref<MediaJob[]>([])
let listenersReady = false

function hasTauriRuntime() {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
}

function genId(): string {
  const c = (typeof crypto !== 'undefined' ? crypto : undefined) as Crypto | undefined
  return c?.randomUUID ? c.randomUUID() : `job-${Date.now()}-${Math.floor(Math.random() * 1e6)}`
}

function removeJob(id: string) {
  jobs.value = jobs.value.filter(j => j.id !== id)
}

async function ensureListeners() {
  if (listenersReady || !hasTauriRuntime()) return

  try {
    await listen<ProgressPayload>('media-tool-progress', event => {
      const job = jobs.value.find(j => j.id === event.payload.jobId)
      if (job) job.progress = Math.round(event.payload.progress)
    })

    await listen<DonePayload>('media-tool-done', event => {
      const { jobId, ok, cancelled, error } = event.payload
      const job = jobs.value.find(j => j.id === jobId)
      if (!job) return

      if (cancelled) {
        removeJob(jobId)
      } else if (ok) {
        job.status = 'completed'
        job.progress = 100
        // 成功后短暂展示再自动消失
        setTimeout(() => removeJob(jobId), 4000)
      } else {
        job.status = 'failed'
        job.error = error || '处理失败'
      }
    })

    // 只有两个监听都注册成功才算就绪。
    // 原来把 listenersReady = true 写在 await 之前，任一 listen 抛错后就永久为 true，
    // 后续再也不会重试注册。
    listenersReady = true
  } catch (error) {
    console.warn('[media-tool] 监听注册失败，下次调用会重试', error)
  }
}

export function useMediaTool() {
  void ensureListeners()

  async function startTranscode(task: TaskRow, mode: MediaMode) {
    if (!hasTauriRuntime()) return
    const id = genId()
    jobs.value.push({ id, mode, filename: task.filename, progress: 0, status: 'processing' })
    try {
      await invoke('run_task_transcode', { taskId: task.id, mode, jobId: id })
    } catch (error) {
      const job = jobs.value.find(j => j.id === id)
      if (job) {
        job.status = 'failed'
        job.error = String(error)
      }
    }
  }

  async function cancelJob(id: string) {
    // 乐观移除，后端收到取消后杀掉 ffmpeg
    removeJob(id)
    if (!hasTauriRuntime()) return
    try {
      await invoke('cancel_task_transcode', { jobId: id })
    } catch {
      // 取消失败无需打扰用户
    }
  }

  function dismissJob(id: string) {
    removeJob(id)
  }

  return { jobs, startTranscode, cancelJob, dismissJob }
}

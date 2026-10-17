import { defineStore } from 'pinia'
import { computed, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

/** 任务状态。Rust 侧 `TaskStatus` 用 `#[serde(rename_all = "lowercase")]` 序列化。 */
export type TaskStatus = 'pending' | 'downloading' | 'paused' | 'completed' | 'failed'

export interface TaskRow {
  id: number
  url: string
  filename: string
  save_path: string
  total_size: number
  downloaded_size: number
  status: TaskStatus
  segments: number
  mime_type: string | null
  platform: string | null
  created_at: string
  completed_at: string | null
  error_message: string | null
  /** YouTube: 视频流总字节 */
  video_total?: number
  /** YouTube: 视频流已下载字节 */
  video_downloaded?: number
  /** YouTube: 音频流总字节 */
  audio_total?: number
  /** YouTube: 音频流已下载字节 */
  audio_downloaded?: number
  /** YouTube: 合并阶段 ("waiting" / "merging" / "done") */
  merge_phase?: string
  subtitle_urls?: string | null
  subtitle_langs?: string | null
  /** HLS VOD 总分片数 */
  hls_total_segments?: number
  /** HLS 已完成分片数 */
  hls_completed_segments?: number
  /** HLS VOD 总时长（秒） */
  hls_total_duration?: number
  /** HLS 已完成时长（秒） */
  hls_finished_duration?: number
}

const DEMO_TASKS: TaskRow[] = [
  { id: 1, url: 'https://example.com/doc4k.mp4', filename: '2026 年度纪录片_4K 超清版.mp4', save_path: 'D:\\Downloads', total_size: 2_576_980_377, downloaded_size: 1_881_196_675, status: 'downloading', segments: 4, mime_type: 'video/mp4', platform: 'youtube', created_at: '2026-05-19T10:00:00Z', completed_at: null, error_message: null },
  { id: 2, url: 'https://example.com/podcast127.mp3', filename: '播客_第127期_人工智能与未来.mp3', save_path: 'D:\\Downloads\\Audio', total_size: 163_577_856, downloaded_size: 73_610_035, status: 'downloading', segments: 2, mime_type: 'audio/mpeg', platform: 'bilibili', created_at: '2026-05-19T09:45:00Z', completed_at: null, error_message: null },
  { id: 3, url: 'https://example.com/vue3-ch3.mkv', filename: 'B 站教程_Vue3 从入门到精通_第 3 章.mkv', save_path: 'D:\\Downloads\\Video', total_size: 933_232_640, downloaded_size: 933_232_640, status: 'completed', segments: 6, mime_type: 'video/x-matroska', platform: 'bilibili', created_at: '2026-05-18T14:00:00Z', completed_at: '2026-05-18T14:45:00Z', error_message: null },
  { id: 4, url: 'https://example.com/assets.zip', filename: 'project-assets-v2.1.0.zip', save_path: 'D:\\Downloads\\Archives', total_size: 5_046_325_248, downloaded_size: 605_559_030, status: 'downloading', segments: 8, mime_type: 'application/zip', platform: 'generic', created_at: '2026-05-19T08:30:00Z', completed_at: null, error_message: null },
  { id: 5, url: 'https://example.com/design-spec-v3.pdf', filename: '产品设计规范_v3.pdf', save_path: 'D:\\Downloads\\Docs', total_size: 12_582_912, downloaded_size: 12_582_912, status: 'completed', segments: 1, mime_type: 'application/pdf', platform: 'generic', created_at: '2026-05-17T16:00:00Z', completed_at: '2026-05-17T16:00:12Z', error_message: null },
  { id: 6, url: 'https://example.com/ui-mockup.png', filename: 'UI 设计稿_首页_桌面端.png', save_path: 'D:\\Downloads\\Images', total_size: 3_355_443, downloaded_size: 2_248_147, status: 'paused', segments: 1, mime_type: 'image/png', platform: 'xiaohongshu', created_at: '2026-05-16T11:00:00Z', completed_at: null, error_message: null },
]

function hasTauriRuntime() {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
}

function normalizeStatus(status: TaskStatus): TaskStatus {
  return status
}

const AUDIO_EXTENSIONS = new Set(['mp3', 'aac', 'wav', 'flac', 'ogg', 'm4a', 'wma'])
const VIDEO_EXTENSIONS = new Set(['mp4', 'mkv', 'avi', 'mov', 'wmv', 'flv', 'webm', 'ts', 'm4v'])

function filenameExtension(filename: string) {
  return filename.split('.').pop()?.toLowerCase() || ''
}

export function isAudioFilename(filename: string) {
  return AUDIO_EXTENSIONS.has(filenameExtension(filename))
}

export function isVideoFilename(filename: string) {
  return VIDEO_EXTENSIONS.has(filenameExtension(filename))
}

function taskKind(task: TaskRow) {
  const ext = task.filename.split('.').pop()?.toLowerCase() || ''
  if (['zip', 'rar', '7z', 'tar', 'gz'].includes(ext)) return 'archive'
  if (['pdf', 'doc', 'docx', 'xls', 'xlsx', 'ppt', 'pptx', 'txt', 'md'].includes(ext)) return 'document'
  if (['mp3', 'wav', 'flac', 'aac', 'ogg', 'm4a'].includes(ext)) return 'music'
  if (['exe', 'msi', 'dmg', 'deb', 'rpm'].includes(ext)) return 'program'
  if (['mp4', 'mkv', 'avi', 'mov', 'wmv', 'flv', 'webm', 'm3u8'].includes(ext)) return 'video'
  if (['jpg', 'jpeg', 'png', 'gif', 'svg', 'webp', 'bmp'].includes(ext)) return 'image'
  return 'file'
}

function matchesFilter(task: TaskRow, activeFilter: string) {
  const status = normalizeStatus(task.status)
  if (activeFilter === 'all') return true
  if (activeFilter === 'unfinished') return status !== 'completed'
  if (activeFilter === 'queue') return ['pending', 'paused'].includes(status)
  if (activeFilter === 'site') return task.platform !== null && task.platform !== 'generic'
  if (['archive', 'document', 'music', 'program', 'video', 'image'].includes(activeFilter)) {
    return taskKind(task) === activeFilter
  }
  return status === activeFilter
}

function resolveTaskFilePath(task: TaskRow): string {
  const filePath = task.save_path.endsWith(task.filename)
    || task.save_path.endsWith(task.filename.toLowerCase())
    || task.save_path.includes(task.filename)
      ? task.save_path
      : task.save_path + '\\' + task.filename
  return filePath
}

function createLocalTask(url: string, filename: string, savePath: string, platform?: string): TaskRow {
  const now = new Date().toISOString()
  const maxId = Math.max(0, ...DEMO_TASKS.map(task => task.id))
  return {
    id: Date.now() + maxId,
    url,
    filename,
    save_path: savePath,
    total_size: 0,
    downloaded_size: 0,
    status: 'pending',
    segments: 1,
    mime_type: null,
    platform: platform || 'generic',
    created_at: now,
    completed_at: null,
    error_message: null,
  }
}

/** 浅比较两个任务快照。TaskRow 的字段都是标量，逐字段比较足够。 */
function sameTask(a: TaskRow, b: TaskRow): boolean {
  const keys = Object.keys(a) as Array<keyof TaskRow>
  return keys.length === Object.keys(b).length && keys.every(key => a[key] === b[key])
}

/**
 * 复用上一次数组里"内容没变"的行对象。
 *
 * 主列表每 15 秒轮询一次 `list_tasks`。原先每次整体替换数组，所有行的 props 身份
 * 都变，Vue 必须 patch 每一行（每行还要重算 fileKind）；任务没变化时也会连带让
 * countByFilter 的缓存失效、分类树重新全表扫描。复用未变对象后，未变行直接跳过。
 */
function mergeTasks(previous: TaskRow[], next: TaskRow[]): TaskRow[] {
  if (previous.length !== next.length) return next
  let changed = false
  const merged = next.map((task, index) => {
    const old = previous[index]
    // 同一位置 id 相同 + 内容相同 => 复用旧对象
    if (old && old.id === task.id && sameTask(old, task)) return old
    changed = true
    return task
  })
  return changed ? merged : previous
}

export const useDownloadStore = defineStore('download', () => {
  const tasks = ref<TaskRow[]>([])
  const filter = ref('all')
  const selectedTaskId = ref<number | null>(null)
  const isPreviewMode = ref(!hasTauriRuntime())
  let refreshTimer: number | null = null
  let unlisten: (() => void) | null = null
  /** 每次 loadTasks 递增，用于丢弃过期的响应。 */
  let loadSeq = 0
  /** stopAutoRefresh 时置位，避免在途的 listen() 解析后漏掉解绑。 */
  let disposed = false
  /** countByFilter 的结果按任务数组版本缓存：数组没变就不重复全表扫描。 */
  const filterCountCache = new WeakMap<TaskRow[], Map<string, number>>()

  const filteredTasks = computed(() => {
    return tasks.value.filter(task => matchesFilter(task, filter.value))
  })

  const selectedTask = computed(() => {
    return tasks.value.find(task => task.id === selectedTaskId.value) || null
  })

  const stats = computed(() => {
    const downloading = tasks.value.filter(task => normalizeStatus(task.status) === 'downloading').length
    return { downloading }
  })

  async function loadTasks() {
    if (!hasTauriRuntime()) {
      isPreviewMode.value = true
      if (tasks.value.length === 0) tasks.value = DEMO_TASKS.map(task => ({ ...task }))
      if (!selectedTaskId.value && tasks.value.length > 0) selectedTaskId.value = tasks.value[0].id
      return
    }

    // 轮询与 tasks-changed 事件会并发触发本函数。没有序号时，先发出的慢响应
    // 可能晚于后发出的快响应落地，把新状态覆盖成旧快照（进度条倒退）。
    const seq = ++loadSeq
    isPreviewMode.value = false
    const next = await invoke<TaskRow[]>('list_tasks')
    if (seq !== loadSeq) return
    tasks.value = mergeTasks(tasks.value, next)
    if (selectedTaskId.value && !tasks.value.some(task => task.id === selectedTaskId.value)) {
      selectedTaskId.value = null
    }
  }

  async function addTask(url: string, filename: string, savePath: string, platform?: string, startImmediately = true) {
    if (isPreviewMode.value || !hasTauriRuntime()) {
      const task = createLocalTask(url, filename, savePath, platform)
      if (startImmediately) task.status = 'downloading'
      tasks.value = [task, ...tasks.value]
      selectedTaskId.value = task.id
      return task.id
    }

    const id = await invoke<number>('create_task', { url, filename, savePath, platform, startImmediately })
    await loadTasks()
    selectedTaskId.value = id
    return id
  }

  async function deleteTask(taskId: number, deleteFiles = false) {
    if (!isPreviewMode.value && hasTauriRuntime()) {
      await invoke('delete_task', { taskId, deleteFiles })
    }

    tasks.value = tasks.value.filter(task => task.id !== taskId)
    if (selectedTaskId.value === taskId) {
      selectedTaskId.value = filteredTasks.value[0]?.id ?? tasks.value[0]?.id ?? null
    }
  }

  async function pauseTask(taskId: number) {
    if (!isPreviewMode.value && hasTauriRuntime()) {
      await invoke('pause_task', { taskId })
      await loadTasks()
      return
    }
    const task = tasks.value.find(item => item.id === taskId)
    if (task) task.status = 'paused'
  }

  async function resumeTask(taskId: number) {
    if (!isPreviewMode.value && hasTauriRuntime()) {
      await invoke('resume_task', { taskId })
      await loadTasks()
      return
    }
    const task = tasks.value.find(item => item.id === taskId)
    if (task) task.status = 'downloading'
  }

  async function restartTask(taskId: number) {
    if (!isPreviewMode.value && hasTauriRuntime()) {
      await invoke('restart_task', { taskId })
      await loadTasks()
      return
    }
    const task = tasks.value.find(item => item.id === taskId)
    if (task) {
      task.downloaded_size = 0
      task.completed_at = null
      task.error_message = null
      task.status = 'downloading'
    }
  }

  async function pauseAllTasks() {
    if (!isPreviewMode.value && hasTauriRuntime()) {
      await invoke('pause_all')
      await loadTasks()
      return
    }
    tasks.value.forEach(task => {
      if (normalizeStatus(task.status) === 'downloading') task.status = 'paused'
    })
  }

  async function openTaskFile(taskId: number) {
    if (!isPreviewMode.value && hasTauriRuntime()) {
      await invoke('open_task_file', { taskId })
    }
  }

  async function revealTaskFile(taskId: number) {
    if (!isPreviewMode.value && hasTauriRuntime()) {
      await invoke('reveal_task_file', { taskId })
    }
  }

  async function openPlayerWindow(taskId: number) {
    if (isPreviewMode.value || !hasTauriRuntime()) return
    const task = tasks.value.find((t: any) => t.id === taskId)
    if (!task) return
    const filePath = resolveTaskFilePath(task)
    await invoke('open_player_window', { filePath })
  }

  async function openVideoPlayerWindow(taskId: number) {
    if (isPreviewMode.value || !hasTauriRuntime()) return
    const task = tasks.value.find((t: any) => t.id === taskId)
    if (!task) return
    const filePath = resolveTaskFilePath(task)
    await invoke('open_video_player', { filePath })
  }

  async function deleteSelectedTask(deleteFiles = false) {
    if (!selectedTaskId.value) return
    await deleteTask(selectedTaskId.value, deleteFiles)
  }

  async function pauseSelectedTask() {
    if (!selectedTaskId.value) return
    await pauseTask(selectedTaskId.value)
  }

  async function resumeSelectedTask() {
    if (!selectedTaskId.value) return
    await resumeTask(selectedTaskId.value)
  }

  async function startAutoRefresh() {
    if (refreshTimer !== null || !hasTauriRuntime()) return
    disposed = false
    // 事件是主路径（任务状态变化时后端会推 tasks-changed），这里只是兜底：
    // 从 5 秒放宽到 15 秒，避免「事件 + 轮询」两条路径重复拉整表。
    refreshTimer = window.setInterval(() => {
      void loadTasks()
    }, 15000)
    // Primary: listen for backend events
    if (!unlisten) {
      const stop = await listen('tasks-changed', () => {
        void loadTasks()
      })
      // await 期间可能已经 stopAutoRefresh；此时不能再挂上去，否则永久泄漏
      if (disposed) {
        stop()
      } else {
        unlisten = stop
      }
    }
  }

  function stopAutoRefresh() {
    disposed = true
    if (refreshTimer !== null) {
      window.clearInterval(refreshTimer)
      refreshTimer = null
    }
    if (unlisten) {
      unlisten()
      unlisten = null
    }
  }

  function setFilter(nextFilter: string) {
    filter.value = nextFilter
    if (selectedTask.value && filteredTasks.value.some(task => task.id === selectedTask.value?.id)) return
    selectedTaskId.value = filteredTasks.value[0]?.id ?? null
  }

  function selectTask(taskId: number) {
    selectedTaskId.value = taskId
  }

  function countByFilter(nextFilter: string) {
    const source = tasks.value
    let cache = filterCountCache.get(source)
    if (!cache) {
      cache = new Map()
      filterCountCache.set(source, cache)
    }
    const cached = cache.get(nextFilter)
    if (cached !== undefined) return cached
    const count = source.filter(task => matchesFilter(task, nextFilter)).length
    cache.set(nextFilter, count)
    return count
  }

  return {
    tasks,
    filter,
    selectedTaskId,
    selectedTask,
    filteredTasks,
    stats,
    isPreviewMode,
    loadTasks,
    addTask,
    deleteTask,
    deleteSelectedTask,
    pauseTask,
    resumeTask,
    restartTask,
    pauseAllTasks,
    pauseSelectedTask,
    resumeSelectedTask,
    openTaskFile,
    revealTaskFile,
    openPlayerWindow,
    openVideoPlayerWindow,
    startAutoRefresh,
    stopAutoRefresh,
    setFilter,
    selectTask,
    countByFilter,
  }
})

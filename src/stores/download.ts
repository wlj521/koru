import { defineStore } from 'pinia'
import { ref, computed } from 'vue'
import { invoke } from '@tauri-apps/api/core'

export interface TaskRow {
  id: number; url: string; filename: string; save_path: string;
  total_size: number; downloaded_size: number;
  status: string; segments: number;
  mime_type: string | null; platform: string | null;
  created_at: string; completed_at: string | null; error_message: string | null;
}

const DEMO_TASKS: TaskRow[] = [
  { id: 1, url: 'https://example.com/doc4k.mp4', filename: '2026 年度纪录片_4K 超清版.mp4', save_path: '', total_size: 2_576_980_377, downloaded_size: 1_881_196_675, status: 'downloading', segments: 4, mime_type: 'video/mp4', platform: 'youtube', created_at: '2026-05-19T10:00:00Z', completed_at: null, error_message: null },
  { id: 2, url: 'https://example.com/podcast127.mp3', filename: '播客_第127期_人工智能与未来.mp3', save_path: '', total_size: 163_577_856, downloaded_size: 73_610_035, status: 'downloading', segments: 2, mime_type: 'audio/mpeg', platform: 'bilibili', created_at: '2026-05-19T09:45:00Z', completed_at: null, error_message: null },
  { id: 3, url: 'https://example.com/vue3-ch3.mkv', filename: 'B 站教程_Vue3 从入门到精通_第 3 章.mkv', save_path: '', total_size: 933_232_640, downloaded_size: 933_232_640, status: 'completed', segments: 6, mime_type: 'video/x-matroska', platform: 'bilibili', created_at: '2026-05-18T14:00:00Z', completed_at: '2026-05-18T14:45:00Z', error_message: null },
  { id: 4, url: 'https://example.com/assets.zip', filename: 'project-assets-v2.1.0.zip', save_path: '', total_size: 5_046_325_248, downloaded_size: 605_559_030, status: 'downloading', segments: 8, mime_type: 'application/zip', platform: 'generic', created_at: '2026-05-19T08:30:00Z', completed_at: null, error_message: null },
  { id: 5, url: 'https://example.com/design-spec-v3.pdf', filename: '产品设计规范_v3.pdf', save_path: '', total_size: 12_582_912, downloaded_size: 12_582_912, status: 'completed', segments: 1, mime_type: 'application/pdf', platform: 'generic', created_at: '2026-05-17T16:00:00Z', completed_at: '2026-05-17T16:00:12Z', error_message: null },
  { id: 6, url: 'https://example.com/ui-mockup.png', filename: 'UI 设计稿_首页_桌面端.png', save_path: '', total_size: 3_355_443, downloaded_size: 2_248_147, status: 'paused', segments: 1, mime_type: 'image/png', platform: 'xiaohongshu', created_at: '2026-05-16T11:00:00Z', completed_at: null, error_message: null },
]

export const useDownloadStore = defineStore('download', () => {
  const tasks = ref<TaskRow[]>([])
  const filter = ref('all')

  const filteredTasks = computed(() => {
    if (filter.value === 'all') return tasks.value
    return tasks.value.filter(t => t.status.toLowerCase() === filter.value)
  })

  async function loadTasks() {
    try {
      tasks.value = await invoke<TaskRow[]>('list_tasks')
    } catch {
      // 开发模式下使用演示数据
    }
    if (tasks.value.length === 0) {
      tasks.value = DEMO_TASKS
    }
  }

  async function addTask(url: string, filename: string, savePath: string, platform?: string) {
    const id = await invoke<number>('create_task', { url, filename, savePath, platform })
    await loadTasks()
    return id
  }

  async function deleteTask(taskId: number) {
    await invoke('delete_task', { taskId })
    tasks.value = tasks.value.filter(t => t.id !== taskId)
  }

  function setFilter(f: string) { filter.value = f }

  return { tasks, filter, filteredTasks, loadTasks, addTask, deleteTask, setFilter }
})

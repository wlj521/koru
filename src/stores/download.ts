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

export const useDownloadStore = defineStore('download', () => {
  const tasks = ref<TaskRow[]>([])
  const filter = ref('all')

  const filteredTasks = computed(() => {
    if (filter.value === 'all') return tasks.value
    return tasks.value.filter(t => t.status.toLowerCase() === filter.value)
  })

  async function loadTasks() {
    tasks.value = await invoke<TaskRow[]>('list_tasks')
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

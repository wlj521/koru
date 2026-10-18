import { defineStore } from 'pinia'
import { ref, computed } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { serveUrlFor } from '../composables/useApiCredentials'

export interface LyricLine {
  time: number
  text: string
}

export interface AudioTask {
  id: number
  file_name: string
  file_path: string
  source: string
  created_at: string
}

export type RepeatMode = 'none' | 'all' | 'one' | 'shuffle'

export const usePlayerStore = defineStore('player', () => {
  // Metadata
  const filePath = ref('')
  const title = ref('')
  const artist = ref('')
  const album = ref('')
  const coverUrl = ref<string | null>(null)
  const lyrics = ref<LyricLine[] | null>(null)
  const currentLyricIndex = ref(-1)

  // Playback
  const isPlaying = ref(false)
  const currentTime = ref(0)
  const duration = ref(0)
  const volume = ref(0.75)
  const playbackRate = ref(1)
  const repeatMode = ref<RepeatMode>('all')

  // Playlist
  const playlist = ref<AudioTask[]>([])
  const currentIndex = ref(0)

  let audioEl: HTMLAudioElement | null = null

  const currentTrack = computed(() => {
    if (playlist.value.length === 0) return null
    return playlist.value[currentIndex.value] ?? null
  })

  const speedOptions = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0]

  function setAudioElement(el: HTMLAudioElement) {
    audioEl = el
  }

  function setMetadata(meta: {
    title?: string
    artist?: string
    album?: string
    coverUrl?: string | null
    lyrics?: LyricLine[] | null
  }) {
    if (meta.title !== undefined) title.value = meta.title
    if (meta.artist !== undefined) artist.value = meta.artist
    if (meta.album !== undefined) album.value = meta.album
    if (meta.coverUrl !== undefined) coverUrl.value = meta.coverUrl
    if (meta.lyrics !== undefined) lyrics.value = meta.lyrics
  }

  function updateCurrentTime(time: number) {
    currentTime.value = time
    if (lyrics.value && lyrics.value.length > 0) {
      let idx = -1
      for (let i = lyrics.value.length - 1; i >= 0; i--) {
        if (time >= lyrics.value[i].time) {
          idx = i
          break
        }
      }
      currentLyricIndex.value = idx
    }
  }

  function seek(time: number) {
    if (audioEl) audioEl.currentTime = time
    currentTime.value = time
  }

  function play() {
    audioEl?.play()
    isPlaying.value = true
  }

  function pause() {
    audioEl?.pause()
    isPlaying.value = false
  }

  function togglePlay() {
    if (isPlaying.value) pause()
    else play()
  }

  function setVolume(v: number) {
    volume.value = Math.max(0, Math.min(1, v))
    if (audioEl) audioEl.volume = volume.value
  }

  function setPlaybackRate(rate: number) {
    playbackRate.value = rate
    if (audioEl) audioEl.playbackRate = rate
  }

  function cycleSpeed() {
    const idx = speedOptions.indexOf(playbackRate.value)
    const next = (idx + 1) % speedOptions.length
    setPlaybackRate(speedOptions[next])
  }

  function cycleRepeat() {
    const modes: RepeatMode[] = ['none', 'all', 'one', 'shuffle']
    const idx = modes.indexOf(repeatMode.value)
    repeatMode.value = modes[(idx + 1) % modes.length]
  }

  function nextTrack() {
    if (playlist.value.length === 0) return
    if (repeatMode.value === 'shuffle') {
      if (playlist.value.length === 1) {
        currentIndex.value = 0
      } else {
        let next = currentIndex.value
        while (next === currentIndex.value) {
          next = Math.floor(Math.random() * playlist.value.length)
        }
        currentIndex.value = next
      }
    } else {
      currentIndex.value = (currentIndex.value + 1) % playlist.value.length
    }
    loadCurrentTrack()
  }

  function prevTrack() {
    if (playlist.value.length === 0) return
    if (currentTime.value > 3) {
      seek(0)
      return
    }
    if (repeatMode.value === 'shuffle') {
      if (playlist.value.length === 1) {
        currentIndex.value = 0
      } else {
        let prev = currentIndex.value
        while (prev === currentIndex.value) {
          prev = Math.floor(Math.random() * playlist.value.length)
        }
        currentIndex.value = prev
      }
    } else {
      currentIndex.value =
        (currentIndex.value - 1 + playlist.value.length) % playlist.value.length
    }
    loadCurrentTrack()
  }

  /**
   * loadCurrentTrack 的序号。`serveUrlFor` 异步返回（首次还要等 `api_credentials` IPC），
   * 等待期间用户可能又切了曲目；没有序号时旧请求晚 resolve 会把 src 和元数据写回去，
   * 结果是这首歌唱的是上一首、标题却是这一首。
   */
  let loadSeq = 0

  async function loadCurrentTrack() {
    const track = currentTrack.value
    if (!track || !audioEl) return
    const seq = ++loadSeq
    // /serve 需要令牌，而 `<audio src>` 无法带请求头，只能拼到查询参数上
    const url = await serveUrlFor(track.file_path)
    // 已经发起了更新的切换：本次结果作废，src 与元数据都不落地
    if (seq !== loadSeq) return
    audioEl.src = url
    filePath.value = track.file_path
    title.value = track.file_name.replace(/\.[^.]+$/, '')
    artist.value = ''
    album.value = ''
    coverUrl.value = null
    lyrics.value = null
    currentLyricIndex.value = -1
    play()
  }

  function playFile(path: string) {
    const idx = playlist.value.findIndex((t) => t.file_path === path)
    if (idx >= 0) {
      currentIndex.value = idx
    } else {
      const name = path.split(/[\\/]/).pop() || path
      playlist.value.unshift({
        id: 0,
        file_name: name,
        file_path: path,
        source: '',
        created_at: new Date().toISOString(),
      })
      currentIndex.value = 0
    }
    loadCurrentTrack()
  }

  async function loadPlaylist() {
    try {
      const tasks = await invoke<AudioTask[]>('list_audio_tasks')
      playlist.value = tasks
    } catch {
      // Non-fatal
    }
  }

  /** 已注册的 unlisten，重复调用 setupListeners 时复用，避免监听器累积。 */
  let unlistenLoadFile: (() => void) | null = null

  async function setupListeners() {
    // 幂等：PlayerWindow 每次挂载都会调用本函数，没有这层保护会重复注册监听器
    // （播放器窗口反复打开时，一次事件触发 N 次播放）。
    if (unlistenLoadFile) return
    unlistenLoadFile = await listen<string>('player-load-file', (event) => {
      playFile(event.payload)
    })
  }

  function teardownListeners() {
    if (unlistenLoadFile) {
      unlistenLoadFile()
      unlistenLoadFile = null
    }
  }

  return {
    filePath, title, artist, album, coverUrl, lyrics, currentLyricIndex,
    isPlaying, currentTime, duration, volume, playbackRate, repeatMode,
    playlist, currentIndex, currentTrack, speedOptions,
    setAudioElement, setMetadata, updateCurrentTime, seek,
    play, pause, togglePlay, setVolume,
    loadCurrentTrack,
    setPlaybackRate, cycleSpeed, cycleRepeat,
    nextTrack, prevTrack, playFile, loadPlaylist, setupListeners, teardownListeners,
  }
})

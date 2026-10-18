<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { open, save } from '@tauri-apps/plugin-dialog'
import { BaseDirectory, exists, mkdir, writeFile } from '@tauri-apps/plugin-fs'
import { writeImage } from '@tauri-apps/plugin-clipboard-manager'
import { serveUrlFor } from '../../composables/useApiCredentials'
import { formatTime } from '../../utils/format'
import { VIDEO_EXTENSIONS } from '../../utils/fileKind'
import VideoControls from './VideoControls.vue'
import VideoPlaylistPanel from './VideoPlaylistPanel.vue'
import VideoInfoPanel from './VideoInfoPanel.vue'
import VideoTitleBar from './VideoTitleBar.vue'

type AspectMode = 'contain' | 'cover' | 'fill' | '16:9' | '4:3'
type ScreenshotAction = 'quick' | 'copy' | 'saveAs'
type ScreenshotSize = 'source' | 'display'
type LoopMode = 'none' | 'single' | 'list' | 'shuffle'



interface DownloadedVideoTask {
  id: number
  file_name: string
  file_path: string
  source: string
  created_at: string
}

interface VideoFile {
  file_name: string
  file_path: string
}

interface PlaylistItem {
  id: string
  file_name: string
  file_path: string
  source: string
  created_at: string
  origin: 'download' | 'local'
}

interface VideoInfo {
  file_name: string
  file_path: string
  file_size: number
  duration: number
  width: number
  height: number
  frame_rate: number
  video_codec: string
  audio_codec: string
  bit_rate: number
  format_name: string
}

const playerRef = ref<HTMLElement>()
const videoRef = ref<HTMLVideoElement>()
const isPlaying = ref(false)
const currentTime = ref(0)
const duration = ref(0)
const volume = ref(0.75)
const playbackRate = ref(1)
const isMuted = ref(false)
const isFullscreen = ref(false)
const isMaximized = ref(false)
const isPiP = ref(false)
const showControls = ref(true)
const isPopupMenuOpen = ref(false)
const isSeeking = ref(false)
const showShortcuts = ref(false)
const errorMsg = ref('')
const currentFilePath = ref('')

const playlist = ref<PlaylistItem[]>([])
const currentIndex = ref(-1)
const showPlaylist = ref(false)
const autoPlayNext = ref(true)

const showInfoPanel = ref(false)
const videoInfo = ref<VideoInfo | null>(null)
const videoInfoPath = ref('')
const videoInfoLoading = ref(false)
const videoInfoError = ref('')

const alwaysOnTop = ref(false)
const aspectMode = ref<AspectMode>('contain')
const rotation = ref(0)
const flipped = ref(false)
const loopStart = ref<number | null>(null)
const loopEnd = ref<number | null>(null)
const screenshotSize = ref<ScreenshotSize>('source')

const loopMode = ref<LoopMode>('none')


const toastMessage = ref('')
const toastType = ref<'success' | 'error'>('success')
let hideTimer = 0
let toastTimer = 0
let unlistenFileLoad: UnlistenFn | null = null
let unlistenResize: UnlistenFn | null = null

const windowTitle = computed(() => currentFilePath.value ? fileNameFromPath(currentFilePath.value) : 'Koru 视频播放器')
const hasPrevious = computed(() => currentIndex.value > 0)
const hasNext = computed(() => currentIndex.value >= 0 && currentIndex.value < playlist.value.length - 1)
const abLoopState = computed<'none' | 'start' | 'active'>(() => {
  if (loopStart.value === null) return 'none'
  if (loopEnd.value === null) return 'start'
  return 'active'
})

const videoPresentationStyle = computed(() => {
  const vertical = rotation.value % 180 !== 0
  let width = vertical ? '100vh' : '100%'
  let height = vertical ? '100vw' : '100%'
  let objectFit: 'contain' | 'cover' | 'fill' = aspectMode.value === 'cover'
    ? 'cover'
    : aspectMode.value === 'fill'
      ? 'fill'
      : 'contain'

  if (aspectMode.value === '16:9' || aspectMode.value === '4:3') {
    const ratio = aspectMode.value === '16:9' ? 16 / 9 : 4 / 3
    if (vertical) {
      width = `min(100vh, calc(100vw * ${ratio}))`
      height = `min(100vw, calc(100vh / ${ratio}))`
    } else {
      width = `min(100vw, calc(100vh * ${ratio}))`
      height = `min(100vh, calc(100vw / ${ratio}))`
    }
    objectFit = 'fill'
  }

  return {
    width,
    height,
    objectFit,
    transform: `translate(-50%, -50%) rotate(${rotation.value}deg) scaleX(${flipped.value ? -1 : 1})`,
  }
})

function pathsEqual(left: string, right: string) {
  return left.toLowerCase() === right.toLowerCase()
}

function getFilePathFromUrl(): string {
  return new URLSearchParams(window.location.search).get('file') || ''
}

function fileNameFromPath(filePath: string) {
  return filePath.split(/[\\/]/).pop() || filePath
}

function showToast(message: string, type: 'success' | 'error' = 'success') {
  clearTimeout(toastTimer)
  toastMessage.value = message
  toastType.value = type
  toastTimer = window.setTimeout(() => { toastMessage.value = '' }, 2600)
}

function onTimeUpdate() {
  const video = videoRef.value
  if (!video || isSeeking.value) return

  if (loopStart.value !== null && loopEnd.value !== null && video.currentTime >= loopEnd.value) {
    video.currentTime = loopStart.value
    currentTime.value = loopStart.value
    if (video.paused) video.play().catch(() => {})
    return
  }
  currentTime.value = video.currentTime
}

function onLoadedMetadata() {
  const video = videoRef.value
  if (!video) return
  duration.value = video.duration
  video.volume = volume.value
  video.playbackRate = playbackRate.value
}

function onPlay() {
  isPlaying.value = true
  resetHideTimer()
}

function onPause() {
  isPlaying.value = false
  showControls.value = true
}

function onEnded() {
  if (loopStart.value !== null && loopEnd.value !== null) {
    seek(loopStart.value)
    videoRef.value?.play().catch(() => {})
    return
  }
  isPlaying.value = false
  if (autoPlayNext.value && hasNext.value) nextVideo()
}

function onVideoError() {
  const error = videoRef.value?.error
  if (!error) return
  errorMsg.value = `播放失败 (${error.code}): ${
    error.code === 1 ? '加载被中断' :
    error.code === 2 ? '网络错误' :
    error.code === 3 ? '解码失败' :
    error.code === 4 ? '格式不支持' : '未知错误'
  }`
}

function togglePlay() {
  const video = videoRef.value
  if (!video) return
  if (video.paused) video.play().catch(() => {})
  else video.pause()
}

function seek(time: number) {
  const nextTime = Math.max(0, Math.min(duration.value || time, time))
  if (videoRef.value) videoRef.value.currentTime = nextTime
  currentTime.value = nextTime
}

function setVolume(value: number) {
  volume.value = Math.max(0, Math.min(1, value))
  if (videoRef.value) {
    videoRef.value.volume = volume.value
    if (volume.value > 0 && isMuted.value) {
      isMuted.value = false
      videoRef.value.muted = false
    }
  }
}

function setPlaybackRate(rate: number) {
  playbackRate.value = rate
  if (videoRef.value) videoRef.value.playbackRate = rate
}

function toggleMute() {
  const video = videoRef.value
  if (!video) return
  isMuted.value = !isMuted.value
  video.muted = isMuted.value
}

function onMouseMove() {
  showControls.value = true
  resetHideTimer()
}

function onMouseLeave() {
  if (isPlaying.value && !isPopupMenuOpen.value) {
    hideTimer = window.setTimeout(() => { showControls.value = false }, 1000)
  }
}

function resetHideTimer() {
  clearTimeout(hideTimer)
  if (isPlaying.value && !isPopupMenuOpen.value) {
    hideTimer = window.setTimeout(() => { showControls.value = false }, 3000)
  }
}

function onPopupMenuChange(open: boolean) {
  isPopupMenuOpen.value = open
  showControls.value = true
  resetHideTimer()
}

function toggleShortcuts() {
  showShortcuts.value = !showShortcuts.value
  showControls.value = true
  resetHideTimer()
}

function closeShortcuts() {
  showShortcuts.value = false
}

function toggleLoopMode() {
    const modes: LoopMode[] = ['none', 'single', 'list', 'shuffle']
    const currentIndex = modes.indexOf(loopMode.value)
    loopMode.value = modes[(currentIndex + 1) % modes.length]
    
    const modeNames: Record<LoopMode, string> = {
      'none': '顺序播放',
      'single': '单曲循环',
      'list': '列表循环',
      'shuffle': '随机播放'
    }
    showToast(`播放模式：${modeNames[loopMode.value]}`)
  }

function clearABLoop(showMessage = true) {
  loopStart.value = null
  loopEnd.value = null
  if (showMessage) showToast('已清除 A-B 循环')
}

function setLoopStart() {
  loopStart.value = currentTime.value
  if (loopEnd.value !== null && loopEnd.value <= currentTime.value) loopEnd.value = null
  showToast(`已设置 A 点：${formatTime(currentTime.value)}`)
}

function setLoopEnd() {
  if (loopStart.value === null) {
    showToast('请先设置 A 点', 'error')
    return
  }
  if (currentTime.value <= loopStart.value + 0.05) {
    showToast('B 点必须晚于 A 点', 'error')
    return
  }
  loopEnd.value = currentTime.value
  showToast(`A-B 循环：${formatTime(loopStart.value)} - ${formatTime(loopEnd.value)}`)
}

function cycleABLoop() {
  if (loopStart.value === null) setLoopStart()
  else if (loopEnd.value === null) setLoopEnd()
  else clearABLoop()
}

function onKeyDown(event: KeyboardEvent) {
  // Escape 优先处理：不因按钮焦点被吞掉
  if (event.code === 'Escape') {
    event.preventDefault()
    if (showPlaylist.value) showPlaylist.value = false
    else if (showInfoPanel.value) showInfoPanel.value = false
    else if (showShortcuts.value) closeShortcuts()
    else void exitFullscreen()
    return
  }

  if (event.target instanceof HTMLInputElement || event.target instanceof HTMLButtonElement) return
  switch (event.code) {
    case 'Space': event.preventDefault(); togglePlay(); break
    case 'ArrowLeft': event.preventDefault(); seek(currentTime.value - 5); break
    case 'ArrowRight': event.preventDefault(); seek(currentTime.value + 5); break
    case 'ArrowUp': event.preventDefault(); setVolume(volume.value + 0.05); break
    case 'ArrowDown': event.preventDefault(); setVolume(volume.value - 0.05); break
    case 'KeyM': toggleMute(); break
    case 'KeyF': toggleFullscreen(); break
    case 'KeyC': takeScreenshot('quick', screenshotSize.value); break
    case 'KeyP': previousVideo(); break
    case 'KeyL': toggleLoopMode(); break
    case 'KeyN': nextVideo(); break
    case 'BracketLeft': setLoopStart(); break
    case 'BracketRight': setLoopEnd(); break
    case 'KeyR': clearABLoop(); break
  }
}

function blurActiveControl() {
  const active = document.activeElement
  if (active instanceof HTMLElement) active.blur()
}

async function exitFullscreen() {
  try {
    const appWindow = getCurrentWindow()
    const currentlyFullscreen = isFullscreen.value || await appWindow.isFullscreen()
    if (!currentlyFullscreen) return
    await appWindow.setFullscreen(false)
    isFullscreen.value = await appWindow.isFullscreen()
    blurActiveControl()
  } catch (error) {
    console.error('Exit fullscreen failed:', error)
    showToast('退出全屏失败，请重试', 'error')
  }
}

async function toggleFullscreen() {
  try {
    const appWindow = getCurrentWindow()
    const nextFullscreen = !(await appWindow.isFullscreen())
    await appWindow.setFullscreen(nextFullscreen)
    isFullscreen.value = await appWindow.isFullscreen()
    blurActiveControl()
  } catch (error) {
    console.error('Fullscreen failed:', error)
    showToast('切换全屏失败，请重试', 'error')
  }
}

async function toggleAlwaysOnTop() {
  try {
    const nextValue = !alwaysOnTop.value
    await getCurrentWindow().setAlwaysOnTop(nextValue)
    alwaysOnTop.value = nextValue
    showToast(nextValue ? '窗口已置顶' : '已取消窗口置顶')
  } catch (error) {
    console.error('Always on top failed:', error)
    showToast('切换窗口置顶失败', 'error')
  }
}

async function minimizeWindow() {
  try {
    await getCurrentWindow().minimize()
  } catch (error) {
    console.error('Minimize failed:', error)
  }
}

async function toggleMaximizeWindow() {
  try {
    const appWindow = getCurrentWindow()
    await appWindow.toggleMaximize()
    isMaximized.value = await appWindow.isMaximized()
  } catch (error) {
    console.error('Toggle maximize failed:', error)
  }
}

async function closeWindow() {
  try {
    await getCurrentWindow().close()
  } catch (error) {
    console.error('Close window failed:', error)
  }
}

async function togglePiP() {
  const video = videoRef.value
  if (!video) return
  try {
    if (isPiP.value) await document.exitPictureInPicture()
    else await video.requestPictureInPicture()
  } catch (error) {
    console.error('PiP failed:', error)
    showToast('画中画不可用', 'error')
  }
}

function setAspectMode(mode: AspectMode) {
  aspectMode.value = mode
}

function rotateVideo(direction: 'left' | 'right') {
  rotation.value = (rotation.value + (direction === 'right' ? 90 : 270)) % 360
}

function getPresentationBox(viewWidth: number, viewHeight: number) {
  const vertical = rotation.value % 180 !== 0
  const maxWidth = vertical ? viewHeight : viewWidth
  const maxHeight = vertical ? viewWidth : viewHeight
  if (aspectMode.value !== '16:9' && aspectMode.value !== '4:3') {
    return { width: maxWidth, height: maxHeight }
  }
  const ratio = aspectMode.value === '16:9' ? 16 / 9 : 4 / 3
  const width = Math.min(maxWidth, maxHeight * ratio)
  return { width, height: width / ratio }
}

function drawVideoInBox(
  context: CanvasRenderingContext2D,
  video: HTMLVideoElement,
  x: number,
  y: number,
  width: number,
  height: number,
) {
  if (aspectMode.value === 'fill' || aspectMode.value === '16:9' || aspectMode.value === '4:3') {
    context.drawImage(video, x, y, width, height)
    return
  }

  const sourceRatio = video.videoWidth / video.videoHeight
  const targetRatio = width / height
  if (aspectMode.value === 'cover') {
    let sourceWidth = video.videoWidth
    let sourceHeight = video.videoHeight
    let sourceX = 0
    let sourceY = 0
    if (sourceRatio > targetRatio) {
      sourceWidth = video.videoHeight * targetRatio
      sourceX = (video.videoWidth - sourceWidth) / 2
    } else {
      sourceHeight = video.videoWidth / targetRatio
      sourceY = (video.videoHeight - sourceHeight) / 2
    }
    context.drawImage(video, sourceX, sourceY, sourceWidth, sourceHeight, x, y, width, height)
    return
  }

  let drawWidth = width
  let drawHeight = height
  if (sourceRatio > targetRatio) drawHeight = width / sourceRatio
  else drawWidth = height * sourceRatio
  context.drawImage(video, x + (width - drawWidth) / 2, y + (height - drawHeight) / 2, drawWidth, drawHeight)
}

async function captureScreenshot(size: ScreenshotSize) {
  const video = videoRef.value
  if (!video || video.readyState < HTMLMediaElement.HAVE_CURRENT_DATA || !video.videoWidth || !video.videoHeight) {
    throw new Error('视频画面尚未准备好')
  }

  const canvas = document.createElement('canvas')
  const context = canvas.getContext('2d')
  if (!context) throw new Error('无法创建截图画布')

  if (size === 'source') {
    canvas.width = video.videoWidth
    canvas.height = video.videoHeight
    context.drawImage(video, 0, 0)
  } else {
    const player = playerRef.value
    if (!player) throw new Error('无法获取播放器尺寸')
    canvas.width = Math.max(1, Math.round(player.clientWidth))
    canvas.height = Math.max(1, Math.round(player.clientHeight))
    context.fillStyle = '#000'
    context.fillRect(0, 0, canvas.width, canvas.height)
    const box = getPresentationBox(canvas.width, canvas.height)
    context.save()
    context.translate(canvas.width / 2, canvas.height / 2)
    context.rotate(rotation.value * Math.PI / 180)
    context.scale(flipped.value ? -1 : 1, 1)
    drawVideoInBox(context, video, -box.width / 2, -box.height / 2, box.width, box.height)
    context.restore()
  }

  return new Promise<Blob>((resolve, reject) => {
    canvas.toBlob(blob => blob ? resolve(blob) : reject(new Error('无法生成截图文件')), 'image/png')
  })
}



function screenshotFileName() {
  const baseName = fileNameFromPath(currentFilePath.value)
    .replace(/\.[^.]+$/, '')
    .replace(/[<>:"/\\|?*\u0000-\u001F]/g, '_') || 'video'
  const milliseconds = Math.floor((currentTime.value % 1) * 1000)
  const totalSeconds = Math.floor(currentTime.value)
  const hours = Math.floor(totalSeconds / 3600)
  const minutes = Math.floor((totalSeconds % 3600) / 60)
  const seconds = totalSeconds % 60
  return `${baseName}_${String(hours).padStart(2, '0')}-${String(minutes).padStart(2, '0')}-${String(seconds).padStart(2, '0')}-${String(milliseconds).padStart(3, '0')}.png`
}


async function uniqueScreenshotPath(fileName: string) {
  const directory = 'Koru/Screenshots'
  let candidate = `${directory}/${fileName}`
  if (!await exists(candidate, { baseDir: BaseDirectory.Picture })) return candidate
  const baseName = fileName.replace(/\.png$/i, '')
  for (let index = 1; index < 1000; index++) {
    candidate = `${directory}/${baseName} (${index}).png`
    if (!await exists(candidate, { baseDir: BaseDirectory.Picture })) return candidate
  }
  return `${directory}/${baseName}-${Date.now()}.png`
}

async function takeScreenshot(action: ScreenshotAction, size: ScreenshotSize) {
  try {
    const blob = await captureScreenshot(size)
    const bytes = new Uint8Array(await blob.arrayBuffer())
    const fileName = screenshotFileName()

    if (action === 'copy') {
      await writeImage(bytes)
      showToast('截图已复制到剪贴板')
      return
    }

    if (action === 'quick') {
      await mkdir('Koru/Screenshots', { baseDir: BaseDirectory.Picture, recursive: true })
      const relativePath = await uniqueScreenshotPath(fileName)
      await writeFile(relativePath, bytes, { baseDir: BaseDirectory.Picture })
      showToast(`截图已保存：图片/${relativePath}`)
      return
    }

    const filePath = await save({
      defaultPath: fileName,
      filters: [{ name: 'PNG', extensions: ['png'] }],
    })
    if (!filePath) return
    await writeFile(filePath, bytes)
    showToast('截图保存成功')
  } catch (error) {
    console.error('Screenshot failed:', error)
    showToast(error instanceof Error ? error.message : '截图失败，请重试', 'error')
  }
}

/**
 * loadFile 的序号。`serveUrlFor` 是异步的（首次还要等 `api_credentials` IPC），
 * 等待期间用户可能又切到别的文件；没有序号时旧请求晚 resolve 会把 src 写回去，
 * 结果是画面和标题/信息面板对不上（画面是上一个文件，标题是新的那个）。
 */
let loadSeq = 0

async function loadFile(filePath: string) {
  const video = videoRef.value
  if (!video || !filePath) return
  const seq = ++loadSeq
  // /serve 需要令牌，而 <video src> 无法带请求头，只能拼到查询参数上
  const url = await serveUrlFor(filePath)
  // 已经发起了更新的 loadFile：本次结果作废，所有状态都不落地
  if (seq !== loadSeq) return
  currentFilePath.value = filePath
  errorMsg.value = ''
  currentTime.value = 0
  duration.value = 0
  clearABLoop(false)
  video.src = url
  video.load()
  video.volume = volume.value
  video.playbackRate = playbackRate.value
  video.play().catch(() => {})
  document.title = fileNameFromPath(filePath) || 'Koru 视频播放器'
  if (showInfoPanel.value) void loadVideoInfo(true)
}

function playFile(filePath: string) {
  let index = playlist.value.findIndex(item => pathsEqual(item.file_path, filePath))
  if (index < 0) {
    playlist.value.unshift({
      id: `local:${filePath.toLowerCase()}`,
      file_name: fileNameFromPath(filePath),
      file_path: filePath,
      source: '',
      created_at: new Date().toISOString(),
      origin: 'local',
    })
    index = 0
  }
  currentIndex.value = index
  void loadFile(filePath)
}

function playPlaylistIndex(index: number) {
  const item = playlist.value[index]
  if (!item) return
  currentIndex.value = index
  void loadFile(item.file_path)
}

function previousVideo() {
  if (!hasPrevious.value) return
  if (currentTime.value > 3) {
    seek(0)
    return
  }
  playPlaylistIndex(currentIndex.value - 1)
}

function nextVideo() {
  if (hasNext.value) playPlaylistIndex(currentIndex.value + 1)
}

async function refreshDownloadedPlaylist() {
  try {
    const tasks = await invoke<DownloadedVideoTask[]>('list_video_tasks')
    const localItems = playlist.value.filter(item => item.origin === 'local')
    const downloadedItems: PlaylistItem[] = tasks.map(task => ({
      id: `download:${task.id}`,
      file_name: task.file_name,
      file_path: task.file_path,
      source: task.source,
      created_at: task.created_at,
      origin: 'download',
    }))
    const knownPaths = new Set(downloadedItems.map(item => item.file_path.toLowerCase()))
    playlist.value = downloadedItems.concat(localItems.filter(item => !knownPaths.has(item.file_path.toLowerCase())))
    if (currentFilePath.value) {
      currentIndex.value = playlist.value.findIndex(item => pathsEqual(item.file_path, currentFilePath.value))
    }
  } catch (error) {
    console.error('Load video playlist failed:', error)
    showToast('读取已下载视频列表失败', 'error')
  }
}

function normalizeDialogSelection(selection: string | string[] | null) {
  if (!selection) return []
  return Array.isArray(selection) ? selection : [selection]
}

async function addVideoPaths(paths: string[]) {
  if (!paths.length) return
  try {
    const files = await invoke<VideoFile[]>('collect_video_files', { paths })
    const knownPaths = new Set(playlist.value.map(item => item.file_path.toLowerCase()))
    const added: PlaylistItem[] = []
    for (const file of files) {
      if (knownPaths.has(file.file_path.toLowerCase())) continue
      knownPaths.add(file.file_path.toLowerCase())
      added.push({
        id: `local:${file.file_path.toLowerCase()}`,
        file_name: file.file_name,
        file_path: file.file_path,
        source: '',
        created_at: new Date().toISOString(),
        origin: 'local',
      })
    }
    playlist.value.push(...added)
    showToast(added.length ? `已添加 ${added.length} 个视频` : '没有发现新的可播放视频')
    if (!currentFilePath.value && added.length) playFile(added[0].file_path)
  } catch (error) {
    console.error('Add video files failed:', error)
    showToast('添加视频失败', 'error')
  }
}

async function chooseVideoFiles() {
  const selection = await open({
    multiple: true,
    directory: false,
    filters: [{ name: '视频文件', extensions: [...VIDEO_EXTENSIONS] }],
  })
  await addVideoPaths(normalizeDialogSelection(selection))
}

async function chooseVideoFolder() {
  const selection = await open({ multiple: true, directory: true })
  await addVideoPaths(normalizeDialogSelection(selection))
}

function removePlaylistItem(index: number) {
  if (!playlist.value[index]) return
  const removingCurrent = index === currentIndex.value
  playlist.value.splice(index, 1)
  if (!removingCurrent) {
    if (index < currentIndex.value) currentIndex.value--
    return
  }
  if (playlist.value.length === 0) {
    currentIndex.value = -1
    videoRef.value?.pause()
    return
  }
  playPlaylistIndex(Math.min(index, playlist.value.length - 1))
}

function togglePlaylistPanel() {
  showPlaylist.value = !showPlaylist.value
  if (showPlaylist.value) {
    showInfoPanel.value = false
    closeShortcuts()
  }
}

async function loadVideoInfo(force = false) {
  if (!currentFilePath.value) return
  if (!force && videoInfo.value && pathsEqual(videoInfoPath.value, currentFilePath.value)) return
  videoInfoLoading.value = true
  videoInfoError.value = ''
  try {
    videoInfo.value = await invoke<VideoInfo>('probe_video_info', { filePath: currentFilePath.value })
    videoInfoPath.value = currentFilePath.value
  } catch (error) {
    console.error('Probe video info failed:', error)
    videoInfo.value = null
    videoInfoError.value = error instanceof Error ? error.message : String(error)
  } finally {
    videoInfoLoading.value = false
  }
}

function toggleInfoPanel() {
  showInfoPanel.value = !showInfoPanel.value
  if (showInfoPanel.value) {
    showPlaylist.value = false
    closeShortcuts()
    void loadVideoInfo()
  }
}

onMounted(async () => {
  window.addEventListener('keydown', onKeyDown)
  const appWindow = getCurrentWindow()
  try {
    isMaximized.value = await appWindow.isMaximized()
    unlistenResize = await appWindow.onResized(() => {
      void appWindow.isMaximized().then(value => { isMaximized.value = value })
    })
  } catch (error) {
    console.error('Initialize window controls failed:', error)
  }
  if (videoRef.value) {
    videoRef.value.addEventListener('enterpictureinpicture', () => { isPiP.value = true })
    videoRef.value.addEventListener('leavepictureinpicture', () => { isPiP.value = false })
  }

  await refreshDownloadedPlaylist()
  const filePath = getFilePathFromUrl()
  if (filePath) playFile(filePath)

  unlistenFileLoad = await listen<string>('video-player-load-file', async event => {
    await refreshDownloadedPlaylist()
    playFile(event.payload)
  })
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeyDown)
  clearTimeout(hideTimer)
  clearTimeout(toastTimer)
  if (unlistenFileLoad) unlistenFileLoad()
  if (unlistenResize) unlistenResize()
})
</script>

<template>
  <div
    ref="playerRef"
    class="video-player"
    @mousemove="onMouseMove"
    @mouseleave="onMouseLeave"
    @dblclick="toggleFullscreen"
  >
    <VideoTitleBar
      v-if="!isFullscreen"
      :title="windowTitle"
      :always-on-top="alwaysOnTop"
      :is-maximized="isMaximized"
      @toggle-always-on-top="toggleAlwaysOnTop"
      @minimize="minimizeWindow"
      @toggle-maximize="toggleMaximizeWindow"
      @close="closeWindow"
    />

    <video
      ref="videoRef"
      class="video-element"
      :style="videoPresentationStyle"
      crossorigin="anonymous"
      preload="metadata"
      @timeupdate="onTimeUpdate"
      @loadedmetadata="onLoadedMetadata"
      @play="onPlay"
      @pause="onPause"
      @ended="onEnded"
      @error="onVideoError"
    />

    <VideoControls
      :is-playing="isPlaying"
      :current-time="currentTime"
      :duration="duration"
      :volume="volume"
      :is-muted="isMuted"
      :playback-rate="playbackRate"
      :is-fullscreen="isFullscreen"
      :isPiP="isPiP"
      :shortcuts-visible="showShortcuts"
      :playlist-visible="showPlaylist"
      :info-visible="showInfoPanel"
      :has-previous="hasPrevious"
      :has-next="hasNext"
      :aspect-mode="aspectMode"
      :flipped="flipped"
      :ab-loop-state="abLoopState"
      :loop-start="loopStart"
      :loop-end="loopEnd"
      :screenshot-size="screenshotSize"
      :loop-mode="loopMode"

      :class="{ visible: showControls }"
      @toggle-play="togglePlay"
      @previous="previousVideo"
      @next="nextVideo"
      @seek="seek"
      @set-volume="setVolume"
      @set-playback-rate="setPlaybackRate"
      @toggle-mute="toggleMute"
      @toggle-fullscreen="toggleFullscreen"
      @togglePiP="togglePiP"
      @toggle-shortcuts="toggleShortcuts"
      @toggle-playlist="togglePlaylistPanel"
      @toggle-info="toggleInfoPanel"
      @cycle-a-b-loop="cycleABLoop"
      @set-aspect-mode="setAspectMode"
      @rotate="rotateVideo"
      @toggle-flip="flipped = !flipped"
      @screenshot="takeScreenshot"
      @set-screenshot-size="screenshotSize = $event"
      @toggle-loop-mode="toggleLoopMode"

      @seek-start="isSeeking = true"
      @seek-end="isSeeking = false"
      @popup-menu-change="onPopupMenuChange"
    />

    <Transition name="side-panel">
      <VideoPlaylistPanel
        v-if="showPlaylist"
        :items="playlist"
        :current-index="currentIndex"
        :is-playing="isPlaying"
        :auto-play-next="autoPlayNext"
        :class="{ 'titlebar-offset': !isFullscreen }"
        @select="playPlaylistIndex"
        @remove="removePlaylistItem"
        @add-files="chooseVideoFiles"
        @add-folder="chooseVideoFolder"
        @toggle-auto-play-next="autoPlayNext = !autoPlayNext"
        @close="showPlaylist = false"
      />
    </Transition>

    <Transition name="side-panel">
      <VideoInfoPanel
        v-if="showInfoPanel"
        :info="videoInfo"
        :loading="videoInfoLoading"
        :error="videoInfoError"
        :class="{ 'titlebar-offset': !isFullscreen }"
        @close="showInfoPanel = false"
      />
    </Transition>

    <div v-if="errorMsg" class="error-overlay" @click="errorMsg = ''">
      <div class="error-card">
        <svg width="48" height="48" viewBox="0 0 24 24" fill="#ff6b6b">
          <circle cx="12" cy="12" r="10" stroke="#ff6b6b" fill="none" stroke-width="2" />
          <line x1="12" y1="8" x2="12" y2="12" stroke="#ff6b6b" stroke-width="2" />
          <circle cx="12" cy="16" r="1" fill="#ff6b6b" />
        </svg>
        <div class="error-text">{{ errorMsg }}</div>
      </div>
    </div>

    <Transition name="shortcuts">
      <div v-if="showShortcuts" class="shortcuts-card" :class="{ shifted: showPlaylist || showInfoPanel, 'titlebar-shortcuts': !isFullscreen }" @click.stop @dblclick.stop>
        <div class="shortcuts-header">
          <span>快捷键</span>
          <button class="shortcuts-close" type="button" aria-label="关闭快捷键提示" @click="closeShortcuts">
            <svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round">
              <path d="M2.5 2.5l7 7M9.5 2.5l-7 7" />
            </svg>
          </button>
        </div>
        <div class="shortcuts-list">
          <div class="shortcut"><kbd>Space</kbd><span>播放 / 暂停</span></div>
          <div class="shortcut"><kbd>← →</kbd><span>快退 / 快进 5秒</span></div>
          <div class="shortcut"><kbd>↑ ↓</kbd><span>音量增减</span></div>
          <div class="shortcut"><kbd>P / N</kbd><span>上一个 / 下一个</span></div>
          <div class="shortcut"><kbd>[ / ]</kbd><span>设置 A / B 点</span></div>
          <div class="shortcut"><kbd>R</kbd><span>清除 A-B 循环</span></div>
          <div class="shortcut"><kbd>M</kbd><span>静音</span></div>
          <div class="shortcut"><kbd>F</kbd><span>全屏</span></div>
          <div class="shortcut"><kbd>Esc</kbd><span>退出全屏</span></div>
          <div class="shortcut"><kbd>C</kbd><span>快速截图</span></div>
        </div>
      </div>
    </Transition>

    <Transition name="toast">
      <div v-if="toastMessage" class="toast-message" :class="toastType">{{ toastMessage }}</div>
    </Transition>
  </div>
</template>

<style scoped>
.video-player {
  position: relative;
  width: 100vw;
  height: 100vh;
  overflow: hidden;
  background: #000;
  cursor: default;
}

.video-element {
  position: absolute;
  top: 50%;
  left: 50%;
  display: block;
  transform-origin: center;
  transition: width 0.18s ease, height 0.18s ease, transform 0.18s ease;
}

:deep(.controls-bar) {
  opacity: 0;
  transition: opacity 0.3s ease;
  pointer-events: none;
}

:deep(.controls-bar.visible) {
  opacity: 1;
  pointer-events: auto;
}

.shortcuts-card {
  position: absolute;
  top: 14px;
  right: 14px;
  width: 188px;
  padding: 8px;
  border: 1px solid rgba(255, 255, 255, 0.14);
  border-radius: 10px;
  color: #e5e7eb;
  background: rgba(20, 20, 28, 0.9);
  box-shadow: 0 10px 30px rgba(0, 0, 0, 0.35);
  backdrop-filter: blur(14px);
  transition: right 0.18s ease;
  z-index: 20;
}

.shortcuts-card.shifted { right: 314px; }
.shortcuts-card.titlebar-shortcuts { top: 44px; }
.video-player > .titlebar-offset { top: 44px; }

.shortcuts-header {
  height: 20px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding-left: 4px;
  color: rgba(255, 255, 255, 0.78);
  font-size: 12px;
  font-weight: 600;
}

.shortcuts-close {
  width: 20px;
  height: 20px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  padding: 0;
  border: none;
  border-radius: 4px;
  color: rgba(255, 255, 255, 0.55);
  background: transparent;
  cursor: pointer;
}

.shortcuts-close:hover { color: #fff; background: rgba(255, 255, 255, 0.1); }
.shortcuts-list { display: flex; flex-direction: column; gap: 2px; margin-top: 4px; }

.shortcut {
  min-height: 20px;
  display: flex;
  align-items: center;
  gap: 6px;
  color: rgba(255, 255, 255, 0.72);
  font-size: 10px;
  white-space: nowrap;
}

.shortcut kbd {
  min-width: 46px;
  padding: 3px 4px;
  border: 1px solid rgba(255, 255, 255, 0.1);
  border-radius: 4px;
  color: rgba(255, 255, 255, 0.82);
  background: rgba(255, 255, 255, 0.09);
  font-family: monospace;
  font-size: 9px;
  line-height: 1;
  text-align: center;
}

.error-overlay {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  background: rgba(0, 0, 0, 0.7);
  cursor: pointer;
  z-index: 40;
}

.error-card { color: #e0e0e0; text-align: center; }
.error-text { margin-top: 12px; font-size: 14px; }

.toast-message {
  position: absolute;
  left: 50%;
  bottom: 82px;
  max-width: min(560px, calc(100vw - 32px));
  padding: 8px 13px;
  overflow: hidden;
  border: 1px solid rgba(255, 255, 255, 0.12);
  border-radius: 8px;
  color: #e5e7eb;
  background: rgba(20, 20, 28, 0.94);
  box-shadow: 0 8px 24px rgba(0, 0, 0, 0.35);
  font-size: 11px;
  text-overflow: ellipsis;
  white-space: nowrap;
  transform: translateX(-50%);
  z-index: 35;
}

.toast-message.success { border-color: rgba(34, 211, 166, 0.28); }
.toast-message.error { color: #fecaca; border-color: rgba(248, 113, 113, 0.32); }

.shortcuts-enter-active,
.shortcuts-leave-active,
.toast-enter-active,
.toast-leave-active,
.side-panel-enter-active,
.side-panel-leave-active { transition: opacity 0.16s ease, transform 0.16s ease; }

.shortcuts-enter-from,
.shortcuts-leave-to { opacity: 0; transform: translateY(-6px) scale(0.96); }
.toast-enter-from,
.toast-leave-to { opacity: 0; transform: translate(-50%, 6px); }
.side-panel-enter-from,
.side-panel-leave-to { opacity: 0; transform: translateX(12px); }

@media (max-width: 760px) {
  .shortcuts-card.shifted {
    right: auto;
    left: 10px;
  }
  .shortcuts-card { top: 10px; }
}
</style>

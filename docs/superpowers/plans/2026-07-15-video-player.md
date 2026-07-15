# Video Player Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add an independent video player to Koru that plays downloaded video files (mp4/mkv/webm) with fullscreen, subtitles, PiP, and screenshot capabilities, triggered via right-click in the download list.

**Architecture:** A new `VideoPlayerWindow.vue` component runs in a separate Tauri webview (label `"video-player"`). The Rust backend exposes `open_video_player` and `list_video_tasks` commands. Shared playback components (ProgressBar, PlayerControls) are reused from the existing audio player. Video-specific controls (fullscreen, PiP, screenshot, subtitles) live in `VideoControls.vue`.

**Tech Stack:** Vue 3 + TypeScript, Tauri 2.x (Rust), native browser `<video>` API, `<track>` for subtitles, Canvas API for screenshots, Tauri `appWindow` for fullscreen.

## Global Constraints

- Windows 10/11 desktop only (Tauri + WebView2)
- Vue 3.5 + TypeScript + Vite 8
- Tauri 2.x Rust backend
- No new npm dependencies (use native browser APIs only)
- FFmpeg/FFprobe already bundled at `ffmpeg/` directory
- Local HTTP serve endpoint at `http://127.0.0.1:17320/serve`
- Window labels: `"player"` (audio), `"video-player"` (video)

## File Structure

### New Files

| File | Responsibility |
|------|---------------|
| `src/components/video-player/VideoPlayerWindow.vue` | Video player main component (layout, `<video>` element, keyboard shortcuts) |
| `src/components/video-player/VideoControls.vue` | Video control bar (play/pause, progress, volume, speed, screenshot, fullscreen, PiP, subtitle toggle) |
| `src/components/video-player/SubtitleTrack.vue` | Subtitle track selection menu |

### Modified Files

| File | Change |
|------|--------|
| `src-tauri/src/player/commands.rs` | Add `open_video_player` and `list_video_tasks` commands |
| `src-tauri/src/player/mod.rs` | No change needed (already re-exports commands) |
| `src-tauri/src/lib.rs` | Register new commands in invoke handler |
| `src/App.vue` | Add `"video-player"` routing branch |
| `src/components/DownloadTable.vue` | Add "播放" button for video files in context menu |
| `src/stores/download.ts` | Add `openVideoPlayerWindow` method |

---

### Task 1: Rust Backend — Video Player Commands

**Files:**
- Modify: `src-tauri/src/player/commands.rs`
- Modify: `src-tauri/src/lib.rs`

**Interfaces:**
- Consumes: `crate::AppState`, `crate::download::types::TaskStatus`, `crate::utils::mutex::SafeLock`, `crate::utils::path::task_file_path`
- Produces: `open_video_player(app, file_path, subtitles_json) -> Result<(), String>`, `list_video_tasks(state) -> Result<Vec<AudioTask>, String>`, `VideoPlayerInfo` struct

- [ ] **Step 1: Add `VideoPlayerInfo` struct and `open_video_player` command**

Add to `src-tauri/src/player/commands.rs`, after the existing `list_audio_tasks` function:

```rust
#[derive(Debug, Clone, Serialize)]
pub(crate) struct VideoPlayerInfo {
    pub id: i64,
    pub file_name: String,
    pub file_path: String,
    pub format: String,
    pub subtitles: Vec<SubtitleInfo>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct SubtitleInfo {
    pub lang: String,
    pub url: String,
}

#[tauri::command]
pub(crate) async fn open_video_player(
    app: tauri::AppHandle,
    file_path: String,
    subtitles_json: Option<String>,
) -> Result<(), String> {
    use tauri::Manager;

    let label = "video-player";
    if let Some(window) = app.get_webview_window(label) {
        let _ = window.show();
        let _ = window.set_focus();
        let _ = app.emit("video-player-load-file", &file_path);
        return Ok(());
    }

    let encoded = urlencoding::encode(&file_path);
    let url = format!("index.html?mode=video-player&file={encoded}");

    let window = tauri::WebviewWindowBuilder::new(&app, label, tauri::WebviewUrl::App(url.into()))
        .title("Koru 视频播放器")
        .inner_size(960.0, 600.0)
        .min_inner_size(640.0, 480.0)
        .resizable(true)
        .center()
        .focused(true)
        .build()
        .map_err(|e| format!("open video player window: {e}"))?;

    if let Ok(resource_dir) = app.path().resource_dir() {
        let icon_path = resource_dir.join("icons/tarui-desktop-64.png");
        if let Ok(icon) = tauri::image::Image::from_path(&icon_path) {
            let _ = window.set_icon(icon);
        }
    }

    Ok(())
}
```

- [ ] **Step 2: Add `list_video_tasks` command**

Add to `src-tauri/src/player/commands.rs`, after `open_video_player`:

```rust
#[tauri::command]
pub(crate) async fn list_video_tasks(
    state: tauri::State<'_, crate::AppState>,
) -> Result<Vec<AudioTask>, String> {
    use crate::download::types::TaskStatus;
    use crate::utils::mutex::SafeLock;
    use crate::utils::path::task_file_path;

    let extensions = ["mp4", "mkv", "webm", "avi", "mov", "wmv", "flv", "ts", "m4v"];
    let store = state.store.safe_lock();
    let all_tasks = store.list_tasks().map_err(|e| e.to_string())?;

    let video_tasks: Vec<AudioTask> = all_tasks
        .into_iter()
        .filter(|t| {
            t.status == TaskStatus::Completed
                && t.filename
                    .rsplit('.')
                    .next()
                    .map(|ext: &str| extensions.contains(&ext.to_lowercase().as_str()))
                    .unwrap_or(false)
        })
        .map(|t| {
            let path = task_file_path(&t);
            AudioTask {
                id: t.id,
                file_name: t.filename.clone(),
                file_path: path.to_string_lossy().into_owned(),
                source: t.platform.unwrap_or_default(),
                created_at: t.created_at,
            }
        })
        .collect();

    Ok(video_tasks)
}
```

- [ ] **Step 3: Register commands in `lib.rs`**

In `src-tauri/src/lib.rs`, add imports (near line 35):

```rust
use crate::player::commands::{list_audio_tasks, list_video_tasks, open_player_window, open_video_player};
```

In the `invoke_handler` (near line 782), add:

```rust
open_video_player,
list_video_tasks,
```

- [ ] **Step 4: Verify Rust compiles**

Run: `cd src-tauri && cargo check`
Expected: no errors

- [ ] **Step 5: Commit**

```bash
git add src-tauri/src/player/commands.rs src-tauri/src/lib.rs
git commit -m "feat(rust): add open_video_player and list_video_commands"
```

---

### Task 2: App.vue Routing for Video Player

**Files:**
- Modify: `src/App.vue`

**Interfaces:**
- Consumes: Tauri window label `"video-player"`
- Produces: Routes to `VideoPlayerWindow` component

- [ ] **Step 1: Add video-player routing in App.vue**

In `src/App.vue`, find the `windowMode` computed property and add a branch. The existing code has:

```ts
if (currentLabel === 'player') return 'player'
```

Add after it:

```ts
if (currentLabel === 'video-player') return 'video-player'
```

In the template, add the video player branch. After the existing:

```html
<PlayerWindow v-else-if="windowMode === 'player'" />
```

Add:

```html
<VideoPlayerWindow v-else-if="windowMode === 'video-player'" />
```

Add the import at the top of the script:

```ts
import VideoPlayerWindow from './components/video-player/VideoPlayerWindow.vue'
```

- [ ] **Step 2: Create placeholder VideoPlayerWindow.vue**

Create `src/components/video-player/VideoPlayerWindow.vue`:

```vue
<script setup lang="ts">
</script>

<template>
  <div class="video-player-placeholder">视频播放器 (开发中)</div>
</template>

<style scoped>
.video-player-placeholder {
  display: flex;
  align-items: center;
  justify-content: center;
  height: 100vh;
  background: #1a1a2e;
  color: #e0e0e0;
  font-size: 18px;
}
</style>
```

- [ ] **Step 3: Verify dev server runs**

Run: `pnpm dev`
Expected: No compilation errors. The placeholder renders when opening a video file.

- [ ] **Step 4: Commit**

```bash
git add src/App.vue src/components/video-player/VideoPlayerWindow.vue
git commit -m "feat: add video player routing and placeholder"
```

---

### Task 3: Download Table Context Menu — Video Play Button

**Files:**
- Modify: `src/components/DownloadTable.vue`
- Modify: `src/stores/download.ts`

**Interfaces:**
- Consumes: `TaskRow`, `VIDEO_EXTS` (already defined), Rust `open_video_player` command
- Produces: `openVideoPlayerWindow(taskId)` method in download store

- [ ] **Step 1: Add `openVideoPlayerWindow` to download store**

In `src/stores/download.ts`, add after the existing `openPlayerWindow` function (around line 232):

```ts
async function openVideoPlayerWindow(taskId: number) {
  const task = tasks.value.find((t: any) => t.id === taskId)
  if (!task) return
  const filePath = task.save_path.endsWith(task.filename)
    || task.save_path.endsWith(task.filename.toLowerCase())
    || task.save_path.includes(task.filename)
      ? task.save_path
      : task.save_path + '\\' + task.filename
  await invoke('open_video_player', { filePath })
}
```

Export it in the return statement of the store.

- [ ] **Step 2: Add "播放" button for video files in context menu**

In `src/components/DownloadTable.vue`, find the existing audio play button:

```html
<button v-if="contextMenu.task && isAudioFile(contextMenu.task)" type="button" role="menuitem" @click="runAction('play')">
  播放
</button>
```

Replace with:

```html
<button v-if="contextMenu.task && isAudioFile(contextMenu.task)" type="button" role="menuitem" @click="runAction('play')">
  播放
</button>
<button v-if="contextMenu.task && isContextVideo" type="button" role="menuitem" @click="runAction('play-video')">
  播放视频
</button>
```

In the `runAction` function, add a new case after `if (action === 'play')`:

```ts
if (action === 'play-video') await store.openVideoPlayerWindow(task.id)
```

- [ ] **Step 3: Verify context menu shows "播放视频" for completed video files**

Run: `pnpm dev`, right-click a completed video task in the download list.
Expected: "播放视频" button appears for mp4/mkv/webm files.

- [ ] **Step 4: Commit**

```bash
git add src/components/DownloadTable.vue src/stores/download.ts
git commit -m "feat: add video play option to download list context menu"
```

---

### Task 4: VideoPlayerWindow Core — Video Playback

**Files:**
- Modify: `src/components/video-player/VideoPlayerWindow.vue`

**Interfaces:**
- Consumes: `file` URL query param, `http://127.0.0.1:17320/serve` endpoint
- Produces: Working video playback with play/pause, progress, volume

- [ ] **Step 1: Implement VideoPlayerWindow.vue with `<video>` element**

Replace the placeholder content of `src/components/video-player/VideoPlayerWindow.vue` with:

```vue
<script setup lang="ts">
import { ref, onMounted, onBeforeUnmount, watch } from 'vue'
import { listen } from '@tauri-apps/api/event'
import VideoControls from './VideoControls.vue'

const videoRef = ref<HTMLVideoElement>()
const isPlaying = ref(false)
const currentTime = ref(0)
const duration = ref(0)
const volume = ref(0.75)
const playbackRate = ref(1)
const isMuted = ref(false)
const isFullscreen = ref(false)
const showControls = ref(true)
let hideTimer = 0

const API_BASE = 'http://127.0.0.1:17320'

function getFilePathFromUrl(): string {
  return new URLSearchParams(window.location.search).get('file') || ''
}

function serveUrl(filePath: string): string {
  return API_BASE + '/serve?path=' + encodeURIComponent(filePath)
}

function onTimeUpdate() {
  if (videoRef.value) currentTime.value = videoRef.value.currentTime
}

function onLoadedMetadata() {
  if (videoRef.value) duration.value = videoRef.value.duration
}

function onPlay() { isPlaying.value = true }
function onPause() { isPlaying.value = false }

function onEnded() {
  isPlaying.value = false
}

function togglePlay() {
  if (!videoRef.value) return
  if (isPlaying.value) videoRef.value.pause()
  else videoRef.value.play()
}

function seek(time: number) {
  if (videoRef.value) videoRef.value.currentTime = time
  currentTime.value = time
}

function setVolume(v: number) {
  volume.value = Math.max(0, Math.min(1, v))
  if (videoRef.value) videoRef.value.volume = volume.value
}

function setPlaybackRate(rate: number) {
  playbackRate.value = rate
  if (videoRef.value) videoRef.value.playbackRate = rate
}

function toggleMute() {
  if (!videoRef.value) return
  isMuted.value = !isMuted.value
  videoRef.value.muted = isMuted.value
}

function onMouseMove() {
  showControls.value = true
  clearTimeout(hideTimer)
  if (isPlaying.value) {
    hideTimer = window.setTimeout(() => { showControls.value = false }, 3000)
  }
}

function onMouseLeave() {
  if (isPlaying.value) {
    hideTimer = window.setTimeout(() => { showControls.value = false }, 1000)
  }
}

function onKeyDown(e: KeyboardEvent) {
  if (e.target instanceof HTMLInputElement) return
  switch (e.code) {
    case 'Space': e.preventDefault(); togglePlay(); break
    case 'ArrowLeft': e.preventDefault(); seek(Math.max(0, currentTime.value - 5)); break
    case 'ArrowRight': e.preventDefault(); seek(Math.min(duration.value, currentTime.value + 5)); break
    case 'ArrowUp': e.preventDefault(); setVolume(volume.value + 0.05); break
    case 'ArrowDown': e.preventDefault(); setVolume(volume.value - 0.05); break
    case 'KeyM': toggleMute(); break
    case 'KeyF': toggleFullscreen(); break
    case 'KeyC': takeScreenshot(); break
    case 'Escape':
      if (isFullscreen.value) toggleFullscreen()
      break
  }
}

async function toggleFullscreen() {
  const { getCurrentWindow } = await import('@tauri-apps/api/window')
  const appWindow = getCurrentWindow()
  isFullscreen.value = !isFullscreen.value
  await appWindow.setFullscreen(isFullscreen.value)
}

async function takeScreenshot() {
  if (!videoRef.value) return
  const canvas = document.createElement('canvas')
  canvas.width = videoRef.value.videoWidth
  canvas.height = videoRef.value.videoHeight
  const ctx = canvas.getContext('2d')
  if (!ctx) return
  ctx.drawImage(videoRef.value, 0, 0)
  canvas.toBlob(async (blob) => {
    if (!blob) return
    const arrayBuffer = await blob.arrayBuffer()
    const uint8Array = new Uint8Array(arrayBuffer)
    const { save } = await import('@tauri-apps/plugin-dialog')
    const filePath = await save({
      defaultPath: `screenshot-${Date.now()}.png`,
      filters: [{ name: 'PNG', extensions: ['png'] }],
    })
    if (filePath) {
      const { writeBinaryFile } = await import('@tauri-apps/plugin-fs')
      await writeBinaryFile(filePath, uint8Array)
    }
  }, 'image/png')
}

function loadFile(filePath: string) {
  if (!videoRef.value || !filePath) return
  videoRef.value.src = serveUrl(filePath)
  videoRef.value.load()
  videoRef.value.play().catch(() => {})
  document.title = filePath.split(/[\\/]/).pop() || 'Koru 视频播放器'
}

watch(() => videoRef.value?.paused, (paused) => {
  isPlaying.value = !paused
})

onMounted(() => {
  const fp = getFilePathFromUrl()
  if (fp) loadFile(fp)
  window.addEventListener('keydown', onKeyDown)
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeyDown)
  clearTimeout(hideTimer)
})

// Listen for hot-swap events when window is reused
listen<string>('video-player-load-file', (event) => {
  loadFile(event.payload)
})
</script>

<template>
  <div
    class="video-player"
    @mousemove="onMouseMove"
    @mouseleave="onMouseLeave"
    @dblclick="toggleFullscreen"
  >
    <video
      ref="videoRef"
      class="video-element"
      preload="metadata"
      @timeupdate="onTimeUpdate"
      @loadedmetadata="onLoadedMetadata"
      @play="onPlay"
      @pause="onPause"
      @ended="onEnded"
    />
    <VideoControls
      v-show="showControls"
      :is-playing="isPlaying"
      :current-time="currentTime"
      :duration="duration"
      :volume="volume"
      :is-muted="isMuted"
      :playback-rate="playbackRate"
      :is-fullscreen="isFullscreen"
      @toggle-play="togglePlay"
      @seek="seek"
      @set-volume="setVolume"
      @set-playback-rate="setPlaybackRate"
      @toggle-mute="toggleMute"
      @toggle-fullscreen="toggleFullscreen"
      @screenshot="takeScreenshot"
    />
  </div>
</template>

<style scoped>
.video-player {
  width: 100vw;
  height: 100vh;
  background: #000;
  position: relative;
  overflow: hidden;
  cursor: default;
}

.video-player:hover {
  cursor: default;
}

.video-element {
  width: 100%;
  height: 100%;
  object-fit: contain;
  display: block;
}
</style>
```

- [ ] **Step 2: Verify video playback works**

Run: `pnpm dev`, right-click a completed mp4 file → "播放视频".
Expected: Video plays in a new 960x600 window. Space pauses/resumes. Arrow keys seek. Volume keys adjust volume.

- [ ] **Step 3: Commit**

```bash
git add src/components/video-player/VideoPlayerWindow.vue
git commit -m "feat: implement VideoPlayerWindow with basic video playback"
```

---

### Task 5: VideoControls Component

**Files:**
- Create: `src/components/video-player/VideoControls.vue`

**Interfaces:**
- Consumes: isPlaying, currentTime, duration, volume, isMuted, playbackRate, isFullscreen (props)
- Produces: toggle-play, seek, set-volume, set-playback-rate, toggle-mute, toggle-fullscreen, screenshot (emits)

- [ ] **Step 1: Create VideoControls.vue**

Create `src/components/video-player/VideoControls.vue`:

```vue
<script setup lang="ts">
import { computed } from 'vue'

const props = defineProps<{
  isPlaying: boolean
  currentTime: number
  duration: number
  volume: number
  isMuted: boolean
  playbackRate: number
  isFullscreen: boolean
}>()

const emit = defineEmits<{
  togglePlay: []
  seek: [time: number]
  setVolume: [volume: number]
  setPlaybackRate: [rate: number]
  toggleMute: []
  toggleFullscreen: []
  screenshot: []
}>()

const speedOptions = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0]

const formattedCurrentTime = computed(() => formatTime(props.currentTime))
const formattedDuration = computed(() => formatTime(props.duration))

function formatTime(seconds: number): string {
  if (!seconds || isNaN(seconds)) return '0:00'
  const m = Math.floor(seconds / 60)
  const s = Math.floor(seconds % 60)
  return `${m}:${s.toString().padStart(2, '0')}`
}

function onProgressClick(e: MouseEvent) {
  const rect = (e.target as HTMLElement).getBoundingClientRect()
  const ratio = (e.clientX - rect.left) / rect.width
  emit('seek', ratio * props.duration)
}

function onProgressDrag(e: MouseEvent) {
  const target = e.target as HTMLElement
  const rect = target.getBoundingClientRect()
  const onMove = (ev: MouseEvent) => {
    const ratio = Math.max(0, Math.min(1, (ev.clientX - rect.left) / rect.width))
    emit('seek', ratio * props.duration)
  }
  const onUp = () => {
    document.removeEventListener('mousemove', onMove)
    document.removeEventListener('mouseup', onUp)
  }
  document.addEventListener('mousemove', onMove)
  document.addEventListener('mouseup', onUp)
}

function cycleSpeed() {
  const idx = speedOptions.indexOf(props.playbackRate)
  const next = (idx + 1) % speedOptions.length
  emit('setPlaybackRate', speedOptions[next])
}
</script>

<template>
  <div class="video-controls">
    <div class="progress-bar" @mousedown="onProgressClick">
      <div class="progress-filled" :style="{ width: (duration ? (currentTime / duration) * 100 : 0) + '%' }" />
      <div class="progress-handle" :style="{ left: (duration ? (currentTime / duration) * 100 : 0) + '%' }" @mousedown.stop="onProgressDrag" />
    </div>

    <div class="controls-row">
      <div class="controls-left">
        <button class="ctrl-btn" @click="emit('togglePlay')">
          <svg v-if="!isPlaying" width="20" height="20" viewBox="0 0 24 24" fill="white"><polygon points="6,3 20,12 6,21" /></svg>
          <svg v-else width="20" height="20" viewBox="0 0 24 24" fill="white"><rect x="5" y="3" width="4" height="18" /><rect x="15" y="3" width="4" height="18" /></svg>
        </button>

        <span class="time-display">{{ formattedCurrentTime }} / {{ formattedDuration }}</span>

        <button class="ctrl-btn" @click="emit('toggleMute')">
          <svg v-if="isMuted || volume === 0" width="18" height="18" viewBox="0 0 24 24" fill="white">
            <polygon points="11,5 6,9 2,9 2,15 6,15 11,19" />
            <line x1="23" y1="9" x2="17" y2="15" stroke="white" stroke-width="2" />
            <line x1="17" y1="9" x2="23" y2="15" stroke="white" stroke-width="2" />
          </svg>
          <svg v-else width="18" height="18" viewBox="0 0 24 24" fill="white">
            <polygon points="11,5 6,9 2,9 2,15 6,15 11,19" />
            <path d="M15.5 8.5c.8.8 1.2 1.9 1.2 3s-.4 2.2-1.2 3" stroke="white" fill="none" stroke-width="2" />
            <path d="M18 6c1.5 1.5 2.3 3.5 2.3 5.6S19.5 15.5 18 17" stroke="white" fill="none" stroke-width="2" />
          </svg>
        </button>

        <input
          type="range"
          class="volume-slider"
          min="0"
          max="1"
          step="0.01"
          :value="isMuted ? 0 : volume"
          @input="emit('setVolume', parseFloat(($event.target as HTMLInputElement).value))"
        />
      </div>

      <div class="controls-right">
        <button class="ctrl-btn speed-btn" @click="cycleSpeed">
          {{ playbackRate }}x
        </button>

        <button class="ctrl-btn" title="截图 (C)" @click="emit('screenshot')">
          <svg width="18" height="18" viewBox="0 0 24 24" fill="white">
            <rect x="2" y="5" width="20" height="15" rx="2" stroke="white" fill="none" stroke-width="2" />
            <circle cx="12" cy="13" r="4" stroke="white" fill="none" stroke-width="2" />
          </svg>
        </button>

        <button class="ctrl-btn" title="全屏 (F)" @click="emit('toggleFullscreen')">
          <svg width="18" height="18" viewBox="0 0 24 24" fill="white">
            <polyline points="15,3 21,3 21,9" stroke="white" fill="none" stroke-width="2" />
            <polyline points="9,21 3,21 3,15" stroke="white" fill="none" stroke-width="2" />
            <polyline points="21,15 21,21 15,21" stroke="white" fill="none" stroke-width="2" />
            <polyline points="3,9 3,3 9,3" stroke="white" fill="none" stroke-width="2" />
          </svg>
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.video-controls {
  position: absolute;
  bottom: 0;
  left: 0;
  right: 0;
  background: linear-gradient(transparent, rgba(0,0,0,0.85));
  padding: 12px 16px 10px;
  transition: opacity 0.3s;
}

.progress-bar {
  width: 100%;
  height: 4px;
  background: rgba(255,255,255,0.2);
  border-radius: 2px;
  cursor: pointer;
  position: relative;
  margin-bottom: 8px;
}

.progress-bar:hover {
  height: 6px;
}

.progress-filled {
  height: 100%;
  background: #7c5cff;
  border-radius: 2px;
  pointer-events: none;
}

.progress-handle {
  width: 12px;
  height: 12px;
  background: #7c5cff;
  border-radius: 50%;
  position: absolute;
  top: 50%;
  transform: translate(-50%, -50%);
  opacity: 0;
  transition: opacity 0.2s;
}

.progress-bar:hover .progress-handle {
  opacity: 1;
}

.controls-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.controls-left, .controls-right {
  display: flex;
  align-items: center;
  gap: 10px;
}

.ctrl-btn {
  background: none;
  border: none;
  cursor: pointer;
  padding: 4px;
  display: flex;
  align-items: center;
  justify-content: center;
  opacity: 0.85;
  transition: opacity 0.2s;
}

.ctrl-btn:hover {
  opacity: 1;
}

.time-display {
  color: #e0e0e0;
  font-size: 13px;
  font-variant-numeric: tabular-nums;
}

.volume-slider {
  width: 80px;
  height: 4px;
  -webkit-appearance: none;
  appearance: none;
  background: rgba(255,255,255,0.2);
  border-radius: 2px;
  outline: none;
  cursor: pointer;
}

.volume-slider::-webkit-slider-thumb {
  -webkit-appearance: none;
  width: 12px;
  height: 12px;
  border-radius: 50%;
  background: #fff;
  cursor: pointer;
}

.speed-btn {
  color: #e0e0e0;
  font-size: 13px;
  padding: 4px 8px;
}
</style>
```

- [ ] **Step 2: Verify controls render and work**

Run: `pnpm dev`, open video player.
Expected: Control bar appears at bottom. Play/pause, progress, volume, speed, screenshot, fullscreen buttons all visible and functional.

- [ ] **Step 3: Commit**

```bash
git add src/components/video-player/VideoControls.vue
git commit -m "feat: add VideoControls component with all control buttons"
```

---

### Task 6: Subtitle Support

**Files:**
- Modify: `src/components/video-player/VideoPlayerWindow.vue`
- Create: `src/components/video-player/SubtitleTrack.vue`

**Interfaces:**
- Consumes: task's `subtitle_urls` and `subtitle_langs` fields, serve endpoint
- Produces: Subtitle track selection, `<track>` element rendering

- [ ] **Step 1: Create SubtitleTrack.vue**

Create `src/components/video-player/SubtitleTrack.vue`:

```vue
<script setup lang="ts">
export interface SubtitleOption {
  lang: string
  url: string
}

defineProps<{
  subtitles: SubtitleOption[]
  activeSubtitle: string | null
}>()

const emit = defineEmits<{
  select: [lang: string | null]
}>()
</script>

<template>
  <div class="subtitle-menu">
    <button
      class="subtitle-item"
      :class="{ active: activeSubtitle === null }"
      @click="emit('select', null)"
    >
      关闭字幕
    </button>
    <button
      v-for="sub in subtitles"
      :key="sub.lang"
      class="subtitle-item"
      :class="{ active: activeSubtitle === sub.lang }"
      @click="emit('select', sub.lang)"
    >
      {{ sub.lang }}
    </button>
  </div>
</template>

<style scoped>
.subtitle-menu {
  position: absolute;
  bottom: 60px;
  right: 16px;
  background: rgba(30, 30, 50, 0.95);
  border-radius: 8px;
  padding: 6px;
  min-width: 120px;
  z-index: 10;
  box-shadow: 0 4px 12px rgba(0,0,0,0.5);
}

.subtitle-item {
  display: block;
  width: 100%;
  padding: 8px 12px;
  background: none;
  border: none;
  color: #e0e0e0;
  text-align: left;
  cursor: pointer;
  border-radius: 4px;
  font-size: 13px;
  transition: background 0.15s;
}

.subtitle-item:hover {
  background: rgba(255,255,255,0.1);
}

.subtitle-item.active {
  color: #7c5cff;
  font-weight: 600;
}
</style>
```

- [ ] **Step 2: Add subtitle support to VideoPlayerWindow.vue**

Add to the `<script setup>` section of `VideoPlayerWindow.vue`, after the existing state variables:

```ts
const subtitles = ref<{ lang: string; url: string }[]>([])
const activeSubtitle = ref<string | null>(null)
const showSubtitleMenu = ref(false)
```

Add a function to parse subtitles from query params:

```ts
function getSubtitlesFromUrl(): { lang: string; url: string }[] {
  const params = new URLSearchParams(window.location.search)
  const subs = params.get('subtitles')
  if (!subs) return []
  try {
    return JSON.parse(decodeURIComponent(subs))
  } catch {
    return []
  }
}
```

In `onMounted`, after `loadFile(fp)`, add:

```ts
subtitles.value = getSubtitlesFromUrl()
```

Add subtitle selection handler:

```ts
function selectSubtitle(lang: string | null) {
  activeSubtitle.value = lang
  showSubtitleMenu.value = false
  if (!videoRef.value) return
  // Remove existing tracks
  while (videoRef.value.firstChild) {
    videoRef.value.removeChild(videoRef.value.firstChild)
  }
  if (lang) {
    const sub = subtitles.value.find(s => s.lang === lang)
    if (sub) {
      const track = document.createElement('track')
      track.kind = 'subtitles'
      track.src = sub.url
      track.srclang = sub.lang
      track.label = sub.lang
      track.default = true
      videoRef.value.appendChild(track)
    }
  }
}
```

In the template, add subtitle menu toggle button to VideoControls and the SubtitleTrack component:

```html
<VideoControls ... />
<SubtitleTrack
  v-if="showSubtitleMenu"
  :subtitles="subtitles"
  :active-subtitle="activeSubtitle"
  @select="selectSubtitle"
/>
```

Add a subtitle toggle method and pass it as a prop to VideoControls:

```ts
function toggleSubtitleMenu() {
  showSubtitleMenu.value = !showSubtitleMenu.value
}
```

- [ ] **Step 3: Verify subtitle loading**

Run: `pnpm dev`, open a video that has associated subtitles.
Expected: Subtitle menu button visible. Selecting a subtitle track overlays text on video.

- [ ] **Step 4: Commit**

```bash
git add src/components/video-player/VideoPlayerWindow.vue src/components/video-player/SubtitleTrack.vue
git commit -m "feat: add subtitle track support to video player"
```

---

### Task 7: PiP (Picture-in-Picture) Support

**Files:**
- Modify: `src/components/video-player/VideoPlayerWindow.vue`
- Modify: `src/components/video-player/VideoControls.vue`

**Interfaces:**
- Consumes: `video.requestPictureInPicture()` browser API
- Produces: PiP toggle button, floating mini player

- [ ] **Step 1: Add PiP to VideoPlayerWindow.vue**

Add to the `<script setup>` section:

```ts
const isPiP = ref(false)

async function togglePiP() {
  if (!videoRef.value) return
  try {
    if (isPiP.value) {
      await document.exitPictureInPicture()
    } else {
      await videoRef.value.requestPictureInPicture()
    }
  } catch (err) {
    console.error('PiP failed:', err)
  }
}

onMounted(() => {
  if (videoRef.value) {
    videoRef.value.addEventListener('enterpictureinpicture', () => { isPiP.value = true })
    videoRef.value.addEventListener('leavepictureinpicture', () => { isPiP.value = false })
  }
})
```

Pass `isPiP` and `togglePiP` to VideoControls as props/emits.

- [ ] **Step 2: Add PiP button to VideoControls.vue**

Add `isPiP` prop and `togglePiP` emit to the component definition.

In the controls-right section, add before the fullscreen button:

```html
<button class="ctrl-btn" title="画中画" @click="emit('togglePiP')">
  <svg width="18" height="18" viewBox="0 0 24 24" fill="white">
    <rect x="2" y="3" width="20" height="14" rx="2" stroke="white" fill="none" stroke-width="2" />
    <rect x="11" y="11" width="10" height="7" rx="1" fill="white" opacity="0.8" />
  </svg>
</button>
```

- [ ] **Step 3: Verify PiP works**

Run: `pnpm dev`, open video player, click PiP button.
Expected: Video pops out to a floating mini window. Clicking it returns to main window.

- [ ] **Step 4: Commit**

```bash
git add src/components/video-player/VideoPlayerWindow.vue src/components/video-player/VideoControls.vue
git commit -m "feat: add picture-in-picture support to video player"
```

---

### Task 8: Keyboard Shortcut Hint Overlay

**Files:**
- Modify: `src/components/video-player/VideoPlayerWindow.vue`

**Interfaces:**
- Consumes: existing keydown handler
- Produces: Brief overlay showing shortcut hints on first play

- [ ] **Step 1: Add shortcut hint overlay**

This is a small UX polish. Add to `VideoPlayerWindow.vue` template, inside `.video-player`:

```html
<div v-if="showShortcuts" class="shortcuts-overlay" @click="showShortcuts = false">
  <div class="shortcuts-card">
    <div class="shortcut"><kbd>Space</kbd> 播放 / 暂停</div>
    <div class="shortcut"><kbd>← →</kbd> 快退 / 快进 5秒</div>
    <div class="shortcut"><kbd>↑ ↓</kbd> 音量增减</div>
    <div class="shortcut"><kbd>M</kbd> 静音</div>
    <div class="shortcut"><kbd>F</kbd> 全屏</div>
    <div class="shortcut"><kbd>C</kbd> 截图</div>
  </div>
</div>
```

Add state and auto-hide logic:

```ts
const showShortcuts = ref(true)
onMounted(() => {
  setTimeout(() => { showShortcuts.value = false }, 4000)
})
```

Add minimal scoped CSS:

```css
.shortcuts-overlay {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  background: rgba(0,0,0,0.5);
  z-index: 20;
  animation: fadeInOut 4s forwards;
}
.shortcuts-card {
  background: rgba(30,30,50,0.9);
  border-radius: 12px;
  padding: 20px 28px;
  color: #e0e0e0;
  font-size: 14px;
  line-height: 2;
}
.shortcut kbd {
  background: rgba(255,255,255,0.15);
  padding: 2px 8px;
  border-radius: 4px;
  font-family: monospace;
  margin-right: 8px;
}
@keyframes fadeInOut {
  0% { opacity: 0; }
  10% { opacity: 1; }
  80% { opacity: 1; }
  100% { opacity: 0; pointer-events: none; }
}
```

- [ ] **Step 2: Verify shortcut overlay appears**

Run: `pnpm dev`, open video player.
Expected: Shortcut hints appear briefly on first load, then fade away.

- [ ] **Step 3: Commit**

```bash
git add src/components/video-player/VideoPlayerWindow.vue
git commit -m "feat: add keyboard shortcut hint overlay to video player"
```

---

### Task 9: Polish — Error Handling and Edge Cases

**Files:**
- Modify: `src/components/video-player/VideoPlayerWindow.vue`

**Interfaces:**
- Consumes: video error events
- Produces: User-visible error states

- [ ] **Step 1: Add error handling**

Add to VideoPlayerWindow.vue `<script setup>`:

```ts
const errorMsg = ref('')

function onVideoError() {
  if (!videoRef.value) return
  const error = videoRef.value.error
  if (error) {
    errorMsg.value = `播放失败 (${error.code}): ${
      error.code === 1 ? '加载被中断' :
      error.code === 2 ? '网络错误' :
      error.code === 3 ? '解码失败' :
      error.code === 4 ? '格式不支持' : '未知错误'
    }`
  }
}
```

Add `@error="onVideoError"` to the `<video>` element.

Add error display in template:

```html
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
```

Add scoped CSS:

```css
.error-overlay {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  background: rgba(0,0,0,0.7);
  z-index: 20;
  cursor: pointer;
}
.error-card {
  text-align: center;
  color: #e0e0e0;
}
.error-text {
  margin-top: 12px;
  font-size: 14px;
}
```

- [ ] **Step 2: Commit**

```bash
git add src/components/video-player/VideoPlayerWindow.vue
git commit -m "feat: add error handling to video player"
```

---

## Final Verification

After all tasks are complete:

1. Run `pnpm dev`
2. Right-click a completed mp4/mkv/webm in the download list → "播放视频"
3. Verify: video plays, controls work, fullscreen toggles, PiP works, screenshot saves, subtitles load (if available)
4. Run `cd src-tauri && cargo build` to verify Rust compiles

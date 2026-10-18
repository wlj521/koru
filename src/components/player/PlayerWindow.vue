<script setup lang="ts">
import { ref, onMounted, onBeforeUnmount, watch } from 'vue'
import { usePlayerStore } from '../../stores/player'
import { serveUrlFor } from '../../composables/useApiCredentials'
import { read as jsmediatagsRead } from 'jsmediatags'
import ProgressBar from './ProgressBar.vue'
import PlayerControls from './PlayerControls.vue'
import PlaylistPanel from './PlaylistPanel.vue'

const store = usePlayerStore()
const audioRef = ref<HTMLAudioElement>()
/** 播放失败时给用户看的提示。原先只打 console，窗口里一片空白看不出原因。 */
const playbackError = ref('')

function getFilePathFromUrl(): string {
  return new URLSearchParams(window.location.search).get('file') || ''
}

function parseLRC(lrc: string) {
  return lrc.split('\n').map(line => {
    const m = /\[(\d{2}):(\d{2})\.(\d{2,3})\](.*)/.exec(line)
    if (!m) return null
    const time = parseInt(m[1]) * 60 + parseInt(m[2]) + parseInt(m[3]) / (m[3].length === 3 ? 1000 : 100)
    return { time, text: m[4].trim() }
  }).filter((l): l is { time: number; text: string } => l !== null).sort((a, b) => a.time - b.time)
}

async function loadID3(filePath: string) {
  // jsmediatags 走 XHR，同样要带令牌才能通过 /serve 的鉴权
  const url = await serveUrlFor(filePath)
  jsmediatagsRead(url, {
    onSuccess: (tag: any) => {
      const t = tag.tags
      const meta: Record<string, any> = {}
      if (t.title) meta.title = t.title
      if (t.artist) meta.artist = t.artist
      if (t.album) meta.album = t.album
      if (t.picture) {
        const { data, format } = t.picture
        meta.coverUrl = 'data:' + format + ';base64,' + btoa(data.reduce((a: string, b: number) => a + String.fromCharCode(b), ''))
      }
      if (t.lyrics) meta.lyrics = parseLRC(t.lyrics)
      store.setMetadata(meta)
    },
    onError: (error: unknown) => {
      // 无封面/无歌词是常态，不打断播放；但别再静默吞掉，便于排查 ID3 解析问题。
      console.warn('[koru] ID3 读取失败:', error)
    },
  })
}

function onTimeUpdate() { if (audioRef.value) store.updateCurrentTime(audioRef.value.currentTime) }
function onLoadedMetadata() {
  if (!audioRef.value) return
  store.duration = audioRef.value.duration
  // 能加载元数据说明文件可读，清掉上一次切换留下的错误
  playbackError.value = ''
}
function onEnded() {
  if (store.repeatMode === 'one') {
    store.seek(0)
    store.play()
    return
  }
  if (
    store.repeatMode === 'all'
    || store.repeatMode === 'shuffle'
    || store.currentIndex < store.playlist.length - 1
  ) {
    store.nextTrack()
    return
  }
  store.pause()
}
/** `<audio>` 的 MediaError.code → 用户看得懂的原因。 */
function describeAudioError(code: number | undefined): string {
  switch (code) {
    case 1: return '播放被中断，请重试'
    case 2: return '无法读取文件：本地服务连接中断'
    case 3: return '无法解码：这个音频格式不受支持'
    case 4: return '无法播放：文件不可用（可能尚未下载完成，或已被移动/删除）'
    default: return '播放失败'
  }
}

function onPlayError(e: Event) {
  const audio = e.target as HTMLAudioElement
  playbackError.value = describeAudioError(audio.error?.code)
  console.error('[Koru Player]', audio.error?.code, audio.error?.message)
}
function onKeyDown(e: KeyboardEvent) {
  if (e.target instanceof HTMLInputElement) return
  switch (e.code) {
    case 'Space': e.preventDefault(); store.togglePlay(); break
    case 'ArrowLeft': e.preventDefault(); store.seek(Math.max(0, store.currentTime - 5)); break
    case 'ArrowRight': e.preventDefault(); store.seek(Math.min(store.duration, store.currentTime + 5)); break
    case 'ArrowUp': e.preventDefault(); store.setVolume(store.volume + 0.05); break
    case 'ArrowDown': e.preventDefault(); store.setVolume(store.volume - 0.05); break
    case 'KeyN': store.nextTrack(); break
    case 'KeyP': store.prevTrack(); break
    case 'KeyM': store.setVolume(store.volume > 0 ? 0 : 0.75); break
    case 'KeyS': store.cycleSpeed(); break
    case 'KeyR': store.cycleRepeat(); break
  }
}

watch(() => store.filePath, p => { if (p) void loadID3(p) })

onMounted(async () => {
  if (!audioRef.value) return
  store.setAudioElement(audioRef.value)
  store.setupListeners()
  audioRef.value.volume = store.volume
  const fp = getFilePathFromUrl()
  if (fp) { await store.loadPlaylist(); store.playFile(fp) }
  window.addEventListener('keydown', onKeyDown)
})
onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeyDown)
  store.teardownListeners()
  store.pause()
})
</script>

<template>
  <div class="player">
    <div class="player-main">
      <div class="art-section">
        <div class="art-wrapper" :class="{ playing: store.isPlaying }">
          <img v-if="store.coverUrl" :src="store.coverUrl" alt="" class="cover-img">
          <div v-else class="vinyl-container">
            <div class="vinyl">
              <div class="vinyl-center"></div>
            </div>
          </div>
        </div>
      </div>

      <div class="song-info">
        <div class="song-title">{{ store.title || '未知曲名' }}</div>
        <div class="song-artist" v-if="store.artist || store.album">
          {{ store.artist }}<template v-if="store.artist && store.album"> — </template>{{ store.album }}
        </div>
      </div>

      <div v-if="playbackError" class="playback-error" role="alert">{{ playbackError }}</div>

      <div class="lyrics-area" v-if="store.lyrics && store.lyrics.length > 0">
        <div class="lyrics-scroll">
          <div v-for="(line, idx) in store.lyrics" :key="idx" class="lyric-line" :class="{ active: idx === store.currentLyricIndex }">
            {{ line.text || '♪' }}
          </div>
        </div>
      </div>

      <ProgressBar :current-time="store.currentTime" :duration="store.duration" @seek="store.seek" />
      <PlayerControls />
    </div>
    <PlaylistPanel v-if="store.playlist.length > 0" />
  </div>
  <audio ref="audioRef" preload="auto" @timeupdate="onTimeUpdate" @loadedmetadata="onLoadedMetadata" @ended="onEnded" @error="onPlayError"></audio>
</template>

<style scoped>
.player {
  width: 100vw; height: 100vh;
  display: flex;
  background: var(--color-panel);
  overflow: hidden;
}
.player-main {
  flex: 1; min-width: 0;
  display: flex; flex-direction: column;
  align-items: center; justify-content: center;
  padding: 0 24px;
}
.art-section { padding: 24px 0 0; }
.art-wrapper {
  width: 170px; height: 170px; border-radius: 16px;
  background: var(--color-panel-strong, var(--color-panel));
  border: none;
  overflow: hidden; position: relative;
  box-shadow: 0 12px 40px var(--color-primary-soft);
  transition: box-shadow 0.3s ease;
}
.art-wrapper::before {
  content: ''; position: absolute; inset: -1px; border-radius: 17px; z-index: 1;
  background: linear-gradient(135deg, rgba(1,194,195,0.2), rgba(96,165,250,0.2));
  pointer-events: none; opacity: 0; transition: opacity 0.3s ease;
}
.art-wrapper.playing::before { opacity: 1; }
.art-wrapper.playing {
  box-shadow: 0 12px 40px var(--color-primary-soft), 0 0 0 1px transparent;
}
.art-wrapper.playing::after {
  content: ''; position: absolute; inset: -1px; border-radius: 17px; z-index: 2;
  background: var(--color-primary-gradient);
  pointer-events: none; opacity: 1; transition: opacity 0.3s ease;
  -webkit-mask: linear-gradient(#fff 0 0) content-box, linear-gradient(#fff 0 0);
  mask: linear-gradient(#fff 0 0) content-box, linear-gradient(#fff 0 0);
  -webkit-mask-composite: xor; mask-composite: exclude;
  padding: 2px;
}
.cover-img { width: 100%; height: 100%; object-fit: cover; }
.vinyl-container {
  width: 100%; height: 100%;
  display: flex; align-items: center; justify-content: center;
  background: linear-gradient(145deg, var(--color-panel), var(--color-panel-strong, var(--color-panel)));
}
.vinyl {
  width: 110px; height: 110px; border-radius: 50%;
  background: conic-gradient(from 0deg, #222, #333, #222, #333, #222, #333, #222);
  display: flex; align-items: center; justify-content: center;
  /* 纯 CSS 旋转：原先用 rAF 每帧写响应式 ref，会把整个播放器窗口（含歌词列表）
     按 60fps 重渲染一遍，暂停时也照转。animation-play-state 交给暂停/播放切换。 */
  animation: vinyl-spin 8s linear infinite;
  animation-play-state: paused;
}
.art-wrapper.playing .vinyl {
  animation-play-state: running;
}
@media (prefers-reduced-motion: reduce) {
  .vinyl { animation: none; }
}
@keyframes vinyl-spin {
  to { transform: rotate(360deg); }
}
[data-theme="wubai"] .vinyl {
  background: conic-gradient(from 0deg, #ccc, #ddd, #ccc, #ddd, #ccc, #ddd, #ccc);
}
.vinyl-center {
  width: 26px; height: 26px; border-radius: 50%;
  background: var(--color-primary-gradient);
  box-shadow: 0 0 16px var(--color-primary-soft);
  position: relative; z-index: 1;
}
.vinyl-center::after {
  content: ''; position: absolute;
  top: 50%; left: 50%; transform: translate(-50%,-50%);
  width: 6px; height: 6px; border-radius: 50%;
  background: var(--color-bg);
}
.song-info { text-align: center; margin-top: 16px; width: 100%; }
.song-title {
  font-size: 15px; font-weight: 600; color: var(--color-text);
  display: -webkit-box; -webkit-line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden;
}
.song-artist { font-size: 11px; color: var(--color-text-secondary); margin-top: 3px; }
.lyrics-area {
  flex: 1; width: 100%; overflow: hidden; margin-top: 12px; position: relative;
  mask-image: linear-gradient(transparent, black 15%, black 85%, transparent);
  -webkit-mask-image: linear-gradient(transparent, black 15%, black 85%, transparent);
}
.lyrics-scroll {
  height: 100%; overflow-y: auto; padding: 16px 0;
  display: flex; flex-direction: column; gap: 6px; align-items: center;
  scrollbar-width: none;
}
.lyrics-scroll::-webkit-scrollbar { display: none; }
.lyric-line {
  font-size: 13px; color: var(--color-text-muted); text-align: center;
  transition: all 0.3s ease; line-height: 1.5;
}
.lyric-line.active { color: var(--color-primary); font-size: 15px; font-weight: 500; }
.playback-error {
  margin-top: 10px;
  max-width: 100%;
  padding: 8px 12px;
  border-radius: 8px;
  border: 1px solid rgba(239, 68, 68, 0.35);
  background: rgba(239, 68, 68, 0.12);
  color: #ef4444;
  font-size: 12px;
  line-height: 1.5;
  text-align: center;
}
</style>

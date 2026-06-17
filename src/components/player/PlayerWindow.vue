<script setup lang="ts">
import { ref, onMounted, onBeforeUnmount, watch } from 'vue'
import { usePlayerStore } from '../../stores/player'
import { read as jsmediatagsRead } from 'jsmediatags'
import ProgressBar from './ProgressBar.vue'
import PlayerControls from './PlayerControls.vue'
import PlaylistPanel from './PlaylistPanel.vue'

const store = usePlayerStore()

const audioRef = ref<HTMLAudioElement>()
const coverRotation = ref(0)
let animFrame = 0

function getFilePathFromUrl(): string {
  const params = new URLSearchParams(window.location.search)
  return params.get('file') || ''
}

function parseLRC(lrc: string) {
  return lrc
    .split('\n')
    .map((line) => {
      const match = /\[(\d{2}):(\d{2})\.(\d{2,3})\](.*)/.exec(line)
      if (!match) return null
      const time =
        parseInt(match[1]) * 60 +
        parseInt(match[2]) +
        parseInt(match[3]) / (match[3].length === 3 ? 1000 : 100)
      return { time, text: match[4].trim() }
    })
    .filter((l): l is { time: number; text: string } => l !== null)
    .sort((a, b) => a.time - b.time)
}

function loadID3(filePath: string) {
  const url = 'http://127.0.0.1:17320/serve?path=' + encodeURIComponent(filePath)
  jsmediatagsRead(url, {
    onSuccess: (tag: any) => {
      const tags = tag.tags
      const meta: Record<string, any> = {}
      if (tags.title) meta.title = tags.title
      if (tags.artist) meta.artist = tags.artist
      if (tags.album) meta.album = tags.album
      if (tags.picture) {
        const { data, format } = tags.picture
        const base64 = data.reduce((acc: string, byte: number) => acc + String.fromCharCode(byte), '')
        meta.coverUrl = 'data:' + format + ';base64,' + btoa(base64)
      }
      if (tags.lyrics) {
        meta.lyrics = parseLRC(tags.lyrics)
      }
      store.setMetadata(meta)
    },
    onError: () => {},
  })
}

function onTimeUpdate() {
  if (audioRef.value) store.updateCurrentTime(audioRef.value.currentTime)
}

function onLoadedMetadata() {
  if (audioRef.value) store.duration = audioRef.value.duration
}

function onPlayError(e: Event) {
  const audio = e.target as HTMLAudioElement
  console.error('[Koru Player] Audio error:', audio.error?.code, audio.error?.message, 'src:', audio.src)
}

function onEnded() {
  if (store.repeatMode === 'one') {
    store.seek(0)
    store.play()
  } else if (store.repeatMode === 'all' || store.currentIndex < store.playlist.length - 1) {
    store.nextTrack()
  } else {
    store.pause()
  }
}

function animateVinyl() {
  if (store.isPlaying) coverRotation.value += 0.5
  animFrame = requestAnimationFrame(animateVinyl)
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

watch(() => store.filePath, (newPath) => { if (newPath) loadID3(newPath) })

onMounted(async () => {
  if (!audioRef.value) return
  store.setAudioElement(audioRef.value)
  store.setupListeners()
  audioRef.value.volume = store.volume
  const filePath = getFilePathFromUrl()
  if (filePath) {
    await store.loadPlaylist()
    store.playFile(filePath)
  }
  animFrame = requestAnimationFrame(animateVinyl)
  window.addEventListener('keydown', onKeyDown)
})

onBeforeUnmount(() => {
  cancelAnimationFrame(animFrame)
  window.removeEventListener('keydown', onKeyDown)
  store.pause()
})
</script>

<template>
  <div class="player-shell">
    <div class="now-playing glass">
      <div class="album-art" :class="{ playing: store.isPlaying }">
        <img v-if="store.coverUrl" :src="store.coverUrl" alt="Album Art" class="cover-image">
        <div v-else class="vinyl" :style="{ transform: 'rotate(' + coverRotation + 'deg)' }">
          <div class="vinyl-center"></div>
        </div>
      </div>
      <div class="song-info">
        <div class="song-title">{{ store.title || '未知道名' }}</div>
        <div class="song-artist" v-if="store.artist || store.album">
          {{ store.artist }}<template v-if="store.artist && store.album"> — </template>{{ store.album }}
        </div>
      </div>
      <div class="lyrics-area" v-if="store.lyrics && store.lyrics.length > 0">
        <div class="lyrics-scroll">
          <div v-for="(line, idx) in store.lyrics" :key="idx" class="lyric-line" :class="{ active: idx === store.currentLyricIndex }">
            {{ line.text || '♪' }}
          </div>
        </div>
      </div>
      <ProgressBar :current-time="store.currentTime" :duration="store.duration" @seek="store.seek" />
    </div>
    <PlaylistPanel v-if="store.playlist.length > 0" />
    <PlayerControls />
  </div>
  <audio ref="audioRef" preload="auto" @timeupdate="onTimeUpdate" @loadedmetadata="onLoadedMetadata" @ended="onEnded" @error="onPlayError"></audio>
</template>

<style scoped>
.player-shell {
  width: 100vw; height: 100vh; display: grid;
  grid-template-columns: 1fr 240px; grid-template-rows: 1fr auto;
  gap: 6px; padding: 6px;
}
.now-playing {
  grid-row: 1; grid-column: 1; display: flex; flex-direction: column;
  align-items: center; padding: 24px 32px 16px; position: relative; overflow: hidden;
}
.now-playing::before {
  content: ''; position: absolute; top: 10%; left: 50%; transform: translateX(-50%);
  width: 260px; height: 260px;
  background: radial-gradient(circle, rgba(96,165,250,0.1), transparent 70%); pointer-events: none;
}
.album-art {
  width: 170px; height: 170px; border-radius: 12px;
  background: linear-gradient(135deg, #1a1b2e, #1e2030);
  border: 1px solid rgba(255,255,255,0.08); display: flex; align-items: center;
  justify-content: center; position: relative; overflow: hidden; flex-shrink: 0;
  box-shadow: 0 8px 32px rgba(0,0,0,0.5);
}
.cover-image { width: 100%; height: 100%; object-fit: cover; }
.vinyl {
  width: 130px; height: 130px; border-radius: 50%;
  background: conic-gradient(from 0deg, #1a1b2e, #252838, #1a1b2e, #252838, #1a1b2e);
  display: flex; align-items: center; justify-content: center;
}
.vinyl-center {
  width: 30px; height: 30px; border-radius: 50%;
  background: linear-gradient(135deg, #60A5FA, #34D399);
  box-shadow: 0 0 12px rgba(96,165,250,0.3);
}
.song-info { text-align: center; margin-top: 16px; width: 100%; }
.song-title {
  font-size: 15px; font-weight: 600; color: var(--text, #F0F1F4);
  white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
}
.song-artist { font-size: 11px; color: var(--text-secondary, #A1A5B0); margin-top: 3px; }
.lyrics-area {
  flex: 1; width: 100%; overflow: hidden; margin-top: 12px; position: relative;
  mask-image: linear-gradient(transparent, black 15%, black 85%, transparent);
  -webkit-mask-image: linear-gradient(transparent, black 15%, black 85%, transparent);
}
.lyrics-scroll {
  height: 100%; overflow-y: auto; padding: 20px 0;
  display: flex; flex-direction: column; gap: 8px; align-items: center;
  scrollbar-width: none;
}
.lyrics-scroll::-webkit-scrollbar { display: none; }
.lyric-line {
  font-size: 13px; color: var(--text-muted, #5A5E6E); text-align: center;
  transition: all 0.3s ease; line-height: 1.5;
}
.lyric-line.active { color: var(--primary, #60A5FA); font-size: 15px; font-weight: 500; }
</style>

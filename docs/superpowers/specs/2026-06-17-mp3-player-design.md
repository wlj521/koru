# MP3 Player Design Spec

## Overview

Built-in audio player for Koru desktop app. Opens as a separate Tauri window when the user right-clicks an MP3 file on the desktop or selects an audio task from the download list.

## Goals

- Beautiful, native-feeling audio player that matches Koru's design language
- Support ID3 metadata: cover art, artist, album, embedded LRC lyrics
- Play all MP3/AAC/WAV/FLAC/OGG files downloaded through Koru
- Minimal dependencies: HTML5 `<audio>` + `jsmediatags` (ID3 parsing)

## Non-Goals (YAGNI)

- Online lyrics search (future enhancement)
- Equalizer / audio effects
- Streaming from URLs
- Queue management beyond download list
- Audio format conversion integration

## Architecture

### New Files

```
src-tauri/src/player/
  mod.rs          — module root
  commands.rs     — Tauri IPC commands

src/
  components/player/
    PlayerWindow.vue   — main player component
    PlayerControls.vue — play/pause/prev/next/shuffle/repeat
    ProgressBar.vue    — seekable progress bar
    LyricsPanel.vue    — synced lyrics display
    PlaylistPanel.vue  — audio task list
  stores/
    player.ts          — player state (Composition API Pinia)
```

### Modified Files

```
src-tauri/src/lib.rs          — register player commands + module
src-tauri/src/window.rs       — add open_player_window()
src/App.vue                   — add 'player' window mode routing
package.json                  — add jsmediatags dependency
```

### Rust Side

**`open_player_window(file_path: String)`** — Tauri command
- Creates a new `WebviewWindow` with label `"player"`
- Dimensions: 700x480, resizable, centered
- Passes `file_path` as URL query param: `index.html?mode=player&file=<encoded_path>`
- Uses same icon as other popup windows

**`list_audio_tasks()`** — Tauri command
- Queries SQLite for all completed tasks with audio extensions (`.mp3`, `.aac`, `.wav`, `.flac`, `.ogg`, `.m4a`)
- Returns `Vec<AudioTask>` with: `id`, `file_name`, `file_path`, `source`, `created_at`
- Sorted by `created_at DESC`

### Frontend Side

**Window routing** (`App.vue`):
```typescript
if (currentLabel === 'player') return 'player'
```

**PlayerWindow.vue** — self-contained component (like ToolsWindow):
- Reads `file_path` from URL query param on mount
- Creates `<audio>` element, sets `src` to `file://` path
- Parses ID3 tags via `jsmediatags` to extract: title, artist, album, cover art, lyrics
- Manages playback state: playing, currentTime, duration, volume, playbackRate
- Keyboard shortcuts: Space=play/pause, Left/Right=seek, Up/Down=volume

**Player State** (`player.ts` Pinia store):
```typescript
interface PlayerState {
  // Current track
  filePath: string
  title: string
  artist: string
  album: string
  coverUrl: string | null     // base64 data URL from ID3
  lyrics: LyricLine[] | null  // parsed LRC lines

  // Playback
  isPlaying: boolean
  currentTime: number
  duration: number
  volume: number              // 0-1
  playbackRate: number        // 0.5 | 1.0 | 1.5 | 2.0
  shuffle: boolean
  repeatMode: 'none' | 'all' | 'one'

  // Playlist
  playlist: AudioTask[]
  currentIndex: number
}
```

## UI Design

### Layout

```
┌──────────────────────────────────────────────────────┐
│                    Now Playing                        │
│           ┌──────────┐                               │
│           │  Cover   │      Lyrics Area              │
│           │  Art     │      (scrollable,             │
│           │  / Vinyl │       highlighted line)       │
│           └──────────┘                               │
│              Song Title                               │
│              Artist — Album                          │
│  1:23 ═══════════════════════════════════════ 4:12   │
├──────────────────────────────────────────────────────┤
│  1.0x    🔀   ⏮   ▶   ⏭   🔁        🔊 ═══       │
└──────────────────────────────────────────────────────┘
```

### Components

**Album Art Area** (left side, ~200x200):
- If cover art exists: display as rounded rectangle with subtle shadow
- If no cover art: show CSS vinyl disc animation (conic-gradient + spin keyframe)
- On play: vinyl spins; on pause: vinyl stops

**Lyrics Area** (right side of now-playing):
- Only shown when ID3 contains embedded LRC lyrics
- Parse LRC format: `[mm:ss.xx] Line text`
- Scroll to current line based on `audio.currentTime`
- Current line: primary color, larger font, smooth scroll transition
- Other lines: muted text
- If no lyrics: area hidden, album art centers

**Song Info**:
- Title: 16px, bold, primary text color
- Artist — Album: 12px, secondary text color
- Truncated with ellipsis if too long

**Progress Bar**:
- Full width, 4px height (6px on hover)
- Gradient fill (primary → teal)
- Thumb circle appears on hover (12px white dot with glow)
- Click/drag to seek
- Time display: monospace 10px, muted color

**Control Bar** (bottom, centered):
- Speed badge (left): click cycles 0.5x → 1.0x → 1.5x → 2.0x
- Center group: shuffle, prev, play/pause (44px gradient circle), next, repeat
- Volume (right): icon + horizontal slider

### Play Modes

| Mode | Icon | Behavior |
|------|------|----------|
| No repeat | arrow-right | Stop after last track |
| List repeat | loop | Loop entire playlist |
| Single repeat | loop + 1 | Loop current track |
| Shuffle | shuffle | Random next track |

### Keyboard Shortcuts

| Key | Action |
|-----|--------|
| Space | Play / Pause |
| ← / → | Seek -5s / +5s |
| ↑ / ↓ | Volume +5% / -5% |
| N | Next track |
| P | Previous track |
| M | Mute / Unmute |
| S | Cycle speed |
| R | Cycle repeat mode |

## ID3 Parsing

Using `jsmediatags` library (browser-side):

```typescript
import jsmediatags from 'jsmediatags'

jsmediatags.read(file, {
  onSuccess: (tag) => {
    const { title, artist, album } = tag.tags
    // Cover art
    if (tag.tags.picture) {
      const { data, format } = tag.tags.picture
      const base64 = btoa(data.reduce((acc, byte) => acc + String.fromCharCode(byte), ''))
      coverUrl = `data:${format};base64,${base64}`
    }
    // Lyrics (USLT frame)
    if (tag.tags.lyrics) {
      lyrics = parseLRC(tag.tags.lyrics)
    }
  }
})
```

### LRC Parser

```typescript
interface LyricLine { time: number; text: string }

function parseLRC(lrc: string): LyricLine[] {
  return lrc.split('\n')
    .map(line => {
      const match = /\[(\d{2}):(\d{2})\.(\d{2,3})\](.*)/.exec(line)
      if (!match) return null
      const time = parseInt(match[1]) * 60 + parseInt(match[2]) + parseInt(match[3]) / (match[3].length === 3 ? 1000 : 100)
      return { time, text: match[4].trim() }
    })
    .filter((l): l is LyricLine => l !== null)
    .sort((a, b) => a.time - b.time)
}
```

## Playlist

- Fetches all completed audio tasks from Rust backend via `list_audio_tasks()`
- Displays in a scrollable list (can be toggled visible/hidden)
- Each item: index, title (from filename), duration (from ffprobe or ID3)
- Active item highlighted with primary color
- Playing indicator: 3-bar animation
- Click to switch track

## Theming

- Full dark/light theme support via CSS variables (same tokens as main app)
- Glass panel background with blur
- Primary gradient for play button and progress fill
- Ambient glow effect behind album art (subtle radial gradient)

## Dependencies

| Package | Purpose | Size |
|---------|---------|------|
| `jsmediatags` | Parse ID3 tags (cover, lyrics, metadata) | ~30KB |

No Rust-side dependencies needed. Pure frontend + existing SQLite queries.

## Testing

- Play MP3 with embedded cover art → cover displays
- Play MP3 without cover art → vinyl animation displays
- Play MP3 with LRC lyrics → lyrics scroll in sync
- Play MP3 without lyrics → lyrics area hidden
- Play AAC/FLAC/WAV → playback works (no ID3 metadata for non-MP3)
- Volume slider → audio volume changes
- Speed control → playback rate changes
- Playlist navigation → tracks switch correctly
- Keyboard shortcuts → all shortcuts work
- Window close → audio stops, resources freed

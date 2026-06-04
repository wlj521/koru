# 浏览器下载拦截 + 右键菜单 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add IDM-style download interception and right-click context menu to the Chrome/Edge extension, backed by existing Tauri download confirmation flow.

**Architecture:** Extension's `chrome.downloads.onDeterminingFilename` intercepts browser downloads matching a configurable file type list. After confirming Tauri is healthy (`GET /health`), it cancels the browser download and POSTs to Tauri's existing `POST /download` endpoint, which opens a confirmation window. Right-click menu sends link URLs directly to Tauri. File types are managed via a new `file_types.rs` Rust module persisted to JSON.

**Tech Stack:** Chrome Extension MV3 (`chrome.downloads`, `chrome.contextMenus`, `chrome.notifications`), Tauri 2.x, Rust (axum HTTP API), Vue 3 (settings UI)

**Spec:** `docs/superpowers/specs/2026-06-04-browser-download-intercept-design.md`

---

### Task 1: Create `file_types.rs` Rust module

**Files:**
- Create: `src-tauri/src/file_types.rs`
- Modify: `src-tauri/src/lib.rs:6` (add `mod file_types`)

- [ ] **Step 1: Create `src-tauri/src/file_types.rs`**

```rust
use std::path::PathBuf;

/// IDM default file types
const DEFAULT_FILE_TYPES: &[&str] = &[
    "3gp", "7z", "aac", "ace", "aif", "apk", "arj", "asf", "avi",
    "bin", "bz2", "exe", "gz", "gzip", "img", "iso", "lzh",
    "m4a", "m4v", "mkv", "mov", "mp3", "mp4", "mpa", "mpe", "mpeg",
    "mpg", "msi", "msu", "ogg", "ogv", "pdf", "plj", "pps", "ppt",
    "qt", "r0*", "r1*", "ra", "rar", "rm", "rmvb", "sea", "sit",
    "sitx", "tar", "tif", "tiff", "wav", "wma", "wmv", "z", "zip",
];

/// Persistent storage structure
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct FileTypesConfig {
    pub file_types: Vec<String>,
    #[serde(default = "default_intercept_enabled")]
    pub intercept_enabled: bool,
}

fn default_intercept_enabled() -> bool {
    true
}

impl Default for FileTypesConfig {
    fn default() -> Self {
        Self {
            file_types: DEFAULT_FILE_TYPES.iter().map(|s| s.to_string()).collect(),
            intercept_enabled: true,
        }
    }
}

fn file_types_path() -> PathBuf {
    crate::video_tool_data_dir().join("file-types.json")
}

/// Load config from disk, or create with defaults on first run
pub fn load_config() -> FileTypesConfig {
    let path = file_types_path();
    if path.exists() {
        let data = std::fs::read_to_string(&path).unwrap_or_default();
        serde_json::from_str(&data).unwrap_or_default()
    } else {
        let config = FileTypesConfig::default();
        save_config(&config);
        config
    }
}

/// Save config to disk
pub fn save_config(config: &FileTypesConfig) {
    let path = file_types_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    if let Ok(json) = serde_json::to_string_pretty(config) {
        std::fs::write(path, json).ok();
    }
}
```

- [ ] **Step 2: Add `mod file_types` to `lib.rs`**

In `src-tauri/src/lib.rs`, add after line 6 (`mod task;`):

```rust
mod file_types;
```

- [ ] **Step 3: Verify it compiles**

Run: `cd src-tauri && cargo check`
Expected: Compiles without errors. `file_types_path()` calls the existing `video_tool_data_dir()` function (line 3154).

- [ ] **Step 4: Commit**

```bash
git add src-tauri/src/file_types.rs src-tauri/src/lib.rs
git commit -m "feat: add file_types module with IDM default file type list"
```

---

### Task 2: Add IPC commands for file type management

**Files:**
- Modify: `src-tauri/src/lib.rs` (add `get_file_types`, `save_file_types` commands + register them)

- [ ] **Step 1: Add IPC commands before `run()` function**

In `src-tauri/src/lib.rs`, add before line 3432 (`#[cfg_attr(mobile, ...)]`):

```rust
#[tauri::command]
fn get_file_types() -> crate::file_types::FileTypesConfig {
    crate::file_types::load_config()
}

#[tauri::command]
fn save_file_types(config: crate::file_types::FileTypesConfig) -> Result<(), String> {
    crate::file_types::save_config(&config);
    Ok(())
}
```

- [ ] **Step 2: Register commands in `invoke_handler`**

In `src-tauri/src/lib.rs`, at line 3476 (before the closing `]),` of `invoke_handler`), add:

```rust
            get_file_types,
            save_file_types,
```

The last few lines should now read:
```rust
            check_extension_update,
            open_user_guide,
            get_file_types,
            save_file_types,
        ])
```

- [ ] **Step 3: Verify it compiles**

Run: `cd src-tauri && cargo check`
Expected: Compiles without errors.

- [ ] **Step 4: Commit**

```bash
git add src-tauri/src/lib.rs
git commit -m "feat: add get_file_types/save_file_types IPC commands"
```

---

### Task 3: Add `GET /api/file-types` HTTP endpoint

**Files:**
- Modify: `src-tauri/src/api/server.rs` (add route + handler)

- [ ] **Step 1: Add route to the Router**

In `src-tauri/src/api/server.rs`, at line 56 (after `.route("/tasks", get(list_tasks))`), add:

```rust
        .route("/api/file-types", get(get_file_types))
```

- [ ] **Step 2: Add the handler function**

After the `health_check` function (after line 80), add:

```rust
async fn get_file_types() -> Json<serde_json::Value> {
    let config = crate::file_types::load_config();
    Json(serde_json::json!({
        "file_types": config.file_types,
        "intercept_enabled": config.intercept_enabled,
    }))
}
```

- [ ] **Step 3: Verify it compiles**

Run: `cd src-tauri && cargo check`
Expected: Compiles without errors.

- [ ] **Step 4: Commit**

```bash
git add src-tauri/src/api/server.rs
git commit -m "feat: add GET /api/file-types endpoint for extension sync"
```

---

### Task 4: Update extension manifest.json

**Files:**
- Modify: `extension/manifest.json`

- [ ] **Step 1: Add permissions**

In `extension/manifest.json`, replace line 7:

```json
  "permissions": ["storage", "nativeMessaging", "webRequest", "tabs"],
```

with:

```json
  "permissions": ["storage", "nativeMessaging", "webRequest", "tabs", "contextMenus", "downloads", "notifications"],
```

- [ ] **Step 2: Commit**

```bash
git add extension/manifest.json
git commit -m "feat: add contextMenus, downloads, notifications permissions to manifest"
```

---

### Task 5: Add utility functions to service.ts

**Files:**
- Modify: `extension/src/service.ts` (add utility functions after global variables section)

- [ ] **Step 1: Add constants and utilities after line 36**

In `extension/src/service.ts`, after line 36 (`let disabledHosts = new Set<string>()`), add:

```typescript
// ===== Download intercept: file types + bypass =====
const DEFAULT_FILE_TYPES = [
  '3gp', '7z', 'aac', 'ace', 'aif', 'apk', 'arj', 'asf', 'avi',
  'bin', 'bz2', 'exe', 'gz', 'gzip', 'img', 'iso', 'lzh',
  'm4a', 'm4v', 'mkv', 'mov', 'mp3', 'mp4', 'mpa', 'mpe', 'mpeg',
  'mpg', 'msi', 'msu', 'ogg', 'ogv', 'pdf', 'plj', 'pps', 'ppt',
  'qt', 'r0*', 'r1*', 'ra', 'rar', 'rm', 'rmvb', 'sea', 'sit',
  'sitx', 'tar', 'tif', 'tiff', 'wav', 'wma', 'wmv', 'z', 'zip',
]
let cachedFileTypes: string[] = DEFAULT_FILE_TYPES
let interceptEnabled = true
const bypassUrls = new Map<string, number>()
const BYPASS_TTL = 30_000

function isBypassed(url: string): boolean {
  const expireAt = bypassUrls.get(url)
  if (expireAt === undefined) return false
  if (Date.now() > expireAt) {
    bypassUrls.delete(url)
    return false
  }
  bypassUrls.delete(url)
  return true
}

function extractExtension(filenameOrUrl: string): string {
  const filename = filenameOrUrl.replace(/\\/g, '/').split('/').pop() || ''
  const queryStripped = filename.split('?')[0]
  const dotIndex = queryStripped.lastIndexOf('.')
  if (dotIndex === -1) return ''
  return queryStripped.slice(dotIndex + 1).toLowerCase()
}

function isFileTypeMatch(ext: string, fileTypes: string[]): boolean {
  if (!ext) return false
  const lower = ext.toLowerCase()
  for (const pattern of fileTypes) {
    const p = pattern.toLowerCase()
    if (p.endsWith('*')) {
      if (lower.startsWith(p.slice(0, -1))) return true
    } else if (lower === p) {
      return true
    }
  }
  return false
}

function extractFilename(item: chrome.downloads.DownloadItem): string | undefined {
  if (item.filename) {
    const parts = item.filename.replace(/\\/g, '/').split('/')
    const name = parts[parts.length - 1]
    if (name) return name
  }
  return extractFilenameFromUrl(item.finalUrl || item.url)
}

function extractFilenameFromUrl(url: string): string | undefined {
  try {
    const pathname = new URL(url).pathname
    const segments = pathname.split('/')
    const last = segments[segments.length - 1]
    if (last && last.includes('.')) return decodeURIComponent(last)
  } catch {}
  return undefined
}

function inferFilenameFromLink(linkUrl: string, selectionText?: string): string | undefined {
  return extractFilenameFromUrl(linkUrl) || (selectionText && selectionText.trim().length < 200 ? selectionText.trim() : undefined)
}

async function checkTauriHealth(): Promise<boolean> {
  try {
    const controller = new AbortController()
    const timeout = setTimeout(() => controller.abort(), 1500)
    const resp = await fetch(`${DESKTOP_API}/health`, { signal: controller.signal })
    clearTimeout(timeout)
    return resp.ok
  } catch {
    return false
  }
}

function showNotification(title: string, message: string) {
  chrome.notifications.create({
    type: 'basic',
    iconUrl: chrome.runtime.getURL('tarui-extension-48.png'),
    title,
    message,
    priority: 2,
  })
}

async function syncFileTypes(): Promise<void> {
  try {
    const resp = await fetch(`${DESKTOP_API}/api/file-types`)
    if (resp.ok) {
      const data = await resp.json()
      cachedFileTypes = data.file_types || DEFAULT_FILE_TYPES
      interceptEnabled = data.intercept_enabled !== false
      await chrome.storage.local.set({
        fileTypes: cachedFileTypes,
        downloadInterceptEnabled: interceptEnabled,
      })
      return
    }
  } catch {}
  // Tauri unavailable, use cached or defaults
  const cached = await chrome.storage.local.get(['fileTypes', 'downloadInterceptEnabled'])
  cachedFileTypes = cached.fileTypes || DEFAULT_FILE_TYPES
  interceptEnabled = cached.downloadInterceptEnabled !== false
}
```

- [ ] **Step 2: Verify TypeScript compiles**

Run: `cd extension && npx tsc --noEmit`
Expected: No errors. If there are errors about `chrome.downloads` or `chrome.notifications` types, check that the `@types/chrome` package is up to date.

- [ ] **Step 3: Commit**

```bash
git add extension/src/service.ts
git commit -m "feat: add download intercept utility functions to service worker"
```

---

### Task 6: Add auto-intercept download listener

**Files:**
- Modify: `extension/src/service.ts` (add `onDeterminingFilename` listener + `handleDownloadIntercept` + `recoverBrowserDownload`)

- [ ] **Step 1: Add download intercept handlers**

In `extension/src/service.ts`, after the `syncFileTypes` function (added in Task 5), add:

```typescript
async function handleDownloadIntercept(item: chrome.downloads.DownloadItem) {
  const tauriAvailable = await checkTauriHealth()
  if (!tauriAvailable) return

  chrome.downloads.cancel(item.id)

  const referer = item.referrer || item.initiator || ''
  const body: Record<string, unknown> = {
    url: item.finalUrl || item.url,
    platform: 'browser',
  }
  const filename = extractFilename(item)
  if (filename) body.filename = filename
  if (item.mime) body.mimeType = item.mime
  if (referer) { body.pageUrl = referer; body.referer = referer }
  if (item.fileSize > 0) body.contentLength = item.fileSize

  let sent = false
  try {
    const resp = await fetch(`${DESKTOP_API}/download`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body),
    })
    sent = resp.ok
  } catch {
    sent = false
  }

  if (!sent) {
    recoverBrowserDownload(item)
  }
}

function recoverBrowserDownload(item: chrome.downloads.DownloadItem) {
  const url = item.finalUrl || item.url
  bypassUrls.set(url, Date.now() + BYPASS_TTL)
  chrome.downloads.download({
    url: url,
    filename: extractFilename(item),
  })
  showNotification(
    'VideoTool 下载接管失败',
    'Tauri 可能未正常运行，已恢复浏览器下载。请确保 VideoTool 正在运行。'
  )
}
```

- [ ] **Step 2: Register the `onDeterminingFilename` listener**

At the end of `service.ts` (after line 1007, the last function), add:

```typescript
// ===== Download intercept listener =====
chrome.downloads.onDeterminingFilename.addListener((item, suggest) => {
  if (isBypassed(item.finalUrl || item.url)) return
  if (!interceptEnabled) return

  const ext = extractExtension(item.filename || item.url)
  if (!isFileTypeMatch(ext, cachedFileTypes)) return

  handleDownloadIntercept(item)
}, { url: [{ schemes: ['http', 'https'] }] })
```

- [ ] **Step 3: Verify TypeScript compiles**

Run: `cd extension && npx tsc --noEmit`
Expected: No errors.

- [ ] **Step 4: Commit**

```bash
git add extension/src/service.ts
git commit -m "feat: add chrome.downloads.onDeterminingFilename auto-intercept"
```

---

### Task 7: Add right-click context menu

**Files:**
- Modify: `extension/src/service.ts` (add context menu registration + click handler)

- [ ] **Step 1: Register context menu in `onInstalled`**

In `extension/src/service.ts`, expand the existing `onInstalled` listener (line 850-852) to also register the context menu and sync file types:

Replace:
```typescript
chrome.runtime.onInstalled.addListener(() => {
  nativeHostUnavailable = false
})
```

With:
```typescript
chrome.runtime.onInstalled.addListener(() => {
  nativeHostUnavailable = false
  chrome.contextMenus.create({
    id: 'vt-download',
    title: 'VideoTool 下载',
    contexts: ['link'],
  })
  syncFileTypes()
})
```

- [ ] **Step 2: Add `onStartup` listener for file type sync**

After the `onInstalled` listener, add:

```typescript
chrome.runtime.onStartup.addListener(() => {
  syncFileTypes()
})
```

- [ ] **Step 3: Add context menu click handler**

After the `onStartup` listener, add:

```typescript
chrome.contextMenus.onClicked.addListener(async (info, tab) => {
  if (info.menuItemId !== 'vt-download') return
  const linkUrl = info.linkUrl
  if (!linkUrl) return

  const filename = inferFilenameFromLink(linkUrl, info.selectionText)
  const body: Record<string, unknown> = {
    url: linkUrl,
    platform: 'browser',
  }
  if (filename) body.filename = filename
  if (tab?.url) { body.pageUrl = tab.url; body.referer = tab.url }

  try {
    await fetch(`${DESKTOP_API}/download`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body),
    })
  } catch (e) {
    console.warn('[VideoTool] Failed to send download to Tauri:', e)
    showNotification('VideoTool 下载失败', '无法连接到 VideoTool，请确保应用正在运行。')
  }
})
```

- [ ] **Step 4: Add periodic file type sync**

After the context menu click handler, add:

```typescript
// Sync file types periodically (every 5 minutes)
chrome.alarms?.create?.('vt-sync-file-types', { periodInMinutes: 5 }) ?? undefined
chrome.alarms?.onAlarm?.addListener?.((alarm) => {
  if (alarm.name === 'vt-sync-file-types') syncFileTypes()
}) ?? undefined
```

> Note: `chrome.alarms` requires the `alarms` permission. If you don't want to add this permission, use a simpler approach: call `syncFileTypes()` inside the `onDeterminingFilename` listener on first fire (once flag). See Task 6 for where to add it.

- [ ] **Step 5: Verify TypeScript compiles**

Run: `cd extension && npx tsc --noEmit`
Expected: No errors.

- [ ] **Step 6: Commit**

```bash
git add extension/src/service.ts
git commit -m "feat: add right-click context menu and file type sync"
```

---

### Task 8: Build extension and test manually

**Files:**
- No file changes

- [ ] **Step 1: Build extension**

Run: `cd extension && pnpm build`
Expected: TypeScript compiles, `dist/` directory updated with `service.js` containing new code.

- [ ] **Step 2: Reload extension in Chrome**

1. Open `chrome://extensions/`
2. Find VideoTool extension
3. Click the reload button (circular arrow)

- [ ] **Step 3: Test right-click menu**

1. Navigate to any page with a link (e.g., a GitHub release page)
2. Right-click on any `<a>` link
3. Expected: "VideoTool 下载" appears in the context menu
4. Click it
5. Expected: If Tauri is running, the download confirmation dialog appears. If not, a notification appears.

- [ ] **Step 4: Test auto-intercept**

1. Ensure Tauri (`pnpm tauri dev`) is running
2. Navigate to a GitHub release page with an `.exe` or `.zip` file
3. Click the download link
4. Expected: Browser download starts briefly, gets canceled, Tauri confirmation window appears
5. Confirm the download in Tauri window
6. Expected: Download starts in Tauri

- [ ] **Step 5: Test Tauri not running**

1. Stop Tauri
2. Click an `.exe` download link
3. Expected: Browser download proceeds normally (not intercepted, since health check fails)
4. Right-click a link → "VideoTool 下载" → click
5. Expected: Notification appears saying "无法连接到 VideoTool"

- [ ] **Step 6: Commit if any fixes needed**

```bash
git add -A
git commit -m "fix: address issues found during manual testing"
```

---

### Task 9: Add file type settings UI to frontend

**Files:**
- Modify: `src/components/OptionsDialog.vue` (add file type management section)

- [ ] **Step 1: Read the full OptionsDialog component**

Read `src/components/OptionsDialog.vue` to understand its current structure and find the right insertion point for the file type management section.

- [ ] **Step 2: Add file type management state and methods**

In the `<script setup>` section of `OptionsDialog.vue`, add:

```typescript
// File type management
const fileTypes = ref<string[]>([])
const interceptEnabled = ref(true)
const newFileType = ref('')

async function loadFileTypes() {
  try {
    const config = await invoke<{ file_types: string[]; intercept_enabled: boolean }>('get_file_types')
    fileTypes.value = config.file_types
    interceptEnabled.value = config.intercept_enabled
  } catch (e) {
    console.error('Failed to load file types:', e)
  }
}

async function saveFileTypes() {
  try {
    await invoke('save_file_types', {
      config: { file_types: fileTypes.value, intercept_enabled: interceptEnabled.value },
    })
  } catch (e) {
    console.error('Failed to save file types:', e)
  }
}

function addFileType() {
  const ext = newFileType.value.trim().toLowerCase().replace(/^\./, '')
  if (!ext || fileTypes.value.includes(ext)) return
  fileTypes.value.push(ext)
  newFileType.value = ''
  saveFileTypes()
}

function removeFileType(index: number) {
  fileTypes.value.splice(index, 1)
  saveFileTypes()
}

function resetFileTypes() {
  fileTypes.value = [
    '3gp', '7z', 'aac', 'ace', 'aif', 'apk', 'arj', 'asf', 'avi',
    'bin', 'bz2', 'exe', 'gz', 'gzip', 'img', 'iso', 'lzh',
    'm4a', 'm4v', 'mkv', 'mov', 'mp3', 'mp4', 'mpa', 'mpe', 'mpeg',
    'mpg', 'msi', 'msu', 'ogg', 'ogv', 'pdf', 'plj', 'pps', 'ppt',
    'qt', 'r0*', 'r1*', 'ra', 'rar', 'rm', 'rmvb', 'sea', 'sit',
    'sitx', 'tar', 'tif', 'tiff', 'wav', 'wma', 'wmv', 'z', 'zip',
  ]
  saveFileTypes()
}

function toggleIntercept() {
  interceptEnabled.value = !interceptEnabled.value
  saveFileTypes()
}
```

Call `loadFileTypes()` in the existing `onMounted` or at component setup.

- [ ] **Step 3: Add file type management template**

In the `<template>` section, after the existing browser integration content, add a new section:

```html
<div class="option-section">
  <div class="section-header">
    <h3>下载拦截</h3>
  </div>
  <div class="intercept-toggle">
    <label class="toggle-label">
      <input type="checkbox" :checked="interceptEnabled" @change="toggleIntercept" />
      <span>启用浏览器下载自动拦截</span>
    </label>
  </div>
  <div class="file-types-header">
    <span>拦截的文件类型</span>
    <button class="btn-text" @click="resetFileTypes">恢复默认</button>
  </div>
  <div class="file-types-list">
    <span v-for="(ext, i) in fileTypes" :key="i" class="file-type-tag">
      {{ ext }}
      <button class="tag-remove" @click="removeFileType(i)">×</button>
    </span>
  </div>
  <div class="file-type-add">
    <input
      v-model="newFileType"
      placeholder="输入扩展名，如 exe"
      @keydown.enter="addFileType"
    />
    <button class="btn-small" @click="addFileType">添加</button>
  </div>
</div>
```

- [ ] **Step 4: Add styles for file type management**

In the `<style scoped>` section, add styles for `.file-types-list`, `.file-type-tag`, `.tag-remove`, `.file-type-add`, `.intercept-toggle`. Follow the existing CSS custom property pattern used in the component (e.g., `--color-panel`, `--color-border`, `--color-primary`, `--radius-md`).

- [ ] **Step 5: Verify frontend compiles**

Run: `npx vue-tsc --noEmit`
Expected: No type errors.

- [ ] **Step 6: Commit**

```bash
git add src/components/OptionsDialog.vue
git commit -m "feat: add file type management UI to OptionsDialog"
```

---

### Task 10: End-to-end verification

**Files:**
- No file changes

- [ ] **Step 1: Full build and launch**

Run: `pnpm tauri dev`
Expected: Tauri window opens. No compilation errors.

- [ ] **Step 2: Verify `GET /api/file-types` endpoint**

Run: `curl http://127.0.0.1:17320/api/file-types`
Expected: JSON response with `file_types` array (IDM defaults) and `intercept_enabled: true`.

- [ ] **Step 3: Verify file type settings UI**

1. Open Tauri window
2. Click "选项" button to open OptionsDialog
3. Expected: File type management section visible with default types listed
4. Try adding a new type (e.g., "apk")
5. Try removing a type
6. Try toggling the intercept switch off/on
7. Try "恢复默认"
8. Verify changes persist after closing and reopening the dialog

- [ ] **Step 4: Verify extension syncs file types**

1. Open Chrome DevTools on the extension's service worker (`chrome://extensions/` → "Service Worker" link)
2. In console, check `cachedFileTypes` or trigger `syncFileTypes()`
3. Expected: File types match what was set in the Tauri settings UI

- [ ] **Step 5: Verify right-click menu on GitHub**

1. Go to `https://github.com/nicehash/NiceHashQuickMiner/releases` (or any GitHub release page)
2. Right-click on a `.exe` download link
3. Expected: "VideoTool 下载" menu item appears
4. Click it
5. Expected: Tauri download confirmation window appears with the file info

- [ ] **Step 6: Verify auto-intercept on direct download**

1. With Tauri running, click a direct `.exe` download link
2. Expected: Browser download starts briefly → gets canceled → Tauri confirmation window appears
3. Confirm in Tauri
4. Expected: Download proceeds in Tauri with segmented downloading

- [ ] **Step 7: Verify fallback when Tauri is not running**

1. Stop Tauri
2. Click a `.exe` download link
3. Expected: Browser download proceeds normally (no interception)
4. Right-click → "VideoTool 下载"
5. Expected: Notification "无法连接到 VideoTool"

- [ ] **Step 8: Commit any fixes**

```bash
git add -A
git commit -m "fix: address end-to-end testing issues"
```

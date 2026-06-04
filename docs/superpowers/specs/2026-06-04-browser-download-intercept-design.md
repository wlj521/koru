# 浏览器下载拦截 + 右键菜单 设计文档

## 概述

为 Chrome/Edge 扩展添加 IDM 风格的文件下载拦截能力：
1. **自动拦截**：浏览器开始下载匹配文件类型时，VideoTool 自动接管，在 Tauri 窗口弹出下载确认对话框
2. **右键菜单**：在链接上右键 → VideoTool 菜单项，直接发送给 Tauri 下载
3. **文件类型管理**：桌面端管理拦截的文件类型列表和总开关，默认 IDM 文件类型列表，用户可自定义

**核心发现**：现有 `POST /download` 端点已实现完整的确认流程（`PendingDownload` → 确认窗口 → 用户确认后创建任务）。扩展只需调用此端点，无需新增后端确认 API。

---

## 架构

```
自动拦截（仅限浏览器实际开始的文件下载）:
Chrome/Edge 下载事件 ──→ Service Worker（同步检查文件类型 + 总开关）
                              ↓ 匹配
                         异步：GET /health（检查 Tauri 是否可用）
                              ↓ 可用
                         chrome.downloads.cancel()
                              ↓
                         POST http://127.0.0.1:17320/download
                              ↓
                         Tauri 打开确认窗口（已有流程，用户可改文件名）
                              ↓ 用户确认
                         confirm_pending_download() → 下载开始

右键菜单（任意链接，不限文件类型）:
右键 <a> 链接 ──→ Service Worker ──→ POST /download ──→ Tauri 确认窗口
                  （直接发送，不触发 chrome.downloads）

文件类型列表 + 总开关:
Tauri 设置页 ──(IPC)──→ 保存到 file-types.json
                        ↑
GET /api/file-types ←── Service Worker（启动时拉取，缓存到 chrome.storage.local）
```

**不新增后端下载 API**：复用现有 `POST /download` + `PendingDownload` + `open_download_request_window()` 流程。`platform` 字段使用 `'browser'` 值区分来源。

---

## 功能 1：右键菜单

### 行为

在任意 `<a>` 链接上右键，显示 VideoTool 菜单项（**不检查文件类型，不检查总开关**）：

| 链接类型 | 菜单行为 |
|---------|---------|
| 直接文件链接（URL 以 `.exe`、`.zip` 等结尾） | 直接 POST /download，Tauri 弹出确认窗口 |
| 页面链接（如 GitHub Release 页面） | 直接 POST /download（URL 给 Tauri，由 yt-dlp 解析） |

### 注册（Service Worker）

```typescript
chrome.runtime.onInstalled.addListener(() => {
  chrome.contextMenus.create({
    id: 'vt-download',
    title: 'VideoTool 下载',
    contexts: ['link']
  });
});
```

### 点击处理（Service Worker）

右键菜单点击时，**直接 POST /download 给 Tauri**，不经过 `chrome.downloads` API：

```typescript
chrome.contextMenus.onClicked.addListener(async (info, tab) => {
  if (info.menuItemId !== 'vt-download') return;
  const linkUrl = info.linkUrl;
  if (!linkUrl) return;

  const filename = inferFilenameFromLink(linkUrl, info.selectionText);

  await postToTauriDownload({
    url: linkUrl,
    filename: filename,
    platform: 'browser',
    pageUrl: tab?.url,
    referer: tab?.url,
  });
});
```

**不创建/取消浏览器下载**。用户点击右键菜单后，浏览器不会开始任何下载。Tauri 确认窗口弹出，用户确认后 Tauri 自己下载。

---

## 功能 2：自动拦截

### 能拦截什么

`chrome.downloads.onDeterminingFilename` 只在浏览器**实际开始下载**时触发。能拦截的场景：

- 点击 `.exe` / `.zip` / `.mp4` 等直接文件链接
- 服务器返回 `Content-Disposition: attachment` 的响应
- `<a href="..." download>` 标签触发的下载

**不能拦截**普通页面跳转（如 GitHub Release 页面本身、百度网盘页面）。这些场景由右键菜单覆盖。

### 核心原则

1. **先确认 Tauri 可用，再取消浏览器下载**。避免"取消了但没接住"导致下载丢失。
2. **`onDeterminingFilename` 必须同步回调**。异步逻辑放在单独函数中，不阻塞监听器。
3. **恢复下载时防循环**。用 `bypassUrls` 临时跳过表避免恢复的下载被再次拦截。

### 拦截流程

```
onDeterminingFilename（同步回调）
        ↓
  检查 bypassUrls → 跳过（临时放行的恢复下载）
  检查总开关 downloadInterceptEnabled → 关闭则不干预
  从 item.filename 或 URL 提取扩展名
  匹配文件类型列表？
    否 → 不干预
    是 → 调用异步 handleDownloadIntercept(item)

handleDownloadIntercept（异步）:
  GET /health（超时 1.5s）
    失败 → 不干预，浏览器正常下载
    成功 ↓
  chrome.downloads.cancel(item.id)
        ↓
  POST /download（带文件名、mimeType、URL、来源页）
    成功 → Tauri 弹出确认窗口
    失败 → 恢复浏览器下载（见下方）
```

### Service Worker 实现

```typescript
// ===== 防循环：cancel 后恢复的下载不重复拦截 =====
// key 用 finalUrl（已解析重定向），value 为过期时间戳
const bypassUrls = new Map<string, number>();
const BYPASS_TTL = 30_000; // 30 秒后自动过期

function isBypassed(url: string): boolean {
  const expireAt = bypassUrls.get(url);
  if (expireAt === undefined) return false;
  if (Date.now() > expireAt) {
    bypassUrls.delete(url);
    return false;
  }
  bypassUrls.delete(url);
  return true;
}

// ===== 同步监听器：不能 async =====
chrome.downloads.onDeterminingFilename.addListener((item, suggest) => {
  // 恢复的下载直接放行
  if (isBypassed(item.finalUrl || item.url)) return;

  // 总开关
  if (!interceptEnabled) return;

  // 文件类型检查（同步）
  const ext = extractExtension(item.filename || item.url);
  if (!isFileTypeMatch(ext, cachedFileTypes)) return;

  // 异步处理：健康检查 → cancel → POST → 失败恢复
  handleDownloadIntercept(item);
}, { url: [{ schemes: ['http', 'https'] }] });

// ===== 异步处理函数 =====
async function handleDownloadIntercept(item: chrome.downloads.DownloadItem) {
  // 1. 检查 Tauri 是否可用（带超时）
  const tauriAvailable = await checkTauriHealth();
  if (!tauriAvailable) return;  // 不可用 → 不干预，浏览器正常下载

  // 2. Tauri 可用，取消浏览器下载
  chrome.downloads.cancel(item.id);

  // 3. 发送给 Tauri
  const referer = item.referrer || item.initiator || '';
  const sent = await postToTauriDownload({
    url: item.finalUrl || item.url,
    filename: extractFilename(item),
    mimeType: item.mime || undefined,
    platform: 'browser',
    pageUrl: referer,
    referer: referer,
    contentLength: item.fileSize > 0 ? item.fileSize : undefined,
  });

  // 4. POST 失败 → 恢复浏览器下载
  if (!sent) {
    recoverBrowserDownload(item);
  }
}
```

### 失败恢复

cancel 后 `resume()` 不可靠。改为**重新触发浏览器下载**，并用 `bypassUrls` 防止再次拦截：

```typescript
function recoverBrowserDownload(item: chrome.downloads.DownloadItem) {
  const url = item.finalUrl || item.url;

  // 加入跳过表（key 用 finalUrl，30s 过期），防止重新下载被再次拦截
  bypassUrls.set(url, Date.now() + BYPASS_TTL);

  // 重新交给浏览器下载
  // 用 extractFilename() 提取纯文件名，避免 item.filename 含完整路径导致不合法
  chrome.downloads.download({
    url: url,
    filename: extractFilename(item),
  });

  // 显示通知提醒用户
  showNotification(
    'VideoTool 下载接管失败',
    'Tauri 可能未正常运行，已恢复浏览器下载。请确保 VideoTool 正在运行。'
  );
}
```

### `checkTauriHealth` 实现

```typescript
async function checkTauriHealth(): Promise<boolean> {
  try {
    const controller = new AbortController();
    const timeout = setTimeout(() => controller.abort(), 1500);
    const resp = await fetch('http://127.0.0.1:17320/health', {
      signal: controller.signal,
    });
    clearTimeout(timeout);
    return resp.ok;
  } catch {
    return false;
  }
}
```

### `postToTauriDownload` 实现

```typescript
interface TauriDownloadParams {
  url: string;
  filename?: string;
  mimeType?: string;
  platform?: string;
  pageUrl?: string;
  referer?: string;
  contentLength?: number;
}

async function postToTauriDownload(params: TauriDownloadParams): Promise<boolean> {
  const body: Record<string, unknown> = {
    url: params.url,
    platform: params.platform || 'browser',
  };
  if (params.filename) body.filename = params.filename;
  if (params.mimeType) body.mimeType = params.mimeType;
  if (params.pageUrl) body.pageUrl = params.pageUrl;
  if (params.referer) body.referer = params.referer;
  if (params.contentLength) body.contentLength = params.contentLength;

  try {
    const resp = await fetch('http://127.0.0.1:17320/download', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body),
    });
    return resp.ok;
  } catch {
    return false;
  }
}
```

### 总开关 + 通知

```typescript
// 总开关：缓存在 chrome.storage.local
let interceptEnabled = true;  // 默认开启

chrome.storage.local.get('downloadInterceptEnabled', (result) => {
  if (result.downloadInterceptEnabled === false) {
    interceptEnabled = false;
  }
});

// 通知（需要 notifications 权限）
function showNotification(title: string, message: string) {
  chrome.notifications.create({
    type: 'basic',
    iconUrl: chrome.runtime.getURL('icon-48.png'),
    title,
    message,
    priority: 2,
  });
}
```

---

## 功能 3：文件类型管理

### 后端

**持久化文件**：`%LOCALAPPDATA%/VideoTool/file-types.json`（与扩展数据同目录，使用 `video_tool_data_dir()` 函数获取路径）。

**`file_types.rs` 模块**：

```rust
use std::path::PathBuf;

const DEFAULT_FILE_TYPES: &[&str] = &[
    "3gp", "7z", "aac", "ace", "aif", "apk", "arj", "asf", "avi",
    "bin", "bz2", "exe", "gz", "gzip", "img", "iso", "lzh",
    "m4a", "m4v", "mkv", "mov", "mp3", "mp4", "mpa", "mpe", "mpeg",
    "mpg", "msi", "msu", "ogg", "ogv", "pdf", "plj", "pps", "ppt",
    "qt", "r0*", "r1*", "ra", "rar", "rm", "rmvb", "sea", "sit",
    "sitx", "tar", "tif", "tiff", "wav", "wma", "wmv", "z", "zip",
];

pub fn default_file_types() -> Vec<String> {
    DEFAULT_FILE_TYPES.iter().map(|s| s.to_string()).collect()
}

pub fn file_types_path() -> PathBuf {
    video_tool_data_dir().join("file-types.json")
}

pub fn load_file_types() -> Vec<String> {
    let path = file_types_path();
    if path.exists() {
        let data = std::fs::read_to_string(&path).unwrap_or_default();
        serde_json::from_str(&data).unwrap_or_else(|_| default_file_types())
    } else {
        let types = default_file_types();
        save_file_types(&types);
        types
    }
}

pub fn save_file_types(types: &[String]) {
    let path = file_types_path();
    let json = serde_json::to_string_pretty(types).unwrap();
    std::fs::write(path, json).ok();
}
```

**注意**：`file_types_path()` 直接调用已有的 `video_tool_data_dir()` 函数（`lib.rs:3154`），路径为 `%LOCALAPPDATA%/VideoTool`。不依赖 `AppState` 字段。

### HTTP API（只读）

`GET /api/file-types` — 供扩展拉取文件类型列表，只读：

```rust
async fn get_file_types() -> Json<serde_json::Value> {
    let types = crate::file_types::load_file_types();
    Json(serde_json::json!({ "file_types": types }))
}
```

### IPC 命令（读写，仅桌面前端使用）

```rust
#[tauri::command]
fn get_file_types() -> Vec<String> {
    crate::file_types::load_file_types()
}

#[tauri::command]
fn save_file_types(types: Vec<String>) -> Result<(), String> {
    crate::file_types::save_file_types(&types);
    Ok(())
}
```

文件类型管理只通过 Tauri 前端 IPC 修改。扩展通过 `GET /api/file-types` 拉取最新列表，HTTP API 不暴露写入端点。

### 前端（Tauri 设置页）

在 Tauri 桌面窗口的设置页面中新增"文件类型管理"模块：
- **总开关**：`downloadInterceptEnabled` 开关，关闭后不拦截任何浏览器下载
- 显示当前文件类型列表（每个类型一个 tag/chip）
- 支持添加新类型（输入框 + 添加按钮）
- 支持删除已有类型（tag 上的 x 按钮）
- 支持重置为默认值（"恢复默认"按钮）

总开关状态同样缓存到 `file-types.json`（或单独配置文件），扩展通过 `GET /api/file-types` 拉取时一起返回：

```rust
#[derive(Serialize)]
struct FileTypesResponse {
    file_types: Vec<String>,
    intercept_enabled: bool,
}
```

### 扩展同步

**Service Worker 启动时**：

```typescript
async function syncFileTypes(): Promise<void> {
  try {
    const resp = await fetch('http://127.0.0.1:17320/api/file-types');
    if (resp.ok) {
      const data = await resp.json();
      cachedFileTypes = data.file_types || DEFAULT_FILE_TYPES;
      interceptEnabled = data.intercept_enabled !== false;
      await chrome.storage.local.set({
        fileTypes: cachedFileTypes,
        downloadInterceptEnabled: interceptEnabled,
      });
      return;
    }
  } catch {}

  // Tauri 不可用，使用本地缓存或默认值
  const cached = await chrome.storage.local.get(['fileTypes', 'downloadInterceptEnabled']);
  cachedFileTypes = cached.fileTypes || DEFAULT_FILE_TYPES;
  interceptEnabled = cached.downloadInterceptEnabled !== false;
}
```

在 `onInstalled`、`onStartup`、以及定时任务（每 5 分钟）中调用 `syncFileTypes()`。

---

## 请求头限制

`chrome.downloads.onDeterminingFilename` 不提供 Cookie、Authorization 等请求头。`DownloadItem` 只包含：url, filename, fileSize, referrer, initiator, mimeType 等元数据。

**影响**：对于需要认证的下载（如私有仓库 release、需要登录的网盘），Tauri 后端可能因缺少认证信息而下载失败。

**当前处理**：
- 传递 `pageUrl`/`referer` 供 Tauri 后端作为 HTTP Referer 头
- 对于 GitHub release 等公开文件，无需认证，可正常下载
- POST 失败时恢复浏览器下载，用户不会丢失下载

**未来可扩展**：如需支持认证下载，可通过 `chrome.webRequest.onBeforeSendHeaders` 捕获请求头（需额外权限，MV3 中受限），这是独立的增强功能，不在本次范围内。

---

## 文件名提取

`onDeterminingFilename` 阶段的 `item.filename` 是浏览器根据 `Content-Disposition` 或 URL 解析的文件名，**大多数情况可靠**，但有时可能是临时名或浏览器猜测名。因此同时传递 `mimeType`，让用户在 Tauri 确认窗口中可修改文件名。

提取优先级：
1. `item.filename` — 浏览器解析的文件名（可能是带路径的完整路径）
2. `item.finalUrl || item.url` 的路径最后一段 — URL fallback
3. 未知 — 不设置文件名，Tauri 后端自行解析

```typescript
function extractFilename(item: chrome.downloads.DownloadItem): string | undefined {
  if (item.filename) {
    const parts = item.filename.replace(/\\/g, '/').split('/');
    const name = parts[parts.length - 1];
    if (name) return name;
  }
  return extractFilenameFromUrl(item.finalUrl || item.url);
}

function extractFilenameFromUrl(url: string): string | undefined {
  try {
    const pathname = new URL(url).pathname;
    const segments = pathname.split('/');
    const last = segments[segments.length - 1];
    if (last && last.includes('.')) return decodeURIComponent(last);
  } catch {}
  return undefined;
}

function extractExtension(filenameOrUrl: string): string {
  const filename = filenameOrUrl.replace(/\\/g, '/').split('/').pop() || '';
  const queryStripped = filename.split('?')[0];
  const dotIndex = queryStripped.lastIndexOf('.');
  if (dotIndex === -1) return '';
  return queryStripped.slice(dotIndex + 1).toLowerCase();
}
```

---

## 文件类型匹配

支持精确匹配和通配符前缀（`r0*`、`r1*` 匹配 `r00`、`r01`、`rar` 等）：

```typescript
function isFileTypeMatch(ext: string, fileTypes: string[]): boolean {
  if (!ext) return false;
  const lower = ext.toLowerCase();
  for (const pattern of fileTypes) {
    const p = pattern.toLowerCase();
    if (p.endsWith('*')) {
      if (lower.startsWith(p.slice(0, -1))) return true;
    } else if (lower === p) {
      return true;
    }
  }
  return false;
}
```

---

## 后端改动汇总

### 新增文件

| 文件 | 说明 |
|------|------|
| `src-tauri/src/file_types.rs` | 文件类型持久化模块，使用 `video_tool_data_dir()` 获取路径 |

### 修改文件

| 文件 | 变更 |
|------|------|
| `src-tauri/src/api/server.rs` | 新增 `GET /api/file-types` 路由 + handler |
| `src-tauri/src/lib.rs` | 新增 `mod file_types`；新增 `get_file_types`、`save_file_types` IPC 命令；注册到 `invoke_handler` |

### 不需要改动

- `Cargo.toml`：无新增依赖（`dirs_next`、`serde_json` 已存在）
- `AppState`：不需要添加字段。`file_types.rs` 直接调用 `video_tool_data_dir()` 获取路径
- 现有下载流程：`POST /download` + `PendingDownload` + 确认窗口已完整可用

---

## 扩展改动汇总

### manifest.json

```json
{
  "permissions": [
    "storage",
    "tabs",
    "contextMenus",
    "downloads",
    "notifications"
  ],
  "host_permissions": [
    "http://127.0.0.1:17320/*"
  ]
}
```

新增权限：`contextMenus`（右键菜单）、`downloads`（下载拦截）、`notifications`（失败通知）。
新增 `host_permissions`：本地 API 地址（否则 `fetch('http://127.0.0.1:17320/...')` 可能被浏览器限制）。

**注意**：`webRequest` 和 `nativeMessaging` 是原有权限，保留不变。本次不新增 `webRequestBlocking` 相关权限。

### service.ts 新增内容

1. **`syncFileTypes()`**：启动时从 Tauri `GET /api/file-types` 拉取文件类型列表和总开关状态，缓存到 `chrome.storage.local`
2. **`checkTauriHealth()`**：检查 Tauri 是否可用（带 1.5s 超时）
3. **`isFileTypeMatch(ext, fileTypes)`**：检查扩展名是否匹配文件类型列表（支持通配符）
4. **`extractFilename(item)`**：从 DownloadItem 提取文件名
5. **`extractExtension(filename)`**：从文件名/URL 提取扩展名
6. **`postToTauriDownload(params)`**：发送 POST /download，返回成功/失败
7. **`handleDownloadIntercept(item)`**：异步拦截处理（健康检查 → cancel → POST → 失败恢复）
8. **`recoverBrowserDownload(item)`**：POST 失败后恢复浏览器下载 + bypassUrls 防循环
9. **`bypassUrls`**：`Map<string, number>` 临时跳过表（key=`finalUrl`，value=过期时间戳，30s TTL），防恢复下载被再次拦截
10. **`contextMenus.create()`**：注册右键菜单
11. **`contextMenus.onClicked` 监听器**：直接 POST /download（不经 chrome.downloads）
12. **`showNotification(title, message)`**：显示通知
13. **总开关 + 文件类型缓存**：`interceptEnabled`、`cachedFileTypes` 变量及 `chrome.storage.local` 读写

---

## 边界情况

| 情况 | 处理方式 |
|------|---------|
| Tauri 未运行 | `checkTauriHealth()` 返回 false → 不取消浏览器下载，浏览器正常下载 |
| Tauri 在 POST 期间不可用 | cancel 后 POST 失败 → `recoverBrowserDownload()`：加入 `bypassUrls`，重新触发 `chrome.downloads.download()`，显示通知 |
| 恢复的下载再次触发监听器 | `bypassUrls`（Map + 30s 过期）以 `finalUrl` 为 key，命中则放行并删除，过期自动清理 |
| 下载 URL 需要认证（cookie） | 传递 `pageUrl` 作为 referer；公开文件（GitHub release）可正常下载；私有资源可能失败，会恢复浏览器下载 |
| 文件名来自无扩展名 URL（如 `/download?id=123`） | `item.filename` 通常已有 Content-Disposition 解析的文件名；Tauri 确认窗口允许用户改名 |
| `item.filename` 是临时名或猜测名 | 同时传 `mimeType` 和 `url`，Tauri 确认窗口允许用户修改 |
| 重复拦截（同一文件触发两次） | 不做去重，Tauri 确认窗口由用户判断是否重复 |
| 文件 URL 有重定向（302） | `chrome.downloads` 的 `finalUrl` 已解析最终 URL |
| 总开关关闭 | `interceptEnabled === false` → 直接跳过，不拦截 |
| 文件类型列表为空 | `isFileTypeMatch` 对所有扩展名返回 false，不拦截任何下载 |
| 扩展禁用状态（OFF） | 检查 `disabledHosts`，跳过拦截 |
| GitHub release 页面链接（不是直接文件链接） | 自动拦截无法触发（页面不开始下载）；右键菜单发送页面 URL 给 Tauri，由 yt-dlp 解析 |
| 大文件（>4GB） | 后端下载引擎自动分段，无需扩展特殊处理 |
| `item.filename` 含 Windows 路径前缀 | `extractFilename` 处理路径分隔符，只取最后一段 |

---

## 文件变更清单

| 文件 | 变更类型 | 说明 |
|------|---------|------|
| `src-tauri/src/file_types.rs` | **新增** | 文件类型持久化模块（load/save/defaults），使用 `video_tool_data_dir()` |
| `src-tauri/src/api/server.rs` | 修改 | 新增 `GET /api/file-types` 路由 + handler |
| `src-tauri/src/lib.rs` | 修改 | 新增 `mod file_types`；新增 `get_file_types`、`save_file_types` IPC 命令；注册到 `invoke_handler` |
| `extension/manifest.json` | 修改 | 新增 `contextMenus`、`downloads`、`notifications` 权限；新增 `host_permissions` |
| `extension/src/service.ts` | 修改 | 新增：拦截器、右键菜单、文件类型同步、Tauri 健康检查、失败恢复、bypassUrls 防循环、总开关、通知 |
| Tauri 前端设置页 | 修改 | 新增文件类型管理 UI 模块（总开关 + 类型列表 CRUD） |

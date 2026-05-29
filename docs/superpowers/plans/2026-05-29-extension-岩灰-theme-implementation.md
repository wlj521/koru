# Extension 岩灰主题样式应用 — 实施计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 将 design-preview 中的岩灰主题样式注入浏览器扩展，替换所有内联样式。

**Architecture:** 新建 `styles.ts` 导出 CSS 常量和幂等注入函数；`content.ts` 删除内联样式改用类名；`popup.html` 更新 `<style>` 块。

**Tech Stack:** TypeScript, Chrome Extension MV3, 纯 CSS（无框架依赖）

---

## 文件结构

| 文件 | 操作 | 职责 |
|------|------|------|
| `extension/src/styles.ts` | 新建 | CSS 常量 `VT_STYLES` + `injectStyles()` |
| `extension/src/content.ts` | 修改 | 删除内联样式，改用类名；调用 `injectStyles()` |
| `extension/src/popup.html` | 修改 | 更新 `<style>` 为岩灰主题 |

---

### Task 1: 创建 styles.ts — CSS 常量和注入函数

**Files:**
- Create: `extension/src/styles.ts`

- [ ] **Step 1: 创建 styles.ts**

```typescript
// extension/src/styles.ts

export const VT_STYLES = `
:root {
  --vt-stone-900: #161618;
  --vt-stone-850: #1c1c1f;
  --vt-stone-800: #232326;
  --vt-stone-750: #2a2a2e;
  --vt-stone-700: #333338;
  --vt-stone-600: #4a4a52;
  --vt-stone-500: #6b6b76;
  --vt-stone-400: #8e8e9a;
  --vt-stone-300: #b0b0bb;
  --vt-stone-200: #d1d1d8;
  --vt-stone-100: #ebebef;
  --vt-success: #22c55e;
}

/* ══════════════════════════════════════
   Button
   ══════════════════════════════════════ */

.vt-btn {
  position: fixed;
  z-index: 2147483647;
  display: none;
  height: 32px;
  padding: 0 14px;
  border: 1px solid var(--vt-stone-600);
  border-radius: 8px;
  color: #fff;
  background: var(--vt-stone-800);
  box-shadow:
    0 2px 8px rgba(0, 0, 0, 0.3),
    0 8px 24px rgba(0, 0, 0, 0.2),
    inset 0 1px 0 rgba(255, 255, 255, 0.05);
  cursor: pointer;
  font: 500 13px/32px "DM Sans", "Microsoft YaHei UI", "Segoe UI", sans-serif;
  letter-spacing: 0;
  white-space: nowrap;
  transition: all 0.2s cubic-bezier(0.4, 0, 0.2, 1);
}
.vt-btn::before {
  content: '';
  position: absolute;
  inset: 0;
  border-radius: inherit;
  background: linear-gradient(180deg, rgba(255,255,255,0.06) 0%, transparent 50%);
  pointer-events: none;
}
.vt-btn:hover {
  border-color: var(--vt-stone-400);
  box-shadow:
    0 2px 8px rgba(0, 0, 0, 0.3),
    0 8px 28px rgba(0, 0, 0, 0.25),
    inset 0 1px 0 rgba(255, 255, 255, 0.07);
  transform: translateY(-1px);
}
.vt-btn:active {
  transform: translateY(0);
  box-shadow:
    0 1px 2px rgba(0, 0, 0, 0.4),
    inset 0 1px 3px rgba(0, 0, 0, 0.2);
}

/* Loading state */
.vt-btn--loading {
  pointer-events: none;
  opacity: 0.85;
}
.vt-btn--loading::after {
  content: '';
  display: inline-block;
  width: 14px;
  height: 14px;
  border: 2px solid rgba(255,255,255,0.25);
  border-top-color: #fff;
  border-radius: 50%;
  animation: vt-spin 0.7s linear infinite;
  margin-right: 6px;
  vertical-align: middle;
}

/* Done state */
.vt-btn--done {
  color: var(--vt-success);
  background: rgba(34, 197, 94, 0.1);
  border-color: rgba(34, 197, 94, 0.25);
}

@keyframes vt-spin {
  to { transform: rotate(360deg); }
}

@keyframes vt-fade-in {
  from { opacity: 0; transform: translateY(-6px) scale(0.95); }
  to   { opacity: 1; transform: translateY(0) scale(1); }
}

/* ══════════════════════════════════════
   Menu
   ══════════════════════════════════════ */

.vt-menu {
  all: initial;
  position: fixed;
  z-index: 2147483647;
  min-width: 280px;
  max-width: min(520px, 90vw);
  width: fit-content;
  display: block;
  box-sizing: border-box;
  padding: 6px;
  overflow-y: auto;
  overscroll-behavior: contain;
  color: var(--vt-stone-100);
  background: var(--vt-stone-900);
  border: 1px solid var(--vt-stone-700);
  border-radius: 14px;
  box-shadow:
    0 4px 6px rgba(0, 0, 0, 0.2),
    0 12px 32px rgba(0, 0, 0, 0.3),
    0 24px 60px rgba(0, 0, 0, 0.2);
  pointer-events: auto;
  font: 400 13px/1.35 "DM Sans", "Microsoft YaHei UI", "Segoe UI", sans-serif;
  animation: vt-dropdown-in 0.25s cubic-bezier(0.34, 1.56, 0.64, 1) both;
}
.vt-menu::-webkit-scrollbar { width: 5px; }
.vt-menu::-webkit-scrollbar-track { background: transparent; }
.vt-menu::-webkit-scrollbar-thumb { background: var(--vt-stone-700); border-radius: 10px; }

.vt-menu__head {
  padding: 14px 16px 10px;
  border-bottom: 1px solid var(--vt-stone-750);
  display: flex;
  align-items: center;
  justify-content: space-between;
}
.vt-menu__head-left {
  display: flex;
  align-items: center;
  gap: 8px;
}
.vt-menu__head-icon {
  width: 28px;
  height: 28px;
  border-radius: 6px;
  background: rgba(217, 69, 38, 0.12);
  display: flex;
  align-items: center;
  justify-content: center;
}
.vt-menu__head-icon svg {
  width: 16px;
  height: 16px;
  stroke: var(--vt-stone-100);
  fill: none;
  stroke-width: 1.8;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.vt-menu__head-title {
  font-size: 13px;
  font-weight: 500;
  color: var(--vt-stone-100);
}
.vt-menu__head-count {
  font-size: 11px;
  color: var(--vt-stone-500);
  font-weight: 400;
}
.vt-menu__head-close {
  width: 24px;
  height: 24px;
  border: none;
  background: transparent;
  color: var(--vt-stone-500);
  cursor: pointer;
  border-radius: 4px;
  display: flex;
  align-items: center;
  justify-content: center;
  transition: all 0.15s;
}
.vt-menu__head-close:hover {
  background: var(--vt-stone-800);
  color: var(--vt-stone-200);
}
.vt-menu__head-close svg {
  width: 14px;
  height: 14px;
  stroke: currentColor;
  fill: none;
  stroke-width: 1.8;
  stroke-linecap: round;
}

.vt-menu__list {
  padding: 4px 0;
}

.vt-menu__item {
  all: unset;
  display: grid;
  gap: 2px;
  width: 100%;
  min-height: 42px;
  padding: 8px 12px;
  box-sizing: border-box;
  border-radius: 8px;
  color: var(--vt-stone-100);
  background: transparent;
  cursor: pointer;
  text-align: left;
  letter-spacing: 0;
  font: 400 13px/1.35 "DM Sans", "Microsoft YaHei UI", "Segoe UI", sans-serif;
  transition: background 0.12s;
}
.vt-menu__item:hover {
  background: var(--vt-stone-800);
}
.vt-menu__item:active {
  background: var(--vt-stone-750);
}

.vt-menu__quality {
  align-self: center;
  min-width: 44px;
  height: 24px;
  padding: 0 8px;
  border-radius: 5px;
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 11px;
  font-weight: 600;
  letter-spacing: 0.3px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.vt-menu__quality--4k {
  background: rgba(217, 69, 38, 0.12);
  color: #ef5c38;
  border: 1px solid rgba(217, 69, 38, 0.2);
}
.vt-menu__quality--1080 {
  background: rgba(34, 197, 94, 0.08);
  color: #4ade80;
  border: 1px solid rgba(34, 197, 94, 0.15);
}
.vt-menu__quality--720 {
  background: rgba(99, 102, 241, 0.08);
  color: #818cf8;
  border: 1px solid rgba(99, 102, 241, 0.15);
}
.vt-menu__quality--480 {
  background: var(--vt-stone-800);
  color: var(--vt-stone-400);
  border: 1px solid var(--vt-stone-700);
}
.vt-menu__quality--audio {
  background: rgba(245, 158, 11, 0.08);
  color: #fbbf24;
  border: 1px solid rgba(245, 158, 11, 0.15);
}
.vt-menu__quality--default {
  background: var(--vt-stone-800);
  color: var(--vt-stone-300);
  border: 1px solid var(--vt-stone-700);
}

.vt-menu__info {
  min-width: 0;
  display: grid;
  gap: 2px;
}
.vt-menu__title {
  overflow: visible;
  color: var(--vt-stone-100);
  white-space: nowrap;
  font-size: 13px;
}
.vt-menu__meta {
  overflow: hidden;
  color: var(--vt-stone-500);
  white-space: nowrap;
  text-overflow: ellipsis;
  font-size: 12px;
}

.vt-menu__action {
  align-self: center;
  justify-self: end;
  width: 24px;
  height: 24px;
  border-radius: 6px;
  display: flex;
  align-items: center;
  justify-content: center;
  color: var(--vt-stone-500);
  opacity: 0;
  transition: all 0.12s;
}
.vt-menu__item:hover .vt-menu__action {
  opacity: 1;
}
.vt-menu__action svg {
  width: 14px;
  height: 14px;
  stroke: currentColor;
  fill: none;
  stroke-width: 1.8;
  stroke-linecap: round;
  stroke-linejoin: round;
}

.vt-menu__sep {
  height: 1px;
  background: var(--vt-stone-750);
  margin: 4px 12px;
}

.vt-menu__foot {
  padding: 10px 16px;
  border-top: 1px solid var(--vt-stone-750);
  display: flex;
  align-items: center;
  justify-content: space-between;
}
.vt-menu__foot-hint {
  font-size: 11px;
  color: var(--vt-stone-600);
  display: flex;
  align-items: center;
  gap: 4px;
}
.vt-menu__foot-hint kbd {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 18px;
  height: 18px;
  padding: 0 4px;
  border-radius: 4px;
  background: var(--vt-stone-800);
  border: 1px solid var(--vt-stone-700);
  font-family: inherit;
  font-size: 10px;
  color: var(--vt-stone-400);
  line-height: 1;
}
.vt-menu__foot-btn {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 28px;
  padding: 0 12px;
  border: none;
  border-radius: 6px;
  background: var(--vt-stone-700);
  color: var(--vt-stone-100);
  font-family: inherit;
  font-size: 12px;
  font-weight: 500;
  cursor: pointer;
  transition: all 0.15s;
}
.vt-menu__foot-btn:hover {
  background: var(--vt-stone-600);
}
.vt-menu__foot-btn svg {
  width: 13px;
  height: 13px;
  stroke: currentColor;
  fill: none;
  stroke-width: 1.8;
  stroke-linecap: round;
  stroke-linejoin: round;
}

.vt-menu__empty {
  padding: 36px 24px;
  text-align: center;
}
.vt-menu__empty-icon {
  width: 48px;
  height: 48px;
  border-radius: 50%;
  background: var(--vt-stone-800);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  margin-bottom: 12px;
  color: var(--vt-stone-600);
}
.vt-menu__empty-icon svg {
  width: 22px;
  height: 22px;
  stroke: currentColor;
  fill: none;
  stroke-width: 1.5;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.vt-menu__empty-title {
  font-size: 13px;
  font-weight: 500;
  color: var(--vt-stone-300);
  margin-bottom: 4px;
}
.vt-menu__empty-desc {
  font-size: 12px;
  color: var(--vt-stone-600);
  line-height: 1.5;
}

@keyframes vt-dropdown-in {
  from { opacity: 0; transform: translateY(-8px) scale(0.97); }
  to   { opacity: 1; transform: translateY(0) scale(1); }
}
`;

let injected = false;
export function injectStyles(): void {
  if (injected) return;
  if (document.querySelector('style[data-vt-injected]')) {
    injected = true;
    return;
  }
  const style = document.createElement('style');
  style.dataset.vtInjected = '';
  style.textContent = VT_STYLES;
  document.documentElement.appendChild(style);
  injected = true;
}
```

- [ ] **Step 2: 验证 TypeScript 编译通过**

Run: `cd extension && npx tsc --noEmit`
Expected: 无错误

- [ ] **Step 3: Commit**

```bash
git add extension/src/styles.ts
git commit -m "feat: add rock-gray theme styles module"
```

---

### Task 2: 修改 content.ts — 按钮样式替换

**Files:**
- Modify: `extension/src/content.ts` (line 53-54 常量区, line 1806-1842 createButton, line 1866-1884 positionButton, line 2060-2074 init)

- [ ] **Step 1: 在文件顶部导入 injectStyles**

在 `content.ts` 第 53 行（`const BUTTON_CLASS` 之前）添加导入：

```typescript
import { injectStyles } from './styles'
```

- [ ] **Step 2: 在 init() 中调用 injectStyles()**

在 `init()` 函数开头（line 2061，`window.addEventListener('scroll'` 之前）添加：

```typescript
  injectStyles()
```

- [ ] **Step 3: 重写 createButton()**

将 `createButton()` 函数（line 1806-1842）替换为：

```typescript
function createButton(video: HTMLVideoElement) {
  const button = document.createElement('button')
  button.className = BUTTON_CLASS + ' vt-btn'
  button.type = 'button'
  button.textContent = '\u4e0b\u8f7d\u6b64\u89c6\u9891'
  button.title = '\u53d1\u9001\u5230 Video Tool \u4e0b\u8f7d'
  button.addEventListener('click', event => {
    event.preventDefault()
    event.stopPropagation()
    void downloadVideo(video, button)
  })

  document.documentElement.appendChild(button)
  videoButtons.set(video, button)
  return button
}
```

关键变化：
- 删除 `button.style.cssText = ...` 整段（16 行）
- 删除 `mouseenter`/`mouseleave` 两个事件监听器（6 行）
- className 加上 `vt-btn` 类名

- [ ] **Step 4: 更新 positionButton() 中的样式引用**

`positionButton()` 中保留 `style.display`、`style.left`、`style.top` 的动态设置，这些不需要改（它们是动态计算值）。

确认 `positionButton()` 代码保持不变即可。

- [ ] **Step 5: 验证编译**

Run: `cd extension && npx tsc --noEmit`
Expected: 无错误

- [ ] **Step 6: Commit**

```bash
git add extension/src/content.ts
git commit -m "feat: replace button inline styles with vt-btn classes"
```

---

### Task 3: 修改 content.ts — 菜单样式替换

**Files:**
- Modify: `extension/src/content.ts` (line 1645-1752 showCandidateMenu)

- [ ] **Step 1: 重写 showCandidateMenu()**

将 `showCandidateMenu()` 函数（line 1645-1752）替换为：

```typescript
function showCandidateMenu(button: HTMLButtonElement, options: Candidate[]) {
  closeCandidateMenu()

  const visibleOptions = menuCandidateOptions(options)
  if (visibleOptions.length === 0) return

  const menu = document.createElement('div')
  menu.className = MENU_CLASS + ' vt-menu'
  menu.title = 'Video Tool download choices'
  menu.style.height = `${Math.min(360, Math.max(58, visibleOptions.length * 50 + 12))}px`

  menu.addEventListener('wheel', markActiveMenuInteraction, { passive: true })
  menu.addEventListener('touchmove', markActiveMenuInteraction, { passive: true })

  visibleOptions.forEach((candidate, index) => {
    const item = document.createElement('button')
    const primaryLabel = menuCandidatePrimaryLabel(candidate, index)
    const audioPrimaryLabel = String(candidate.qualityLabel || '').toLowerCase() === '音频'
      || String(candidate.qualityLabel || '').toLowerCase() === '闃抽'
    const qualityColumnWidth = /^\d+$/.test(primaryLabel) ? '44px' : audioPrimaryLabel ? '56px' : '72px'
    item.type = 'button'
    item.className = 'vt-menu__item'
    item.style.gridTemplateColumns = `${qualityColumnWidth} minmax(0, 1fr)`

    const quality = document.createElement('span')
    quality.textContent = primaryLabel
    // Determine quality class
    const q = primaryLabel.toLowerCase()
    let qClass = 'vt-menu__quality vt-menu__quality--default'
    if (q.includes('4k') || q.includes('2160')) qClass = 'vt-menu__quality vt-menu__quality--4k'
    else if (q.includes('1080')) qClass = 'vt-menu__quality vt-menu__quality--1080'
    else if (q.includes('720')) qClass = 'vt-menu__quality vt-menu__quality--720'
    else if (q.includes('480') || q.includes('360') || q.includes('240')) qClass = 'vt-menu__quality vt-menu__quality--480'
    else if (q.includes('音') || q.includes('audio')) qClass = 'vt-menu__quality vt-menu__quality--audio'
    quality.className = qClass

    const detail = document.createElement('span')
    detail.className = 'vt-menu__info'

    const title = document.createElement('span')
    title.textContent = menuCandidateTitleLabel(candidate)
    title.className = 'vt-menu__title'

    const meta = document.createElement('span')
    meta.textContent = menuCandidateSecondaryLabel(candidate)
    meta.className = 'vt-menu__meta'

    const action = document.createElement('span')
    action.className = 'vt-menu__action'
    action.innerHTML = '<svg viewBox="0 0 16 16"><path d="M8 2v9M4.5 7.5L8 11l3.5-3.5M3 13h10"/></svg>'

    detail.append(title, meta)
    item.append(quality, detail, action)
    item.addEventListener('click', event => {
      event.preventDefault()
      event.stopPropagation()
      sendDownloadCandidate(candidate)
    })
    menu.appendChild(item)
  })

  document.documentElement.appendChild(menu)
  activeMenu = menu

  const rect = button.getBoundingClientRect()
  const menuWidth = menu.offsetWidth || 280
  const menuHeight = menu.offsetHeight || Math.min(360, Math.max(58, visibleOptions.length * 50 + 12))
  menu.style.left = `${Math.max(8, Math.min(window.innerWidth - menuWidth - 8, rect.right - menuWidth))}px`
  menu.style.top = `${Math.max(8, Math.min(window.innerHeight - menuHeight - 8, rect.bottom + 6))}px`
  window.setTimeout(() => document.addEventListener('pointerdown', closeCandidateMenuOnOutside, true), 0)
}
```

关键变化：
- 删除 `menu.style.cssText = ...` 整段（20 行）
- 删除每个 item 的 `style.cssText` 赋值（16 行）
- 删除 quality/detail/title/meta 的 `style.cssText` 赋值（4 处）
- 删除 item 的 `mouseenter`/`mouseleave` 监听器（6 行）
- 改用 BEM 类名：`vt-menu`, `vt-menu__item`, `vt-menu__quality`, `vt-menu__info`, `vt-menu__title`, `vt-menu__meta`, `vt-menu__action`
- 动态值（`grid-template-columns`, `height`）保留 `style.setProperty()`
- 新增画质标签颜色分类逻辑（`qClass` 判断）
- 新增右侧下载箭头图标（`action` 元素）

- [ ] **Step 2: 验证编译**

Run: `cd extension && npx tsc --noEmit`
Expected: 无错误

- [ ] **Step 3: Commit**

```bash
git add extension/src/content.ts
git commit -m "feat: replace menu inline styles with vt-menu BEM classes"
```

---

### Task 4: 更新 popup.html — 岩灰主题

**Files:**
- Modify: `extension/src/popup.html` (line 4-19 style block)

- [ ] **Step 1: 替换 popup.html 的 `<style>` 块**

将 `popup.html` 中的 `<style>` 块（line 4-19）替换为：

```css
    :root {
      --vt-stone-900: #161618;
      --vt-stone-800: #232326;
      --vt-stone-750: #2a2a2e;
      --vt-stone-700: #333338;
      --vt-stone-600: #4a4a52;
      --vt-stone-500: #6b6b76;
      --vt-stone-400: #8e8e9a;
      --vt-stone-300: #b0b0bb;
      --vt-stone-200: #d1d1d8;
      --vt-stone-100: #ebebef;
      --vt-stone-50: #f5f5f7;
    }
    * { margin: 0; padding: 0; box-sizing: border-box; }
    body {
      width: 340px;
      padding: 12px;
      font-family: "DM Sans", "Microsoft YaHei UI", "Segoe UI", sans-serif;
      font-size: 13px;
      background: var(--vt-stone-900);
      color: var(--vt-stone-100);
    }
    h3 {
      margin: 0 0 12px;
      font-size: 15px;
      font-weight: 500;
      color: var(--vt-stone-100);
      display: flex;
      align-items: center;
      gap: 6px;
    }
    h3 span { font-weight: 400; font-size: 12px; color: var(--vt-stone-500); }
    .item {
      padding: 10px;
      border: 1px solid var(--vt-stone-700);
      border-radius: 8px;
      margin-bottom: 8px;
      cursor: pointer;
      transition: all 0.15s;
    }
    .item:hover {
      background: var(--vt-stone-800);
      border-color: var(--vt-stone-600);
    }
    .name {
      font-weight: 500;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
      color: var(--vt-stone-100);
    }
    #candidates { max-height: 420px; overflow-y: auto; overscroll-behavior: contain; }
    #candidates::-webkit-scrollbar { width: 5px; }
    #candidates::-webkit-scrollbar-track { background: transparent; }
    #candidates::-webkit-scrollbar-thumb { background: var(--vt-stone-700); border-radius: 10px; }
    .meta {
      font-size: 11px;
      color: var(--vt-stone-500);
      display: flex;
      gap: 8px;
      margin-top: 2px;
      min-width: 0;
    }
    .meta span:last-child {
      min-width: 0;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }
    .source {
      background: var(--vt-stone-800);
      padding: 0 4px;
      border-radius: 3px;
      color: var(--vt-stone-300);
    }
    .empty {
      color: var(--vt-stone-500);
      text-align: center;
      padding: 32px 24px;
      font-size: 13px;
    }
    .actions { display: flex; gap: 8px; margin-top: 12px; }
    .actions button {
      flex: 1;
      padding: 6px;
      border: 1px solid var(--vt-stone-700);
      border-radius: 6px;
      background: var(--vt-stone-800);
      color: var(--vt-stone-200);
      cursor: pointer;
      font-size: 12px;
      font-family: inherit;
      transition: all 0.15s;
    }
    .actions button:hover {
      background: var(--vt-stone-750);
      border-color: var(--vt-stone-600);
    }
```

- [ ] **Step 2: 验证 HTML 结构**

确认 `<body>` 内的元素（h3, #candidates, .actions）保持不变，只改了样式。

- [ ] **Step 3: Commit**

```bash
git add extension/src/popup.html
git commit -m "feat: update popup to rock-gray theme"
```

---

### Task 5: 构建验证

**Files:**
- None (verification only)

- [ ] **Step 1: 构建扩展**

Run: `cd extension && pnpm build`
Expected: 编译成功，dist/ 目录生成 content.js, popup.js 等文件

- [ ] **Step 2: 检查生成的 CSS 是否包含在 content.js 中**

Run: 检查 `extension/dist/content.js` 是否包含 `vt-btn` 和 `vt-menu` 类名
Expected: 类名存在于打包后的 JS 中

- [ ] **Step 3: 手动测试**

在浏览器中加载未打包的扩展，测试以下场景：
1. Bilibili 视频页 — 悬浮按钮出现，深色石质底，hover 上浮
2. 点击按钮 — 菜单弹出，深色背景，画质标签有颜色区分
3. 菜单项 hover — 高亮效果
4. YouTube 视频页 — 同样测试
5. Popup 面板 — 深色主题，与内容脚本视觉一致

- [ ] **Step 4: 最终 Commit（如有修复）**

```bash
git add -A
git commit -m "fix: adjust styles based on manual testing"
```

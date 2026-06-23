# user-guide Liquid Glass 风格迁移 — 实施计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use subagent-driven-development (recommended) or executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 将 `user-guide.html` 的视觉风格完全迁移至与 `index.html` 一致的 Liquid Glass 玻璃拟态风格

**Architecture:** 单 HTML 文件重写，替换全部 CSS 为 index.html 的 Liquid Glass 变量/类/动画，为每个区段添加视频背景，保留文档内容结构和特有组件

**Tech Stack:** HTML + CSS + Vanilla JS（IntersectionObserver）

## Global Constraints

- 视频文件使用 `src-tauri/resources/koru-bg.mp4`（已下载，2.55MB）
- 字体：Instrument Serif（标题）+ Barlow（正文西文）+ 系统中文字体 + JetBrains Mono（代码）
- 所有 CSS 内联写入 `<style>` 标签，不引入外部 CSS 文件
- 保留 user-guide.html 的所有内容结构和特有组件（卡片、步骤条、代码块、Mockup、表格、Tips）
- 保留一个区段使用 `filter: saturate(0)` 黑白视频效果

---
### 文件结构

**修改（1 个文件）：**
- `src-tauri/resources/user-guide.html` — 完全替换 CSS + 结构调整

---

### Task 1: 替换 `<head>` 部分 — 字体与 CSS 变量

**Files:**
- Modify: `src-tauri/resources/user-guide.html:1-1164`

**Interfaces:**
- Consumes: 无依赖
- Produces: 为后续任务提供 CSS 变量、字体、Liquid Glass 核心类和动画类

- [ ] **Step 1:** 替换 Google Fonts 引用

```html
<!-- 原：Noto Sans SC + Outfit + JetBrains Mono -->
<!-- 改为：Instrument Serif + Barlow + JetBrains Mono -->
<link rel="preconnect" href="https://fonts.googleapis.com">
<link rel="preconnect" href="https://fonts.gstatic.com" crossorigin>
<link href="https://fonts.googleapis.com/css2?family=Instrument+Serif:ital@0;1&family=Barlow:wght@300;400;500;600&display=swap" rel="stylesheet">
<link href="https://fonts.googleapis.com/css2?family=JetBrains+Mono:wght@400;500;600&display=swap" rel="stylesheet">
```

- [ ] **Step 2:** 替换 `:root` CSS 变量为 index.html 的变量

```css
:root {
  --background: 213 45% 67%;
  --foreground: 0 0% 100%;
  --card: 213 45% 62%;
  --card-foreground: 0 0% 100%;
  --primary: 0 0% 100%;
  --primary-foreground: 213 45% 67%;
  --secondary: 213 45% 72%;
  --secondary-foreground: 0 0% 100%;
  --muted: 213 35% 60%;
  --muted-foreground: 0 0% 100% / 0.7;
  --accent: 213 45% 72%;
  --accent-foreground: 0 0% 100%;
  --destructive: 0 84.2% 60.2%;
  --border: 0 0% 100% / 0.2;
  --input: 0 0% 100% / 0.2;
  --ring: 0 0% 100% / 0.3;
  --radius: 9999px;
  --glass-bg: rgba(255, 255, 255, 0.12);
  --glass-border: rgba(255, 255, 255, 0.25);
  --glass-shadow: 0 4px 30px rgba(0, 0, 0, 0.08);
  --glass-blur: 16px;
  --font-heading: 'Instrument Serif', serif;
  --font-body: 'Barlow', 'Microsoft YaHei', 'PingFang SC', system-ui, sans-serif;
  --font-mono: 'JetBrains Mono', monospace;
}
```

- [ ] **Step 3:** 替换全局样式（`*`/`body`/`a`/`button`/`img`/`video`/`svg`）为 index.html 风格

```css
* { box-sizing: border-box; margin: 0; padding: 0; }
html { scroll-behavior: smooth; }
body {
  font-family: var(--font-body);
  font-weight: 300;
  background: #000;
  color: hsl(var(--foreground));
  overflow-x: hidden;
  -webkit-font-smoothing: antialiased;
  line-height: 1.7;
}
::selection { background: rgba(255,255,255,0.2); color: #fff; }
.font-heading { font-family: var(--font-heading); font-style: italic; }
.font-body { font-family: var(--font-body); }
img, video, svg { display: block; }
a { color: inherit; text-decoration: none; }
button { font: inherit; cursor: pointer; border: none; background: none; color: inherit; }
```

- [ ] **Step 4:** 复制 Liquid Glass 核心类（`.liquid-glass`, `.liquid-glass-strong`）和工具类（`.rounded-full`, `.rounded-2xl`, `.rounded-3xl`）

```css
/* ───── LIQUID GLASS ───── */
.liquid-glass {
  background: rgba(255, 255, 255, 0.01);
  background-blend-mode: luminosity;
  backdrop-filter: blur(4px);
  -webkit-backdrop-filter: blur(4px);
  border: none;
  box-shadow: inset 0 1px 1px rgba(255, 255, 255, 0.1);
  position: relative;
  overflow: hidden;
}
.liquid-glass::before {
  content: '';
  position: absolute;
  inset: 0;
  border-radius: inherit;
  padding: 1.4px;
  background: linear-gradient(
    180deg,
    rgba(255, 255, 255, 0.45) 0%,
    rgba(255, 255, 255, 0.15) 20%,
    rgba(255, 255, 255, 0) 40%,
    rgba(255, 255, 255, 0) 60%,
    rgba(255, 255, 255, 0.15) 80%,
    rgba(255, 255, 255, 0.45) 100%
  );
  -webkit-mask: linear-gradient(#fff 0 0) content-box, linear-gradient(#fff 0 0);
  -webkit-mask-composite: xor;
  mask-composite: exclude;
  pointer-events: none;
}
.liquid-glass-strong {
  background: rgba(255, 255, 255, 0.01);
  background-blend-mode: luminosity;
  backdrop-filter: blur(50px);
  -webkit-backdrop-filter: blur(50px);
  border: none;
  box-shadow: 4px 4px 4px rgba(0, 0, 0, 0.05), inset 0 1px 1px rgba(255, 255, 255, 0.15);
  position: relative;
  overflow: hidden;
}
.liquid-glass-strong::before {
  content: '';
  position: absolute;
  inset: 0;
  border-radius: inherit;
  padding: 1.4px;
  background: linear-gradient(
    180deg,
    rgba(255, 255, 255, 0.5) 0%,
    rgba(255, 255, 255, 0.2) 20%,
    rgba(255, 255, 255, 0) 40%,
    rgba(255, 255, 255, 0) 60%,
    rgba(255, 255, 255, 0.2) 80%,
    rgba(255, 255, 255, 0.5) 100%
  );
  -webkit-mask: linear-gradient(#fff 0 0) content-box, linear-gradient(#fff 0 0);
  -webkit-mask-composite: xor;
  mask-composite: exclude;
  pointer-events: none;
}
.rounded-full { border-radius: 9999px; }
.rounded-2xl { border-radius: 24px; }
.rounded-3xl { border-radius: 32px; }
```

- [ ] **Step 5:** 复制动画类（`.reveal`, `.blur-word`）

```css
/* ───── ANIMATION ───── */
.reveal { opacity: 0; transform: translateY(28px); filter: blur(10px); transition: opacity 0.7s cubic-bezier(0.22,1,0.36,1), transform 0.7s cubic-bezier(0.22,1,0.36,1), filter 0.7s cubic-bezier(0.22,1,0.36,1); }
.reveal.in { opacity: 1; transform: none; filter: blur(0); }
.blur-word { display: inline-block; opacity: 0; transform: translateY(50px); filter: blur(10px); transition: opacity 0.45s ease, transform 0.45s ease, filter 0.45s ease; }
.blur-word.in { opacity: 1; transform: none; filter: blur(0); }
@media (prefers-reduced-motion: reduce) {
  .reveal, .blur-word { opacity: 1 !important; transform: none !important; filter: none !important; }
}
```

- [ ] **Step 6:** 提交

```bash
git add src-tauri/resources/user-guide.html
git commit -m "feat: replace fonts and CSS variables with Liquid Glass design tokens"
```

---

### Task 2: 视频背景结构 + Hero 区段

**Files:**
- Modify: `src-tauri/resources/user-guide.html:1166-1192`（Hero 区段）

**Interfaces:**
- Consumes: Task 1 提供的 CSS 变量和 Liquid Glass 类
- Produces: 视频背景渲染结构，Hero 的 Liquid Glass 风格

- [ ] **Step 1:** 添加视频背景通用样式（`.video-section`, `.fade-top`, `.fade-bottom`, `.section-inner`）

```css
/* ───── SECTIONS WRAPPER ───── */
.sections { background: #000; position: relative; }
.video-section { position: relative; overflow: hidden; }
.video-section > video {
  position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; z-index: 0;
}
.fade-top { position: absolute; top: 0; left: 0; right: 0; height: 200px; z-index: 1; background: linear-gradient(to bottom, #000, transparent); pointer-events: none; }
.fade-bottom { position: absolute; bottom: 0; left: 0; right: 0; height: 200px; z-index: 1; background: linear-gradient(to top, #000, transparent); pointer-events: none; }
.section-inner { position: relative; z-index: 10; max-width: 1200px; margin: 0 auto; padding: 80px 32px; }

.sec-badge {
  display: inline-flex; border-radius: 9999px; padding: 4px 14px;
  font-size: 0.75rem; font-weight: 500; color: #fff; font-family: var(--font-body);
}
.sec-heading {
  font-size: clamp(2.25rem, 5vw, 3.75rem); color: #fff; letter-spacing: -0.02em; line-height: 0.9;
  font-family: var(--font-heading);
}
.sec-body { color: hsla(0,0%,100%,0.6); font-weight: 300; font-size: 1rem; line-height: 1.5; }
```

- [ ] **Step 2:** 重构 Hero 区段为视频背景 + Liquid Glass 风格

Hero 结构改为：
```html
<!-- ==================== HERO ==================== -->
<header class="hero" id="home">
  <video class="hero-video" autoplay loop muted playsinline poster="data:image/svg+xml,...">
    <source src="resources/koru-bg.mp4" type="video/mp4">
  </video>
  <div class="hero-darken"></div>
  <div class="hero-content">
    <div class="badge-pill liquid-glass rounded-full">
      <span class="badge-new">使用指南</span>
      <span class="badge-text">Koru v1.0.0</span>
    </div>
    <h1 class="font-heading" data-blur>Koru 使用指南</h1>
    <p class="hero-sub reveal font-body">多线程下载管理器，支持浏览器一键抓取视频，让你的下载体验快如闪电。</p>
    <div class="hero-platforms reveal">
      <span class="platform-tag liquid-glass rounded-full">YouTube</span>
      <span class="platform-tag liquid-glass rounded-full">Bilibili</span>
      <span class="platform-tag liquid-glass rounded-full">抖音</span>
      <span class="platform-tag liquid-glass rounded-full">小红书</span>
      <span class="platform-tag liquid-glass rounded-full">央视网</span>
    </div>
  </div>
  <div class="scroll-hint">
    <span>向下滚动</span>
    <svg viewBox="0 0 24 24"><path d="M12 5v14M5 12l7 7 7-7"/></svg>
  </div>
  <div class="hero-fade"></div>
</header>
```

- [ ] **Step 3:** 添加 Hero 专用 CSS

```css
/* ───── HERO ───── */
.hero {
  position: relative; min-height: 100vh; overflow: hidden;
  display: flex; flex-direction: column;
}
.hero-video {
  position: absolute; left: 0; top: 0; width: 100%; height: 100%;
  object-fit: cover; z-index: 0;
}
.hero-darken { position: absolute; inset: 0; background: rgba(0,0,0,0.15); z-index: 0; }
.hero-fade {
  position: absolute; bottom: 0; left: 0; right: 0; height: 300px; z-index: 1;
  background: linear-gradient(to bottom, transparent, #000); pointer-events: none;
}
.hero-content {
  position: relative; z-index: 10; text-align: center;
  padding: 120px 24px 0; display: flex; flex-direction: column; align-items: center;
  flex: 1; justify-content: center;
}
.badge-pill {
  display: inline-flex; align-items: center; gap: 8px;
  border-radius: 9999px; padding: 4px; margin-bottom: 28px;
}
.badge-new {
  background: #fff; color: #000; border-radius: 9999px;
  padding: 4px 12px; font-size: 0.75rem; font-weight: 600;
}
.badge-text { padding-right: 12px; font-size: 0.8rem; color: hsla(0,0%,100%,0.9); }
.hero h1 {
  font-size: clamp(3.5rem, 9vw, 5.5rem); line-height: 0.8; letter-spacing: -4px;
  max-width: 800px; color: hsl(var(--foreground)); margin-bottom: 28px;
}
.hero-sub {
  font-size: 1rem; font-weight: 300; line-height: 1.3; color: #fff;
  max-width: 600px; margin-bottom: 20px;
}
.hero-platforms {
  display: flex; gap: 12px; margin-top: 16px;
  flex-wrap: wrap; justify-content: center;
}
.platform-tag {
  padding: 6px 18px; font-size: 0.8rem; font-weight: 400;
  color: hsla(0,0%,100%,0.9); border-radius: 9999px;
}
.scroll-hint {
  position: absolute; bottom: 40px; left: 50%; transform: translateX(-50%);
  display: flex; flex-direction: column; align-items: center; gap: 8px;
  color: hsla(0,0%,100%,0.4); font-size: 12px; z-index: 10;
  animation: bobDown 2s ease-in-out infinite;
}
.scroll-hint svg { width: 20px; height: 20px; stroke: hsla(0,0%,100%,0.4); stroke-width: 2; fill: none; }
@keyframes bobDown {
  0%, 100% { transform: translateX(-50%) translateY(0); }
  50% { transform: translateX(-50%) translateY(6px); }
}
```

- [ ] **Step 4:** 提交

```bash
git add src-tauri/resources/user-guide.html
git commit -m "feat: add video background structure and restyle Hero section"
```

---

### Task 3: 文档特有组件样式（卡片、步骤条、Mockup、代码块、表格、Tips 等）

**Files:**
- Modify: `src-tauri/resources/user-guide.html`（在现有 Style 块中追加）

**Interfaces:**
- Consumes: Task 1 的 CSS 变量 + Liquid Glass 类
- Produces: 所有文档组件的 Liquid Glass 风格 CSS

- [ ] **Step 1:** 添加 Container 和通用 Section 样式

```css
/* ───── LAYOUT ───── */
.container { max-width: 1100px; margin: 0 auto; padding: 0 32px; }
.section-divider {
  height: 1px; margin: 0; border: none;
  background: linear-gradient(to right, transparent, hsla(0,0%,100%,0.15), transparent);
}
```

- [ ] **Step 2:** 添加 Section Header 样式（编号 + 标题 + 描述）

```css
/* ───── SECTION HEADERS ───── */
.section-header { margin-bottom: 48px; }
.section-number {
  font-family: var(--font-mono); font-size: 0.8rem; font-weight: 500;
  color: hsl(213, 45%, 72%); letter-spacing: 0.1em;
  margin-bottom: 12px; display: flex; align-items: center; gap: 12px;
}
.section-number::after {
  content: ''; flex: 1; height: 1px;
  background: linear-gradient(to right, hsla(0,0%,100%,0.15), transparent);
}
.section-title {
  font-family: var(--font-heading); font-size: clamp(2rem, 4vw, 3rem);
  letter-spacing: -0.02em; line-height: 0.9; margin-bottom: 12px;
}
.section-desc {
  font-size: 1rem; color: hsla(0,0%,100%,0.6); max-width: 640px;
  line-height: 1.6; font-weight: 300;
}
```

- [ ] **Step 3:** 添加卡片样式（文档概览卡片、功能卡片等）

```css
/* ───── CARDS ───── */
.card-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(280px, 1fr));
  gap: 20px;
}
.card {
  padding: 28px; border-radius: 24px; display: flex; flex-direction: column; gap: 16px;
}
.card-icon {
  width: 44px; height: 44px; border-radius: 12px;
  display: flex; align-items: center; justify-content: center; font-size: 20px;
}
.card h3 { font-family: var(--font-body); font-size: 1.1rem; font-weight: 500; color: #fff; }
.card p { color: hsla(0,0%,100%,0.6); font-weight: 300; font-size: 0.9rem; line-height: 1.6; }
```

- [ ] **Step 4:** 添加步骤条样式

```css
/* ───── STEPS ───── */
.steps { display: flex; flex-direction: column; gap: 0; }
.step { display: grid; grid-template-columns: 72px 1fr; gap: 0; position: relative; }
.step-indicator { display: flex; flex-direction: column; align-items: center; }
.step-number {
  width: 44px; height: 44px; border-radius: 50%; display: flex; align-items: center; justify-content: center;
  font-family: var(--font-mono); font-size: 0.9rem; font-weight: 500; color: #fff;
  position: relative; z-index: 2;
}
.step-line { flex: 1; width: 1px; background: hsla(0,0%,100%,0.12); }
.step:last-child .step-line { display: none; }
.step-content { padding: 4px 0 36px; }
.step-content h3 { font-family: var(--font-body); font-size: 1.1rem; font-weight: 500; margin-bottom: 6px; color: #fff; }
.step-content p { font-size: 0.9rem; color: hsla(0,0%,100%,0.6); line-height: 1.6; max-width: 560px; }
```

- [ ] **Step 5:** 添加代码块样式

```css
/* ───── CODE BLOCKS ───── */
.code-block {
  padding: 14px 18px; margin-top: 12px;
  font-family: var(--font-mono); font-size: 0.8rem;
  color: hsla(0,0%,100%,0.7); line-height: 1.6; overflow-x: auto;
  border-radius: 12px;
}
.code-block .cmd { color: hsl(213, 45%, 72%); }
.code-block .path { color: #fff; }
```

- [ ] **Step 6:** 添加 Highlight / Feature 网格样式

```css
/* ───── FEATURE HIGHLIGHTS ───── */
.highlight-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(240px, 1fr)); gap: 16px; }
.highlight-item {
  padding: 20px; border-radius: 16px; display: flex; align-items: flex-start; gap: 14px;
}
.highlight-icon {
  width: 34px; height: 34px; border-radius: 10px;
  display: flex; align-items: center; justify-content: center; font-size: 16px; flex-shrink: 0;
}
.highlight-text h4 { font-family: var(--font-body); font-size: 0.9rem; font-weight: 500; margin-bottom: 3px; color: #fff; }
.highlight-text p { font-size: 0.8rem; color: hsla(0,0%,100%,0.5); line-height: 1.5; }
```

- [ ] **Step 7:** 添加 Mockup 容器样式

```css
/* ───── INTERFACE MOCKUP ───── */
.mockup-container { border-radius: 24px; overflow: hidden; margin: 40px 0; }
.mockup-titlebar {
  display: flex; align-items: center; gap: 10px; padding: 12px 18px;
  background: rgba(255,255,255,0.04); border-bottom: 1px solid hsla(0,0%,100%,0.08);
}
.mockup-dots { display: flex; gap: 7px; }
.mockup-dot { width: 10px; height: 10px; border-radius: 50%; }
.mockup-dot.close { background: #ff5f57; }
.mockup-dot.minimize { background: #febc2e; }
.mockup-dot.maximize { background: #28c840; }
.mockup-title { flex: 1; text-align: center; font-size: 0.8rem; color: hsla(0,0%,100%,0.4); font-weight: 500; }
.mockup-body { display: grid; grid-template-columns: 180px 1fr 220px; min-height: 380px; }
@media (max-width: 860px) {
  .mockup-body { grid-template-columns: 140px 1fr; }
  .mockup-detail { display: none; }
}
```

- [ ] **Step 8:** 添加 Mockup 侧栏、表格、详情面板样式

```css
/* Mockup Sidebar */
.mockup-sidebar { background: rgba(255,255,255,0.02); border-right: 1px solid hsla(0,0%,100%,0.06); padding: 16px 0; }
.mockup-sidebar-section { margin-bottom: 16px; }
.mockup-sidebar-label { font-size: 0.6rem; font-weight: 600; color: hsla(0,0%,100%,0.3); text-transform: uppercase; letter-spacing: 0.12em; padding: 0 14px; margin-bottom: 6px; }
.mockup-sidebar-item { display: flex; align-items: center; gap: 8px; padding: 6px 14px; font-size: 0.8rem; color: hsla(0,0%,100%,0.6); cursor: pointer; transition: all 0.2s; }
.mockup-sidebar-item:hover { background: rgba(255,255,255,0.04); color: #fff; }
.mockup-sidebar-item.active { background: rgba(255,255,255,0.06); color: #fff; }
.mockup-sidebar-item .badge { margin-left: auto; font-family: var(--font-mono); font-size: 0.7rem; color: hsla(0,0%,100%,0.3); }

/* Mockup Table */
.mockup-table { padding: 14px 18px; }
.mockup-table-header { display: grid; grid-template-columns: 1fr 90px 70px auto 60px; gap: 8px; padding: 8px 10px; font-size: 0.7rem; font-weight: 500; color: hsla(0,0%,100%,0.3); text-transform: uppercase; letter-spacing: 0.06em; border-bottom: 1px solid hsla(0,0%,100%,0.06); }
.mockup-table-row { display: grid; grid-template-columns: 1fr 90px 70px auto 60px; gap: 8px; padding: 8px 10px; font-size: 0.8rem; border-radius: 8px; align-items: center; cursor: pointer; transition: all 0.2s; }
.mockup-table-row:hover { background: rgba(255,255,255,0.04); }
.mockup-table-row.selected { background: rgba(255,255,255,0.06); }
.file-cell { display: flex; align-items: center; gap: 8px; min-width: 0; }
.file-icon { width: 28px; height: 28px; border-radius: 8px; display: flex; align-items: center; justify-content: center; font-size: 14px; flex-shrink: 0; }
.file-name { font-weight: 500; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.cell-secondary { color: hsla(0,0%,100%,0.4); font-size: 0.75rem; }
.status-badge { display: inline-flex; align-items: center; gap: 4px; font-size: 0.7rem; font-weight: 500; padding: 3px 10px; border-radius: 100px; }
.status-badge .dot { width: 5px; height: 5px; border-radius: 50%; }
.status-badge.downloading { background: rgba(255,255,255,0.08); color: hsl(213, 45%, 72%); }
.status-badge.downloading .dot { background: hsl(213, 45%, 72%); }
.status-badge.completed { background: rgba(255,255,255,0.08); color: rgba(255,255,255,0.8); }
.status-badge.completed .dot { background: rgba(255,255,255,0.8); }
.status-badge.paused { background: rgba(255,255,255,0.08); color: hsla(0,0%,100%,0.5); }
.status-badge.paused .dot { background: hsla(0,0%,100%,0.5); }

/* Mockup Detail */
.mockup-detail { background: rgba(255,255,255,0.02); border-left: 1px solid hsla(0,0%,100%,0.06); }

/* Mockup Toolbar */
.mockup-toolbar { display: flex; align-items: center; gap: 4px; padding: 8px 14px; background: rgba(255,255,255,0.02); border-bottom: 1px solid hsla(0,0%,100%,0.06); }
.toolbar-btn { display: inline-flex; align-items: center; gap: 4px; padding: 6px 10px; background: transparent; border: none; border-radius: 8px; font-family: var(--font-body); font-size: 0.8rem; color: hsla(0,0%,100%,0.6); cursor: pointer; transition: all 0.2s; }
.toolbar-btn:hover { background: rgba(255,255,255,0.06); color: #fff; }
.toolbar-sep { width: 1px; height: 20px; background: hsla(0,0%,100%,0.08); margin: 0 4px; }
.toolbar-spacer { flex: 1; }
```

- [ ] **Step 9:** 添加扩展流程图样式

```css
/* ───── EXTENSION FLOW ───── */
.extension-flow { display: grid; grid-template-columns: 1fr auto 1fr auto 1fr; gap: 12px; align-items: center; margin: 32px 0; }
@media (max-width: 768px) {
  .extension-flow { grid-template-columns: 1fr; }
  .extension-arrow { transform: rotate(90deg); }
}
.ext-node { border-radius: 20px; padding: 24px 20px; text-align: center; }
.ext-node-icon { width: 48px; height: 48px; border-radius: 12px; display: flex; align-items: center; justify-content: center; font-size: 22px; margin: 0 auto 12px; }
.ext-node h4 { font-family: var(--font-body); font-size: 0.95rem; font-weight: 500; margin-bottom: 4px; color: #fff; }
.ext-node p { font-size: 0.8rem; color: hsla(0,0%,100%,0.5); line-height: 1.5; }
.extension-arrow { font-size: 1.2rem; color: hsla(0,0%,100%,0.3); }
```

- [ ] **Step 10:** 添加命令表格样式

```css
/* ───── COMMAND TABLE ───── */
.cmd-table { width: 100%; border-collapse: collapse; font-size: 0.85rem; }
.cmd-table th { text-align: left; padding: 10px 14px; font-weight: 500; font-size: 0.7rem; color: hsla(0,0%,100%,0.3); text-transform: uppercase; letter-spacing: 0.06em; border-bottom: 1px solid hsla(0,0%,100%,0.06); }
.cmd-table td { padding: 10px 14px; border-bottom: 1px solid hsla(0,0%,100%,0.04); color: hsla(0,0%,100%,0.6); }
.cmd-table tr:last-child td { border-bottom: none; }
.cmd-table tr:hover td { background: rgba(255,255,255,0.02); }
.cmd-table code { font-family: var(--font-mono); font-size: 0.8rem; padding: 2px 6px; border-radius: 4px; background: rgba(255,255,255,0.06); color: #fff; }
```

- [ ] **Step 11:** 添加主题预览卡片、Tips、快捷键等辅助样式

```css
/* ───── THEME PREVIEW ───── */
.theme-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 20px; margin-top: 32px; }
@media (max-width: 640px) { .theme-grid { grid-template-columns: 1fr; } }
.theme-card { border-radius: 24px; overflow: hidden; }
.theme-preview { padding: 20px; }
.theme-preview-header { display: flex; align-items: center; gap: 10px; margin-bottom: 12px; }
.theme-preview-dots { display: flex; gap: 5px; }
.theme-preview-dot { width: 8px; height: 8px; border-radius: 50%; }
.theme-card:first-child .theme-preview-dot:nth-child(1) { background: #ff5f57; }
.theme-card:first-child .theme-preview-dot:nth-child(2) { background: #febc2e; }
.theme-card:first-child .theme-preview-dot:nth-child(3) { background: #28c840; }
.theme-card:last-child .theme-preview-dot:nth-child(1) { background: #ff5f57; }
.theme-card:last-child .theme-preview-dot:nth-child(2) { background: #febc2e; }
.theme-card:last-child .theme-preview-dot:nth-child(3) { background: #28c840; }
.theme-preview-bar { height: 4px; border-radius: 100px; margin-bottom: 10px; background: linear-gradient(90deg, hsl(213, 45%, 72%), #fff); }
.theme-preview-row { display: flex; gap: 6px; margin-bottom: 6px; }
.theme-preview-block { height: 24px; border-radius: 6px; background: rgba(255,255,255,0.06); }
.theme-preview-block:first-child { flex: 3; }
.theme-preview-block:last-child { flex: 1; }
.theme-label { padding: 10px 20px; display: flex; align-items: center; justify-content: space-between; font-size: 0.85rem; font-weight: 500; background: rgba(0,0,0,0.3); color: #fff; }
.theme-label .check { width: 18px; height: 18px; border-radius: 50%; background: #fff; display: flex; align-items: center; justify-content: center; }

/* ───── TIPS ───── */
.tip { display: flex; gap: 12px; padding: 18px 22px; border-radius: 16px; margin: 20px 0; font-size: 0.9rem; line-height: 1.6; color: hsla(0,0%,100%,0.7); }
.tip-icon { font-size: 1.1rem; flex-shrink: 0; margin-top: 2px; }
.tip strong { color: #fff; font-weight: 500; }

/* ───── SHORTCUT KEYS ───── */
.shortcut-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(260px, 1fr)); gap: 10px; }
.shortcut-item { display: flex; align-items: center; justify-content: space-between; padding: 10px 14px; border-radius: 10px; }
.shortcut-label { font-size: 0.85rem; color: hsla(0,0%,100%,0.7); }
.shortcut-key kbd { font-family: var(--font-mono); font-size: 0.75rem; padding: 3px 6px; border-radius: 4px; background: rgba(255,255,255,0.06); color: #fff; font-weight: 500; }

/* ───── FOOTER ───── */
.guide-footer { padding: 40px 0; text-align: center; border-top: 1px solid hsla(0,0%,100%,0.06); }
.guide-footer p { font-size: 0.8rem; color: hsla(0,0%,100%,0.3); line-height: 1.6; }

/* ───── RESPONSIVE ───── */
@media (max-width: 640px) {
  .container { padding: 0 20px; }
  .card-grid { grid-template-columns: 1fr; }
  .highlight-grid { grid-template-columns: 1fr; }
  .step { grid-template-columns: 52px 1fr; }
}
```

- [ ] **Step 12:** 提交

```bash
git add src-tauri/resources/user-guide.html
git commit -m "feat: add Liquid Glass styles for all documentation components"
```

---

### Task 4: 重构 HTML 区段 — 添加视频背景和 Liquid Glass 类

**Files:**
- Modify: `src-tauri/resources/user-guide.html:1194-1257`（Section 01 概览）

**Interfaces:**
- Consumes: Task 2 的 `.video-section`/`.section-inner`/`.fade-*` 结构
- Produces: 所有 9 个文档区段的视频背景包装

- [ ] **Step 1:** 将 Section 01（概览）包装为 video-section

原结构：
```html
<section>
  <div class="container">
    ...
  </div>
</section>
```

改为：
```html
<section class="video-section">
  <video autoplay loop muted playsinline>
    <source src="resources/koru-bg.mp4" type="video/mp4">
  </video>
  <div class="fade-top"></div>
  <div class="fade-bottom"></div>
  <div class="section-inner">
    <div class="container">
      ...
    </div>
  </div>
</section>
```

对卡片应用 Liquid Glass：
```html
<div class="card liquid-glass">
  <div class="card-icon liquid-glass-strong">...</div>
  <h3>多线程高速下载</h3>
  <p>...</p>
</div>
```

- [ ] **Step 2:** 将 Section 02（主界面 — Mockup）包装为 video-section

Mockup 容器应用 `.liquid-glass` 类

- [ ] **Step 3:** 将 Section 03（使用教程 — 扩展安装流程）包装为 video-section

步骤条、扩展节点应用 `.liquid-glass`

- [ ] **Step 4:** 将 Section 04（下载进度）包装为 video-section

**此区段应用 `filter: saturate(0)` 黑白视频效果：**
```html
<section class="video-section" style="filter: saturate(0);">
```

- [ ] **Step 5:** 将 Section 05–09 和 Footer 全部包装为 video-section

Section 05（任务管理）、Section 06（分类系统）、Section 07（主题切换）、Section 08（高级功能）、Section 09（FAQ）、Footer

对 FAQ 的步骤条 step-number 应用 `.liquid-glass`

- [ ] **Step 6:** 提交

```bash
git add src-tauri/resources/user-guide.html
git commit -m "feat: wrap all sections with video background and apply liquid glass classes"
```

---

### Task 5: 替换动画脚本

**Files:**
- Modify: `src-tauri/resources/user-guide.html:2138-2148`（旧 scroll 脚本）

**Interfaces:**
- Consumes: Task 1 的 `.reveal`/`.blur-word` CSS 动画类
- Produces: 滚动触发的视觉动画效果

- [ ] **Step 1:** 替换原有 IntersectionObserver 脚本为 index.html 的完整动画脚本

```html
<script>
  (function () {
    var io = new IntersectionObserver(function (entries) {
      entries.forEach(function (e) {
        if (e.isIntersecting) {
          e.target.classList.add('in');
          io.unobserve(e.target);
        }
      });
    }, { threshold: 0.15 });

    var reveals = document.querySelectorAll('.reveal');
    for (var i = 0; i < reveals.length; i++) io.observe(reveals[i]);

    // BlurText: split headings into word-by-word staggered spans
    var blurEls = document.querySelectorAll('[data-blur]');
    for (var b = 0; b < blurEls.length; b++) {
      var el = blurEls[b];
      var words = el.textContent.split(' ');
      el.textContent = '';
      words.forEach(function (w, idx) {
        var span = document.createElement('span');
        span.className = 'blur-word';
        span.textContent = w;
        span.style.transitionDelay = (idx * 0.1) + 's';
        el.appendChild(span);
        if (idx < words.length - 1) el.appendChild(document.createTextNode(' '));
      });
      var bio = new IntersectionObserver(function (entries) {
        entries.forEach(function (e) {
          if (e.isIntersecting) {
            var spans = e.target.querySelectorAll('.blur-word');
            for (var s = 0; s < spans.length; s++) spans[s].classList.add('in');
            bio.unobserve(e.target);
          }
        });
      }, { threshold: 0.2 });
      bio.observe(el);
    }
  })();
</script>
```

- [ ] **Step 2:** 在 Hero 标题添加 `data-blur` 属性

```html
<h1 class="font-heading" data-blur>Koru 使用指南</h1>
```

- [ ] **Step 3:** 为所有 `.section-title` 和 `.sec-heading` 添加 `data-blur` 属性

```html
<h2 class="section-title" data-blur>什么是 Koru？</h2>
```

- [ ] **Step 4:** 提交

```bash
git add src-tauri/resources/user-guide.html
git commit -m "feat: replace scroll animation with index.html IntersectionObserver system"
```

---

### 自检清单

- [ ] 所有 CSS 变量已替换为 index.html 的 HSL 变量
- [ ] Liquid Glass 类（`.liquid-glass`, `.liquid-glass-strong`）已就位
- [ ] 10 处视频背景（Hero + 9 个区段）已正确添加
- [ ] 一个区段使用了 `filter: saturate(0)` 黑白视频
- [ ] 所有文字颜色从颜色变量映射为白色系 (`--foreground` / `hsla(0,0%,100%,...)`)
- [ ] 所有卡片应用了 `.liquid-glass`
- [ ] 步骤条的 step-number 应用了 `.liquid-glass`
- [ ] 代码块、Mockup、表格、Tips 等组件为玻璃风格
- [ ] Google Fonts 已更新为 Instrument Serif + Barlow
- [ ] JetBrains Mono 仍然保留（代码字体）
- [ ] 动画脚本已替换，`.reveal` 类已正确分配
- [ ] 页面在浏览器中打开无报错
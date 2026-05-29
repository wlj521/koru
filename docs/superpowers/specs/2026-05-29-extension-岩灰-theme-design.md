# Extension 岩灰主题样式应用方案

## 目标

将 `design-preview/browser-extension.html` 中设计的岩灰主题 UI 应用到浏览器扩展的实际代码中，替换当前所有内联样式。

## 方案

注入 `<style>` 标签 + `vt-` 前缀作用域类名（方案 A）。

## 架构

### 样式注入机制

新建 `extension/src/styles.ts`：

```typescript
// 导出 CSS 常量
export const VT_STYLES = `...所有 CSS...`;

// 导出注入函数（幂等，只执行一次）
export function injectStyles(): void {
  if (document.querySelector('style[data-vt-injected]')) return;
  const style = document.createElement('style');
  style.dataset.vtInjected = '';
  style.textContent = VT_STYLES;
  document.documentElement.appendChild(style);
}
```

在 `content.ts` 的 `main()` 入口调用 `injectStyles()`。

### CSS 变量（主题 Token）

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
  --vt-accent: #d94526;
  --vt-accent-light: #ef5c38;
  --vt-success: #22c55e;
}
```

## 组件设计

### 1. 悬浮下载按钮

**类名：**
- `.vt-btn` — 基础按钮（深色石质底、圆角 8px、微光泽 `::before`、hover 上浮 + 边框亮起）
- `.vt-btn--loading` — 加载态（禁用交互、旋转 spinner）
- `.vt-btn--done` — 完成态（绿色调）

**不保留** `.vt-btn--accent`（橙色变体）。

**DOM 变化：**
```html
<!-- Before -->
<button style="position: fixed; z-index: 2147483647; ...all inline...">下载此视频</button>

<!-- After -->
<button class="vt-btn">下载此视频</button>
```

**JS 变化：**
- 删除 `button.style.cssText = ...` 整段赋值
- 删除 `mouseenter`/`mouseleave` 事件监听器
- 改用 `button.classList.add('vt-btn')` 
- 状态切换：`button.classList.toggle('vt-btn--loading', isLoading)`
- 仅动态值（`position: fixed`, `left`, `top`, `z-index`, `display`）保留 `style.setProperty()`

**关键样式：**
- 深色玻璃底：`background: var(--vt-stone-800)` + `border: 1px solid var(--vt-stone-600)`
- `::before` 伪元素提供顶部高光：`linear-gradient(180deg, rgba(255,255,255,0.06) 0%, transparent 50%)`
- Hover：边框变为 `var(--vt-stone-400)`，`transform: translateY(-1px)`
- 动画：`@keyframes vt-fade-in` 淡入 + 上移

### 2. 候选资源菜单

**类名（BEM）：**
- `.vt-menu` — 容器（深色背景、`all: initial` 重置）
- `.vt-menu__head` — 头部（图标 + 标题 + 关闭按钮）
- `.vt-menu__list` — 滚动列表（自定义滚动条）
- `.vt-menu__item` — 候选项（grid 布局、hover 高亮）
- `.vt-menu__quality` — 画质标签
- `.vt-menu__info` — 文字区域（标题 + 元信息）
- `.vt-menu__action` — 右侧操作图标（hover 时显示）
- `.vt-menu__foot` — 底部（快捷键提示 + 全部下载按钮）
- `.vt-menu__sep` — 分隔线
- `.vt-menu__empty` — 空状态

**画质标签颜色：**
- 4K：橙红（`rgba(217,69,38,0.12)` 底 + `#ef5c38` 字）
- 1080P：绿色调
- 720P：紫色调
- 480P：灰色调
- 仅音频：金色调

**DOM 变化：**
```html
<!-- Before -->
<div style="all: initial; position: fixed; ...all inline...">
  <button style="all: unset; display: grid; ...">
    <span style="...">1080p</span>
    <span style="..."><span style="...">标题</span><span style="...">元信息</span></span>
  </button>
</div>

<!-- After -->
<div class="vt-menu">
  <div class="vt-menu__head">...</div>
  <div class="vt-menu__list">
    <button class="vt-menu__item">
      <span class="vt-menu__quality vt-menu__quality--1080">1080P</span>
      <span class="vt-menu__info">
        <span class="vt-menu__title">标题</span>
        <span class="vt-menu__meta">元信息</span>
      </span>
      <span class="vt-menu__action">↓</span>
    </button>
  </div>
  <div class="vt-menu__foot">...</div>
</div>
```

**JS 变化：**
- 删除所有 `style.cssText` 赋值（约 15 处）
- 删除 `mouseenter`/`mouseleave` hover 监听器（2 处）
- 改用 `classList.add()` 添加类名
- 动态值用 `style.setProperty()`：`grid-template-columns` 的质量列宽、菜单 `height`

### 3. Popup 弹出面板

更新 `extension/src/popup.html` 中的 `<style>` 块：

- 背景色：`#fff` → `var(--vt-stone-900)` / `#161618`
- 文字色：`#111827` → `#e8e8ec`
- 边框色：`#e5e5e5` → `#333338`
- 标题色：`#d94526` → `#e8e8ec`（去掉品牌色）
- hover 背景：`#fdf0ed` → `#232326`
- hover 边框：`#d94526` → `#4a4a52`
- 按钮样式：深色底 + 细边框，与内容脚本统一
- 字体：添加 `DM Sans` 到 font-family

## 文件变更清单

| 文件 | 操作 | 说明 |
|------|------|------|
| `extension/src/styles.ts` | **新建** | CSS 常量 + `injectStyles()` |
| `extension/src/content.ts` | **修改** | 删除内联样式，改用类名；删除 hover 监听器；调用 `injectStyles()` |
| `extension/src/popup.html` | **修改** | 更新 `<style>` 块 |

## 不做的事

- 不引入 Shadow DOM
- 不引入 CSS-in-JS 库
- 不创建独立的 `.css` 文件（CSS 作为 TS 字符串导出，随 content.js 打包）
- 不保留橙色/强调按钮变体
- 不改变菜单的功能逻辑（只改样式）

## 验证方式

- 在 bilibili、youtube、douyin、xiaohongshu 上手动测试悬浮按钮和菜单
- 确认样式不与宿主页面冲突
- 确认 hover 状态、transition 动画、入场动画正常工作
- 确认 popup 样式与内容脚本视觉一致

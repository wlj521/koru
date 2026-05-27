# 主题切换方案实现计划

## Context

用户有 4 套设计好的简约主题（墨隐、雾白、岩灰、暖砂），需要实现主题切换功能。当前代码使用 `variables.css` 定义 CSS 变量，但三个弹出窗口（DownloadInfo/Progress/CompleteWindow）使用全量硬编码颜色且为非 scoped 样式，需要统一纳入变量体系。

## 方案概述

通过 `data-theme` 属性 + CSS 变量覆盖实现零 JS 框架耦合的主题切换。在 Pinia store 中管理当前主题，localStorage 持久化。

## 需要修改的文件

### 1. `src/styles/variables.css` — 四套主题变量定义

在 `:root` 基础上增加 `[data-theme="moyin"]`、`[data-theme="wubai"]`、`[data-theme="yanhui"]`、`[data-theme="nuansha"]` 四套变量覆盖块，每个主题完整定义所有 CSS 变量。

新增变量（补全弹窗需要的）：
- `--color-bg-overlay`: 弹窗遮罩背景
- `--color-panel-dialog`: 弹窗面板渐变
- `--color-border-dialog`: 弹窗边框
- `--font-display`: 主题可选的展示字体

四套主题关键差异：

| 主题 | 背景色 | 主色 | 字体 | 气质 |
|------|--------|------|------|------|
| dark（现有） | #11111b + 彩色渐变 | #ff8a3d | Aptos | 玻璃态 |
| moyin | #0a0a0a 纯黑 | 无强调色/白色 | DM Sans | 克制纯净 |
| wubai | #f5f3f0 浅色 | #2c2825 | Instrument Sans | 柔光暖白 |
| yanhui | #161618 深灰 | #3b82f6 | Geist | 硬朗工业 |
| nuansha | #1a1714 暖棕 | #d4a574 | Plus Jakarta Sans | 温润深色 |

### 2. `src/styles/theme.css` — 背景效果主题化

`#app` 的背景渐变、`::before` 网格线、`::after` 噪点纹理需要根据主题切换：
- 浅色主题（wubai）：反转为浅色网格、浅色噪点、无彩色渐变背景
- 其他深色主题：各自用对应的背景渐变

### 3. `src/stores/theme.ts` — 新建主题 Store

```ts
// Pinia store，管理当前主题
// - theme: 'dark' | 'moyin' | 'wubai' | 'yanhui' | 'nuansha'
// - setTheme(name): 切换主题，写 data-theme 到 document.documentElement，存 localStorage
// - 初始化时从 localStorage 读取
```

### 4. `src/main.ts` — 启动时应用已保存主题

在 `app.mount('#app')` 前调用 themeStore 的初始化，设置 `data-theme`。

### 5. `src/components/ThemeSwitcher.vue` — 新建主题切换组件

卡片式主题选择器，每个主题显示：
- 预览色块（背景色 + 主色圆点 + 文字色样本）
- 主题名称
- 选中状态高亮

### 6. `src/components/ToolBar.vue` — 集成主题切换入口

在 toolbar-spacer 后面、选项按钮之前放一个主题按钮，点击弹出 ThemeSwitcher 浮层。

### 7. 弹出窗口样式变量化（3 个文件）

**`src/components/DownloadInfoWindow.vue`**：
- `<style>` 改为 `<style scoped>` 或保持无 scoped 但用变量
- 背景渐变 → `var(--color-bg)` + 主题渐变变量
- 所有 `rgba(255,255,255,...)` → `var(--color-text-*)` / `var(--color-border-*)` / `var(--color-panel-*)`

**`src/components/DownloadProgressWindow.vue`**：同上

**`src/components/DownloadCompleteWindow.vue`**：同上

### 8. 主窗口组件硬编码值变量化

需要替换的组件中的硬编码颜色（保持现有视觉不变，只改为变量引用）：
- `DownloadRow.vue`：状态颜色 `#fb7185`、`#93c5fd` 等 → 新增 `--color-status-*` 变量
- `CategoryTree.vue`：选中渐变、图标颜色
- `DetailPanel.vue`：状态 badge 颜色
- `StatusBar.vue`：ffmpeg 状态颜色
- `DownloadTable.vue`：右键菜单颜色
- `OptionsDialog.vue`：对话框颜色
- `AddDownloadDialog.vue`：对话框颜色

## 实施顺序

1. 先建 `variables.css` 四套主题变量（不破坏现有默认主题）
2. 建 `theme.ts` store + `main.ts` 初始化
3. 改 `theme.css` 背景效果主题化
4. 建 `ThemeSwitcher.vue` + 集成到 `ToolBar.vue`
5. 逐个组件替换硬编码为变量引用
6. 最后处理三个弹出窗口

## 验证

1. `pnpm dev` 启动，确认默认主题（dark）视觉不变
2. 点击主题切换按钮，在 4 个主题间切换
3. 刷新页面，确认主题持久化
4. 检查弹出窗口（DownloadInfo/Progress/Complete）是否跟随主题
5. `npx vue-tsc --noEmit` 类型检查通过

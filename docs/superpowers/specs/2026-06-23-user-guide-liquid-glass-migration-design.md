# 用户指南 Liquid Glass 风格迁移设计

## 概述

将 `src-tauri/resources/user-guide.html`（Koru 使用指南）的视觉风格完全迁移至与 `src-tauri/resources/index.html`（Liquid Glass Agency 品牌页）一致的 Liquid Glass 玻璃拟态风格。

## 设计决策

| 维度 | 决策 |
|------|------|
| **风格复刻程度** | 1:1 完全复制 index.html 的视觉效果 |
| **内容结构** | 保留 user-guide.html 的文档结构和所有内容，只更换皮肤 |
| **字体** | Instrument Serif（标题/斜体）+ Barlow（正文西文）+ 系统默认中文字体（Microsoft YaHei/PingFang SC）+ JetBrains Mono（代码） |
| **视频** | 单视频文件 `koru-bg.mp4`（2.55MB），下载至本地 `src-tauri/resources/`，打包进安装包 |
| **视频引用** | Hero + 所有 9 个文档区段，共 10 处引用同一视频文件 |
| **黑白区段** | 保留一个区段使用 `filter: saturate(0)` 黑白视频效果，对应 index.html 的 `.stats` 区段 |

## CSS 架构

### 设计令牌（CSS 变量）
直接从 index.html 复制全部 CSS 变量：
- HSL 颜色系统：`--background: 213 45% 67%`, `--foreground: 0 0% 100%` 等
- Glass 特效：`--glass-bg`, `--glass-border`, `--glass-shadow`, `--glass-blur`
- 圆角：`--radius: 9999px`, `--radius-2xl`, `--radius-3xl`

### 核心 CSS 类（从 index.html 原样复制）
- `.liquid-glass` — 浅磨砂玻璃（`backdrop-filter: blur(4px)` + 渐变边框伪元素）
- `.liquid-glass-strong` — 深磨砂玻璃（`backdrop-filter: blur(50px)`）
- `.reveal` — 滚动渐入动画（`translateY(28px) + blur(10px) → none`）
- `.blur-word` — 逐字模糊动画（用于大标题）

### 文档特有组件样式（新增）
- `.card` — 应用 `.liquid-glass`，白色文字，磨砂背景
- `.steps` / `.step` — 玻璃 step-number，白色边框，磨砂背景
- `.code-block` — 玻璃半透明底，白色文字，JetBrains Mono
- `.mockup-container` — 玻璃卡片底，白色半透明边框
- `.cmd-table` — 透明底，白色半透明分隔线
- `.tip` / `.warning` — 玻璃半透明底，白色文字
- `.theme-card` — 玻璃风格主题预览卡片
- `.extension-flow` — 玻璃节点卡片 + 箭头连线

### 字体策略
```css
body {
  font-family: 'Barlow', 'Microsoft YaHei', 'PingFang SC', system-ui, sans-serif;
  font-weight: 300;
}
.font-heading { font-family: 'Instrument Serif', serif; font-style: italic; }
.font-body   { font-family: 'Barlow', 'Microsoft YaHei', sans-serif; }
code, pre, .font-mono { font-family: 'JetBrains Mono', monospace; }
```

## 页面布局

### 视频背景结构
每个大区段包装为：
```html
<section class="video-section">
  <video autoplay loop muted playsinline>
    <source src="resources/koru-bg.mp4" type="video/mp4">
  </video>
  <div class="fade-top"></div>     <!-- #000 到透明渐变 -->
  <div class="fade-bottom"></div>  <!-- 透明到 #000 渐变 -->
  <div class="section-inner">
    <!-- 内容 -->
  </div>
</section>
```

### 页面骨架映射
```
Hero — 视频背景 + 标题/平台标签/滚动提示
├─ 01 概览 → video-section
├─ 02 主界面 → video-section
├─ 03 使用教程 → video-section
├─ 04 下载进度 → video-section（建议黑白视频）
├─ 05 任务管理 → video-section
├─ 06 分类系统 → video-section
├─ 07 主题切换 → video-section
├─ 08 高级功能 → video-section
├─ 09 FAQ → video-section
└─ Footer → video-section
```

## 组件映射

| 当前 user-guide 组件 | Liquid Glass 迁移方式 |
|---------------------|---------------------|
| `.card` 深色卡片 | 替换为 `.liquid-glass` 磨砂玻璃卡片 |
| `.step-number` 深色圆形 | 替换为玻璃圆形 + 白色边框 |
| `.code-block` 深色代码块 | 替换为玻璃半透明底 |
| `.mockup-container` 深色模拟框 | 替换为玻璃底 + 白色半透明边框 |
| `.cmd-table` 深色表格 | 透明底 + 白色半透明分隔线 |
| `.tip` 蓝底提示 | 替换为玻璃半透明底 |
| `.theme-card` 主题卡片 | 替换为玻璃风格 |
| `.ext-node` 扩展节点 | 替换为玻璃卡片 |
| `.shortcut-item` 快捷键 | 替换为玻璃底 + 白色文字 |
| `.highlight-item` 高亮条目 | 替换为玻璃底 |

## 文字颜色映射

| 当前 CSS 变量 | 替换后的值 |
|--------------|-----------|
| `--text-primary: #e8e8f0` | `hsl(var(--foreground))` = 白色 |
| `--text-secondary: #9494a8` | `hsla(0,0%,100%,0.6)` |
| `--text-muted: #5c5c72` | `hsla(0,0%,100%,0.4)` |
| `--accent: #5b9cf5` | `hsl(213 45% 67%)`（追随 index.html 的蓝色调） |

## 动画系统
- 滚动触发动画使用 index.html 的 IntersectionObserver + CSS 类切换
- `.reveal` 类触发上移+模糊渐入
- 大标题使用 `[data-blur]` → `.blur-word` 逐字动画
- `@media (prefers-reduced-motion: reduce)` 禁用动画

## 文件清单

| 文件 | 操作 |
|------|------|
| `src-tauri/resources/koru-bg.mp4` | 新建（已下载，2.55MB） |
| `src-tauri/resources/user-guide.html` | 重写（CSS 替换 + 结构调整） |

## 实现步骤

1. 备份当前 user-guide.html
2. 嵌入 index.html 的 CSS 变量 + Liquid Glass 类 + 动画
3. 添加文档特有组件样式
4. 为每个 section 添加 video 背景结构
5. 替换文字颜色引用
6. 更新 Google Fonts 引用
7. 保留 JetBrains Mono 字体引用
8. 调整间距和内边距

const VT_STYLES = `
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
  --vt-success: #22c55e;
}
.vt-btn {
  position: fixed;
  z-index: 2147483647;
  display: none;
  align-items: center;
  height: 32px;
  padding: 0 14px;
  border: 1px solid var(--vt-stone-600);
  border-radius: 8px;
  color: #fff;
  background: var(--vt-stone-800);
  box-shadow: 0 2px 8px rgba(0,0,0,0.3), 0 8px 24px rgba(0,0,0,0.2), inset 0 1px 0 rgba(255,255,255,0.05);
  cursor: pointer;
  font: 500 13px/32px "DM Sans","Microsoft YaHei UI","Segoe UI",sans-serif;
  letter-spacing: 0;
  white-space: nowrap;
  transition: all 0.2s cubic-bezier(0.4,0,0.2,1);
}
.vt-btn__icon {
  display: inline-flex;
  align-items: center;
  margin-right: 5px;
  flex-shrink: 0;
}
.vt-btn__icon svg {
  width: 14px;
  height: 14px;
  stroke: currentColor;
  fill: none;
  stroke-width: 2;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.vt-btn:hover {
  border-color: var(--vt-stone-400);
  box-shadow: 0 2px 8px rgba(0,0,0,0.3), 0 8px 28px rgba(0,0,0,0.25), inset 0 1px 0 rgba(255,255,255,0.07);
  transform: translateY(-1px);
}
.vt-btn:active {
  transform: translateY(0);
  box-shadow: 0 1px 2px rgba(0,0,0,0.4), inset 0 1px 3px rgba(0,0,0,0.2);
}
.vt-btn--loading {
  pointer-events: none;
  opacity: 0.85;
}
.vt-btn--loading .vt-btn__icon {
  display: none;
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
.vt-btn--done {
  color: var(--vt-success);
  background: rgba(34,197,94,0.1);
  border-color: rgba(34,197,94,0.25);
}
@keyframes vt-spin {
  to { transform: rotate(360deg); }
}

.vt-menu {
  all: initial;
  position: fixed;
  z-index: 2147483647;
  min-width: 280px;
  max-width: min(520px, 90vw);
  width: fit-content;
  display: block;
  box-sizing: border-box;
  padding: 4px;
  overflow-y: auto;
  overscroll-behavior: contain;
  color: #1a1a1a;
  background: #fff;
  border: 1px solid #e2e3e5;
  border-radius: 9px;
  box-shadow: 0 2px 8px rgba(0,0,0,0.06), 0 10px 28px rgba(0,0,0,0.12);
  pointer-events: auto;
  font: 400 12px/1.35 "DM Sans","Microsoft YaHei UI","Segoe UI",sans-serif;
  animation: vt-dropdown-in 0.25s cubic-bezier(0.34,1.56,0.64,1) both;
}
.vt-menu::-webkit-scrollbar { width: 5px; }
.vt-menu::-webkit-scrollbar-track { background: transparent; }
.vt-menu::-webkit-scrollbar-thumb { background: #d0d0d0; border-radius: 10px; }
/* 单行标题栏：标题最多两行（长标题不再被压成一条细缝），右侧留选项数 */
.vt-menu__head {
  margin: -4px -4px 4px;
  padding: 8px 9px;
  border-bottom: 1px solid #eceef0;
  display: flex;
  align-items: flex-start;
  gap: 8px;
}
.vt-menu__head-icon {
  flex-shrink: 0;
  width: 22px;
  height: 22px;
  margin-top: 1px;
  border-radius: 6px;
  background: rgba(217,69,38,0.08);
  display: flex;
  align-items: center;
  justify-content: center;
}
.vt-menu__head-icon svg {
  width: 12px;
  height: 12px;
  stroke: #d94526;
  fill: none;
  stroke-width: 1.9;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.vt-menu__head-title {
  flex: 1;
  min-width: 0;
  display: -webkit-box;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  overflow: hidden;
  color: #1a1a1a;
  font-size: 12px;
  font-weight: 600;
  line-height: 1.45;
  overflow-wrap: anywhere;
}
.vt-menu__head-count {
  flex-shrink: 0;
  margin-top: 1px;
  color: #a0a0a8;
  font-size: 10.5px;
  font-variant-numeric: tabular-nums;
}
.vt-menu__list {
  padding: 2px 0;
}
.vt-menu__item {
  all: unset;
  display: grid;
  grid-template-columns: auto minmax(0, 1fr) auto;
  align-items: center;
  gap: 10px;
  width: 100%;
  min-height: 30px;
  padding: 3px 8px 3px 8px;
  box-sizing: border-box;
  border-radius: 5px;
  /* 档位色以 RGB 三元组注入，色条、hover、体积条共用同一套颜色 */
  --vt-tier-rgb: 107,114,128;
  /* 左侧色条按清晰度档位着色；文字保持中性，整列更容易扫读 */
  border-left: 3px solid transparent;
  color: #1a1a1a;
  background: transparent;
  cursor: pointer;
  text-align: left;
  letter-spacing: 0;
  font: 400 12px/1.35 "DM Sans","Microsoft YaHei UI","Segoe UI",sans-serif;
  transition: background 0.12s, border-color 0.12s;
}
/* hover / active 的底色跟着档位色走，和左侧色条保持同一色系 */
.vt-menu__item:hover {
  background: rgba(var(--vt-tier-rgb), 0.07);
}
.vt-menu__item:active {
  background: rgba(var(--vt-tier-rgb), 0.12);
}
.vt-menu__item:focus-visible {
  background: rgba(1,194,195,0.08);
  outline: 2px solid rgba(1,194,195,0.55);
  outline-offset: -2px;
}
/* 分辨率：等宽数字 + 加粗，取代原来的彩色胶囊 */
.vt-menu__quality {
  min-width: 46px;
  color: #27272a;
  font-size: 12px;
  font-weight: 700;
  letter-spacing: 0.3px;
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}
.vt-menu__item--4k { --vt-tier-rgb: 217,69,38; border-left-color: #f0a596; }
.vt-menu__item--1080 { --vt-tier-rgb: 34,197,94; border-left-color: #8ad5a7; }
.vt-menu__item--720 { --vt-tier-rgb: 99,102,241; border-left-color: #a7aafa; }
.vt-menu__item--480 { --vt-tier-rgb: 20,184,166; border-left-color: #7fd3cb; }
.vt-menu__item--audio { --vt-tier-rgb: 245,158,11; border-left-color: #f2c98d; }
.vt-menu__item--m3u8 { --vt-tier-rgb: 59,130,246; border-left-color: #a9c6f8; }
.vt-menu__item--default { --vt-tier-rgb: 107,114,128; border-left-color: #d8d8dc; }

/* 最高档：整行浅色高亮 + 色条加深（hover 也固定用这一档的红色） */
.vt-menu__item--best {
  --vt-tier-rgb: 217,69,38;
  background: rgba(217,69,38,0.045);
  border-left-color: #d94526;
}
.vt-menu__item--best .vt-menu__quality {
  color: #d94526;
}
.vt-menu__item--best:hover {
  background: rgba(217,69,38,0.09);
}
/* 体积条：以最大候选为基准的相对大小，比纯数字更容易横向比较 */
.vt-menu__meter {
  width: 48px;
  height: 4px;
  flex-shrink: 0;
  border-radius: 2px;
  background: #e7eaed;
  overflow: hidden;
}
.vt-menu__meter i {
  display: block;
  height: 100%;
  border-radius: 2px;
  background: #a8b0b8;
}
.vt-menu__item--best .vt-menu__meter i {
  background: rgba(217,69,38,0.62);
}
/* 规格：单行，占满剩余宽度，超出省略 */
.vt-menu__spec {
  min-width: 0;
  overflow: hidden;
  color: #52525b;
  font-size: 11px;
  font-variant-numeric: tabular-nums;
  text-overflow: ellipsis;
  white-space: nowrap;
}
/* 右列：提醒 / 大小 / 最高标记，全部单行右对齐 */
.vt-menu__aside {
  display: flex;
  align-items: center;
  gap: 6px;
}
.vt-menu__flag {
  height: 15px;
  padding: 0 4px;
  border-radius: 3px;
  color: #b45309;
  background: rgba(245,158,11,0.1);
  font-size: 9.5px;
  line-height: 15px;
}
.vt-menu__size {
  min-width: 58px;
  color: #52525b;
  font-size: 11px;
  font-variant-numeric: tabular-nums;
  text-align: right;
  white-space: nowrap;
}
.vt-menu__badge {
  height: 15px;
  padding: 0 4px;
  border-radius: 3px;
  background: #f2f3f5;
  color: #71717a;
  font-size: 9.5px;
  line-height: 15px;
  letter-spacing: 0.2px;
}
.vt-menu__badge--best {
  background: rgba(217,69,38,0.09);
  color: #d94526;
}
.vt-menu__sep {
  height: 1px;
  background: #eceef0;
  margin: 3px 6px;
}
.vt-menu__foot {
  padding: 8px 14px;
  border-top: 1px solid #eee;
  display: flex;
  align-items: center;
  justify-content: space-between;
}
.vt-menu__foot-hint {
  font-size: 11px;
  color: #aaa;
  display: flex;
  align-items: center;
  gap: 4px;
}
.vt-menu__foot-hint kbd {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 16px;
  height: 16px;
  padding: 0 3px;
  border-radius: 3px;
  background: #f5f5f5;
  border: 1px solid #e0e0e0;
  font-family: inherit;
  font-size: 10px;
  color: #888;
  line-height: 1;
}
.vt-menu__foot-btn {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 26px;
  padding: 0 10px;
  border: 1px solid #e0e0e0;
  border-radius: 5px;
  background: #fff;
  color: #1a1a1a;
  font-family: inherit;
  font-size: 12px;
  font-weight: 500;
  cursor: pointer;
  transition: all 0.15s;
}
.vt-menu__foot-btn:hover {
  background: #f5f5f5;
}
.vt-menu__foot-btn svg {
  width: 12px;
  height: 12px;
  stroke: currentColor;
  fill: none;
  stroke-width: 1.8;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.vt-menu__empty {
  padding: 28px 24px;
  text-align: center;
}
.vt-menu__empty-icon {
  width: 40px;
  height: 40px;
  border-radius: 50%;
  background: #f5f5f5;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  margin-bottom: 10px;
  color: #bbb;
}
.vt-menu__empty-icon svg {
  width: 20px;
  height: 20px;
  stroke: currentColor;
  fill: none;
  stroke-width: 1.5;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.vt-menu__empty-title {
  font-size: 12px;
  font-weight: 500;
  color: #888;
  margin-bottom: 4px;
}
.vt-menu__empty-desc {
  font-size: 11px;
  color: #aaa;
  line-height: 1.5;
}
@keyframes vt-dropdown-in {
  from { opacity: 0; transform: translateY(-8px) scale(0.97); }
  to   { opacity: 1; transform: translateY(0) scale(1); }
}
`;

let vtStylesInjected = false;
export function injectStyles(): void {
  if (vtStylesInjected) return;
  if (document.querySelector('style[data-vt-injected]')) {
    vtStylesInjected = true;
    return;
  }
  const style = document.createElement('style');
  style.dataset.vtInjected = '';
  style.textContent = VT_STYLES;
  document.documentElement.appendChild(style);
  vtStylesInjected = true;
}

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
  padding: 6px;
  overflow-y: auto;
  overscroll-behavior: contain;
  color: #1a1a1a;
  background: #fff;
  border: 1px solid #e0e0e0;
  border-radius: 10px;
  box-shadow: 0 4px 12px rgba(0,0,0,0.08), 0 12px 32px rgba(0,0,0,0.12);
  pointer-events: auto;
  font: 400 12px/1.35 "DM Sans","Microsoft YaHei UI","Segoe UI",sans-serif;
  animation: vt-dropdown-in 0.25s cubic-bezier(0.34,1.56,0.64,1) both;
}
.vt-menu::-webkit-scrollbar { width: 5px; }
.vt-menu::-webkit-scrollbar-track { background: transparent; }
.vt-menu::-webkit-scrollbar-thumb { background: #d0d0d0; border-radius: 10px; }
.vt-menu__head {
  padding: 10px 14px 8px;
  border-bottom: 1px solid #eee;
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
  width: 24px;
  height: 24px;
  border-radius: 5px;
  background: rgba(217,69,38,0.08);
  display: flex;
  align-items: center;
  justify-content: center;
}
.vt-menu__head-icon svg {
  width: 14px;
  height: 14px;
  stroke: #d94526;
  fill: none;
  stroke-width: 1.8;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.vt-menu__head-title {
  font-size: 12px;
  font-weight: 500;
  color: #1a1a1a;
}
.vt-menu__head-count {
  font-size: 11px;
  color: #999;
  font-weight: 400;
}
.vt-menu__head-close {
  width: 22px;
  height: 22px;
  border: none;
  background: transparent;
  color: #999;
  cursor: pointer;
  border-radius: 4px;
  display: flex;
  align-items: center;
  justify-content: center;
  transition: all 0.15s;
}
.vt-menu__head-close:hover {
  background: #f0f0f0;
  color: #333;
}
.vt-menu__head-close svg {
  width: 12px;
  height: 12px;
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
  min-height: 36px;
  padding: 6px 12px;
  box-sizing: border-box;
  border-radius: 6px;
  color: #1a1a1a;
  background: transparent;
  cursor: pointer;
  text-align: left;
  letter-spacing: 0;
  font: 400 12px/1.35 "DM Sans","Microsoft YaHei UI","Segoe UI",sans-serif;
  transition: background 0.12s;
}
.vt-menu__item:hover {
  background: #f5f5f5;
}
.vt-menu__item:active {
  background: #eaeaea;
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
  background: rgba(217,69,38,0.08);
  color: #d94526;
  border: 1px solid rgba(217,69,38,0.15);
}
.vt-menu__quality--1080 {
  background: rgba(34,197,94,0.06);
  color: #16a34a;
  border: 1px solid rgba(34,197,94,0.12);
}
.vt-menu__quality--720 {
  background: rgba(99,102,241,0.06);
  color: #6366f1;
  border: 1px solid rgba(99,102,241,0.12);
}
.vt-menu__quality--480 {
  background: rgba(20,184,166,0.06);
  color: #0d9488;
  border: 1px solid rgba(20,184,166,0.12);
}
.vt-menu__quality--audio {
  background: rgba(245,158,11,0.06);
  color: #d97706;
  border: 1px solid rgba(245,158,11,0.12);
}
.vt-menu__quality--m3u8 {
  background: rgba(59,130,246,0.06);
  color: #2563eb;
  border: 1px solid rgba(59,130,246,0.12);
}
.vt-menu__quality--default {
  background: rgba(107,114,128,0.06);
  color: #4b5563;
  border: 1px solid rgba(107,114,128,0.12);
}
.vt-menu__info {
  min-width: 0;
  display: grid;
  gap: 1px;
  padding-left: 4px;
}
.vt-menu__title {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: #1a1a1a;
  font-size: 12px;
}
.vt-menu__meta {
  overflow: hidden;
  color: #999;
  white-space: nowrap;
  text-overflow: ellipsis;
  font-size: 11px;
}
.vt-menu__meta--4k { color: #d94526; }
.vt-menu__meta--1080 { color: #16a34a; }
.vt-menu__meta--720 { color: #6366f1; }
.vt-menu__meta--480 { color: #0d9488; }
.vt-menu__meta--audio { color: #d97706; }
.vt-menu__meta--m3u8 { color: #2563eb; }
.vt-menu__meta--default { color: #4b5563; }
.vt-menu__title--4k { color: #d94526; }
.vt-menu__title--1080 { color: #16a34a; }
.vt-menu__title--720 { color: #6366f1; }
.vt-menu__title--480 { color: #0d9488; }
.vt-menu__title--audio { color: #d97706; }
.vt-menu__title--m3u8 { color: #2563eb; }
.vt-menu__title--default { color: #4b5563; }
.vt-menu__sep {
  height: 1px;
  background: #eee;
  margin: 4px 12px;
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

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

const VT_STYLES = `
:root {
  --vt-bg: rgba(18, 19, 24, 0.94);
  --vt-bg-elevated: rgba(35, 37, 44, 0.92);
  --vt-border: rgba(255, 255, 255, 0.11);
  --vt-border-soft: rgba(255, 255, 255, 0.07);
  --vt-text: #f1f2f4;
  --vt-text-secondary: #b4b8c2;
  --vt-text-muted: #858b98;
  --vt-text-faint: #626977;
  --vt-accent: #01c2c3;
  --vt-accent-soft: rgba(1, 194, 195, 0.12);
  --vt-accent-border: rgba(1, 194, 195, 0.24);
  --vt-warning: #f3c66d;
  --vt-success: #34d399;
  --vt-mono: "JetBrains Mono", "Cascadia Mono", "SF Mono", Consolas, monospace;
}

.vt-btn {
  position: fixed;
  z-index: 2147483647;
  display: none;
  align-items: center;
  height: 34px;
  padding: 0 14px;
  border: 1px solid var(--vt-border);
  border-radius: 10px;
  color: #fff;
  background: var(--vt-bg);
  box-shadow: 0 12px 34px rgba(0, 0, 0, 0.32), inset 0 1px 0 rgba(255, 255, 255, 0.06);
  backdrop-filter: blur(18px) saturate(1.25);
  -webkit-backdrop-filter: blur(18px) saturate(1.25);
  cursor: pointer;
  font: 600 13px/32px "DM Sans", "Microsoft YaHei UI", "Segoe UI", sans-serif;
  letter-spacing: 0;
  white-space: nowrap;
  transition: border-color 0.16s ease, background 0.16s ease, transform 0.16s ease, box-shadow 0.16s ease;
}

.vt-btn__icon {
  display: inline-flex;
  align-items: center;
  margin-right: 6px;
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
  border-color: var(--vt-accent-border);
  background: rgba(24, 26, 32, 0.98);
  box-shadow: 0 14px 38px rgba(0, 0, 0, 0.4), 0 0 0 1px rgba(1, 194, 195, 0.06);
  transform: translateY(-1px);
}

.vt-btn:active {
  transform: translateY(0);
  box-shadow: 0 4px 14px rgba(0, 0, 0, 0.34), inset 0 1px 3px rgba(0, 0, 0, 0.28);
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
  border: 2px solid rgba(255, 255, 255, 0.2);
  border-top-color: var(--vt-accent);
  border-radius: 50%;
  animation: vt-spin 0.7s linear infinite;
  margin-right: 6px;
  vertical-align: middle;
}

.vt-btn--done {
  color: var(--vt-success);
  background: rgba(52, 211, 153, 0.1);
  border-color: rgba(52, 211, 153, 0.24);
}

@keyframes vt-spin {
  to { transform: rotate(360deg); }
}

.vt-menu {
  all: initial;
  position: fixed;
  z-index: 2147483647;
  box-sizing: border-box;
  width: min(392px, calc(100vw - 16px));
  min-width: min(340px, calc(100vw - 16px));
  max-width: calc(100vw - 16px);
  display: block;
  padding: 6px;
  overflow-y: auto;
  overscroll-behavior: contain;
  color: var(--vt-text);
  background: var(--vt-bg);
  border: 1px solid var(--vt-border);
  border-radius: 14px;
  box-shadow: 0 22px 60px rgba(0, 0, 0, 0.46), inset 0 1px 0 rgba(255, 255, 255, 0.055);
  backdrop-filter: blur(22px) saturate(1.3);
  -webkit-backdrop-filter: blur(22px) saturate(1.3);
  color-scheme: dark;
  pointer-events: auto;
  font: 400 12px/1.4 "DM Sans", "Microsoft YaHei UI", "Segoe UI", sans-serif;
  -webkit-font-smoothing: antialiased;
  animation: vt-dropdown-in 0.18s ease-out both;
}

.vt-menu * {
  box-sizing: border-box;
}

.vt-menu::-webkit-scrollbar {
  width: 5px;
}

.vt-menu::-webkit-scrollbar-track {
  background: transparent;
}

.vt-menu::-webkit-scrollbar-thumb {
  background: rgba(255, 255, 255, 0.14);
  border-radius: 10px;
}

.vt-menu__head {
  display: flex;
  align-items: center;
  gap: 10px;
  margin: -6px -6px 4px;
  padding: 12px 12px 10px;
  border-bottom: 1px solid var(--vt-border-soft);
  background: rgba(255, 255, 255, 0.025);
  border-radius: 14px 14px 0 0;
}

.vt-menu__head-icon {
  width: 30px;
  height: 30px;
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  justify-content: center;
  border: 1px solid var(--vt-accent-border);
  border-radius: 9px;
  color: var(--vt-accent);
  background: var(--vt-accent-soft);
}

.vt-menu__head-icon svg {
  width: 14px;
  height: 14px;
  stroke: currentColor;
  fill: none;
  stroke-width: 1.9;
  stroke-linecap: round;
  stroke-linejoin: round;
}

.vt-menu__head-title {
  flex: 1;
  min-width: 0;
  display: -webkit-box;
  overflow: hidden;
  color: var(--vt-text);
  font-size: 13px;
  font-weight: 600;
  line-height: 1.4;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  line-clamp: 2;
  overflow-wrap: anywhere;
}

.vt-menu__head-count {
  flex: 0 0 auto;
  padding: 3px 7px;
  border: 1px solid var(--vt-border-soft);
  border-radius: 999px;
  color: var(--vt-text-muted);
  background: rgba(255, 255, 255, 0.04);
  font-size: 10px;
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}

.vt-menu__group {
  padding: 0 1px 2px;
}

.vt-menu__group + .vt-menu__group {
  margin-top: 3px;
  padding-top: 4px;
  border-top: 1px solid var(--vt-border-soft);
}

.vt-menu__group-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 7px 9px 4px;
}

.vt-menu__group-label {
  color: var(--vt-text-secondary);
  font-size: 10.5px;
  font-weight: 700;
  letter-spacing: 0.08em;
  line-height: 1;
}

.vt-menu__group-count {
  color: var(--vt-text-faint);
  font-size: 10px;
  font-variant-numeric: tabular-nums;
  line-height: 1;
}

.vt-menu__item {
  all: unset;
  box-sizing: border-box;
  display: grid;
  grid-template-columns: 46px minmax(0, 1fr) auto;
  align-items: center;
  gap: 10px;
  width: 100%;
  min-height: 42px;
  padding: 6px 9px;
  border: 1px solid transparent;
  border-radius: 9px;
  color: var(--vt-text);
  background: transparent;
  cursor: pointer;
  text-align: left;
  font: 400 12px/1.35 "DM Sans", "Microsoft YaHei UI", "Segoe UI", sans-serif;
  letter-spacing: 0;
  transition: background 0.14s ease, border-color 0.14s ease;
}

.vt-menu__item:hover {
  background: rgba(1, 194, 195, 0.11);
  border-color: var(--vt-accent-border);
}

.vt-menu__item:active {
  background: rgba(1, 194, 195, 0.17);
  border-color: rgba(1, 194, 195, 0.34);
}

.vt-menu__item:focus-visible {
  outline: 2px solid var(--vt-accent-border);
  outline-offset: -2px;
}

.vt-menu__item--best {
  background: transparent;
  border-color: transparent;
}

.vt-menu__codec {
  height: 25px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  padding: 0 6px;
  border: 1px solid var(--vt-border-soft);
  border-radius: 6px;
  color: #dbdee5;
  background: rgba(255, 255, 255, 0.055);
  font: 600 10.5px/1 var(--vt-mono);
  letter-spacing: 0.02em;
  white-space: nowrap;
}

.vt-menu__item--best .vt-menu__codec {
  color: #7cecec;
  border-color: var(--vt-accent-border);
  background: rgba(1, 194, 195, 0.1);
}

.vt-menu__item:hover .vt-menu__codec {
  color: #8ceff0;
  border-color: var(--vt-accent-border);
}

.vt-menu__spec {
  min-width: 0;
  overflow: hidden;
  color: var(--vt-text-secondary);
  font-size: 11.5px;
  font-variant-numeric: tabular-nums;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.vt-menu__aside {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 6px;
}

.vt-menu__format {
  height: 18px;
  display: inline-flex;
  align-items: center;
  padding: 0 5px;
  border: 1px solid var(--vt-border-soft);
  border-radius: 4px;
  color: var(--vt-text-muted);
  background: rgba(255, 255, 255, 0.04);
  font: 600 9.5px/1 var(--vt-mono);
  letter-spacing: 0.03em;
}

.vt-menu__size {
  min-width: 54px;
  color: var(--vt-text-muted);
  font-size: 10.5px;
  font-variant-numeric: tabular-nums;
  text-align: right;
  white-space: nowrap;
}

.vt-menu__flag {
  height: 18px;
  display: inline-flex;
  align-items: center;
  padding: 0 6px;
  border: 1px solid rgba(245, 158, 11, 0.2);
  border-radius: 999px;
  color: var(--vt-warning);
  background: rgba(245, 158, 11, 0.1);
  font-size: 9.5px;
  white-space: nowrap;
}

.vt-menu__badge {
  height: 18px;
  display: inline-flex;
  align-items: center;
  padding: 0 6px;
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.06);
  color: var(--vt-text-muted);
  font-size: 9.5px;
  line-height: 1;
  white-space: nowrap;
}

.vt-menu__badge--best {
  border: 1px solid var(--vt-accent-border);
  color: #72e7e8;
  background: rgba(1, 194, 195, 0.12);
  font-weight: 600;
}

.vt-notice {
  all: initial;
  position: fixed;
  right: 16px;
  bottom: 16px;
  z-index: 2147483647;
  box-sizing: border-box;
  width: min(360px, calc(100vw - 32px));
  display: flex;
  align-items: flex-start;
  gap: 10px;
  padding: 12px 10px 12px 14px;
  color: var(--vt-text);
  background: var(--vt-bg);
  border: 1px solid var(--vt-border);
  border-left: 3px solid var(--vt-warning);
  border-radius: 12px;
  box-shadow: 0 18px 48px rgba(0, 0, 0, 0.42), inset 0 1px 0 rgba(255, 255, 255, 0.05);
  backdrop-filter: blur(20px) saturate(1.25);
  -webkit-backdrop-filter: blur(20px) saturate(1.25);
  color-scheme: dark;
  pointer-events: auto;
  font: 400 12px/1.5 "DM Sans", "Microsoft YaHei UI", "Segoe UI", sans-serif;
  -webkit-font-smoothing: antialiased;
  animation: vt-notice-in 0.18s ease-out both;
}

.vt-notice * {
  box-sizing: border-box;
}

.vt-notice__icon {
  flex: 0 0 auto;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 24px;
  height: 24px;
  margin-top: 1px;
  color: var(--vt-warning);
}

.vt-notice__icon svg {
  width: 17px;
  height: 17px;
  stroke: currentColor;
  fill: none;
  stroke-width: 1.8;
  stroke-linecap: round;
  stroke-linejoin: round;
}

.vt-notice__body {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 3px;
}

.vt-notice__title {
  color: var(--vt-text);
  font-size: 12px;
  font-weight: 600;
  line-height: 1.4;
}

.vt-notice__text {
  color: var(--vt-text-secondary);
  font-size: 11.5px;
  line-height: 1.45;
}

.vt-notice__close {
  all: unset;
  flex: 0 0 auto;
  width: 20px;
  height: 20px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border-radius: 6px;
  color: var(--vt-text-muted);
  cursor: pointer;
  font: 400 16px/1 "DM Sans", "Microsoft YaHei UI", "Segoe UI", sans-serif;
}

.vt-notice__close:hover {
  color: var(--vt-text);
  background: rgba(255, 255, 255, 0.07);
}

@keyframes vt-notice-in {
  from {
    opacity: 0;
    transform: translateY(8px);
  }
  to {
    opacity: 1;
    transform: translateY(0);
  }
}

@keyframes vt-dropdown-in {
  from {
    opacity: 0;
    transform: translateY(-6px) scale(0.985);
  }
  to {
    opacity: 1;
    transform: translateY(0) scale(1);
  }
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

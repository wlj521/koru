import sharp from 'sharp';
import icoEndec from 'ico-endec';
import { mkdir, writeFile } from 'fs/promises';
import { join } from 'path';

const { Encoder } = icoEndec;

const ROOT = join(import.meta.dirname, '..');

// Main app icon SVG — 岩灰主题 箭头盾形
const APP_ICON_SVG = `<svg width="192" height="192" viewBox="0 0 192 192" fill="none" xmlns="http://www.w3.org/2000/svg">
  <rect x="8" y="8" width="176" height="176" rx="40" fill="#161618" stroke="#27272a" stroke-width="1.5"/>
  <path d="M96 56 L96 124" stroke="#ffffff" stroke-width="10" stroke-linecap="round"/>
  <path d="M72 104 L96 128 L120 104" stroke="#ffffff" stroke-width="10" stroke-linecap="round" stroke-linejoin="round" fill="none"/>
  <path d="M64 144 L128 144" stroke="#ffffff" stroke-width="6" stroke-linecap="round" opacity="0.3"/>
</svg>`;

// Small icon SVG — simplified for small sizes (no gradients, solid colors)
function smallIconSvg(size) {
  const sw = size <= 32 ? 8 : 6;
  const lw = size <= 32 ? 5 : 4;
  return `<svg width="${size}" height="${size}" viewBox="0 0 192 192" fill="none" xmlns="http://www.w3.org/2000/svg">
  <rect x="8" y="8" width="176" height="176" rx="40" fill="#161618" stroke="#27272a" stroke-width="4"/>
  <path d="M96 56 L96 124" stroke="#ffffff" stroke-width="${sw}" stroke-linecap="round"/>
  <path d="M72 104 L96 128 L120 104" stroke="#ffffff" stroke-width="${sw}" stroke-linecap="round" stroke-linejoin="round" fill="none"/>
  ${size > 16 ? `<path d="M64 144 L128 144" stroke="#ffffff" stroke-width="${lw}" stroke-linecap="round" opacity="0.3"/>` : ''}
</svg>`;
}

async function generatePng(svg, size, outputPath) {
  await sharp(Buffer.from(svg))
    .resize(size, size)
    .png()
    .toFile(outputPath);
  console.log(`  ✓ ${outputPath}`);
}

async function generateAll() {
  const tsDir = join(ROOT, 'src-tauri', 'icons');
  const pubDir = join(ROOT, 'public');
  const extDir = join(ROOT, 'extension');

  await Promise.all([mkdir(tsDir, { recursive: true }), mkdir(pubDir, { recursive: true })]);

  console.log('Generating Tauri app icons...');
  await generatePng(APP_ICON_SVG, 32, join(tsDir, '32x32.png'));
  await generatePng(APP_ICON_SVG, 128, join(tsDir, '128x128.png'));
  // Window icon: 256x256 with thicker strokes for taskbar clarity
  const windowIconSvg = `<svg width="256" height="256" viewBox="0 0 192 192" fill="none" xmlns="http://www.w3.org/2000/svg">
    <rect x="8" y="8" width="176" height="176" rx="40" fill="#161618" stroke="#27272a" stroke-width="3"/>
    <path d="M96 52 L96 124" stroke="#ffffff" stroke-width="10" stroke-linecap="round"/>
    <path d="M66 98 L96 128 L126 98" stroke="#ffffff" stroke-width="10" stroke-linecap="round" stroke-linejoin="round" fill="none"/>
    <path d="M58 148 L134 148" stroke="#ffffff" stroke-width="6" stroke-linecap="round" opacity="0.3"/>
  </svg>`;
  await generatePng(windowIconSvg, 256, join(tsDir, 'icon.png'));
  await generatePng(smallIconSvg(32), 32, join(tsDir, 'temp_32.png'));
  console.log('Generating frontend favicon...');
  await generatePng(APP_ICON_SVG, 512, join(pubDir, 'app-icon.png'));

  console.log('Generating Chrome extension icons...');
  await generatePng(smallIconSvg(16), 16, join(extDir, 'icon16.png'));
  await generatePng(smallIconSvg(48), 48, join(extDir, 'icon48.png'));
  await generatePng(APP_ICON_SVG, 128, join(extDir, 'icon128.png'));

  // Generate ICO — bold small sizes filling the canvas
  console.log('Generating icon.ico...');

  // 16x16: arrow fills nearly entire canvas
  const ico16svg = `<svg width="16" height="16" viewBox="0 0 16 16" fill="none" xmlns="http://www.w3.org/2000/svg">
  <rect x="0" y="0" width="16" height="16" rx="3" fill="#161618"/>
  <path d="M8 0 L8 12" stroke="#ffffff" stroke-width="2.5" stroke-linecap="round"/>
  <path d="M3.5 7 L8 12 L12.5 7" stroke="#ffffff" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round" fill="none"/>
  <path d="M2.5 14.5 L13.5 14.5" stroke="#ffffff" stroke-width="1.5" stroke-linecap="round" opacity="0.3"/>
</svg>`;

  // 24x24: arrow fills canvas
  const ico24svg = `<svg width="24" height="24" viewBox="0 0 24 24" fill="none" xmlns="http://www.w3.org/2000/svg">
  <rect x="0" y="0" width="24" height="24" rx="5" fill="#161618"/>
  <path d="M12 1 L12 18" stroke="#ffffff" stroke-width="3.5" stroke-linecap="round"/>
  <path d="M5 10 L12 18 L19 10" stroke="#ffffff" stroke-width="3.5" stroke-linecap="round" stroke-linejoin="round" fill="none"/>
  <path d="M4 22 L20 22" stroke="#ffffff" stroke-width="2" stroke-linecap="round" opacity="0.6"/>
</svg>`;

  // 32x32
  const ico32svg = `<svg width="32" height="32" viewBox="0 0 32 32" fill="none" xmlns="http://www.w3.org/2000/svg">
  <rect x="0" y="0" width="32" height="32" rx="7" fill="#161618"/>
  <path d="M16 2 L16 24" stroke="#ffffff" stroke-width="4" stroke-linecap="round"/>
  <path d="M7 15 L16 25 L25 15" stroke="#ffffff" stroke-width="4" stroke-linecap="round" stroke-linejoin="round" fill="none"/>
  <path d="M5 29 L27 29" stroke="#ffffff" stroke-width="2.5" stroke-linecap="round" opacity="0.5"/>
</svg>`;

  // 48x48
  const ico48svg = `<svg width="48" height="48" viewBox="0 0 48 48" fill="none" xmlns="http://www.w3.org/2000/svg">
  <rect x="0" y="0" width="48" height="48" rx="10" fill="#161618"/>
  <path d="M24 4 L24 35" stroke="#ffffff" stroke-width="5" stroke-linecap="round"/>
  <path d="M13 23 L24 35 L35 23" stroke="#ffffff" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" fill="none"/>
  <path d="M9 43 L39 43" stroke="#ffffff" stroke-width="3.5" stroke-linecap="round" opacity="0.5"/>
</svg>`;

  // 64x64 — medium size for high-DPI taskbar icons
  const ico64svg = `<svg width="64" height="64" viewBox="0 0 64 64" fill="none" xmlns="http://www.w3.org/2000/svg">
  <rect x="0" y="0" width="64" height="64" rx="14" fill="#161618"/>
  <path d="M32 4 L32 48" stroke="#ffffff" stroke-width="5" stroke-linecap="round"/>
  <path d="M17 33 L32 48 L47 33" stroke="#ffffff" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" fill="none"/>
  <path d="M12 58 L52 58" stroke="#ffffff" stroke-width="3" stroke-linecap="round" opacity="0.4"/>
</svg>`;

  // 96x96 — large size for high-DPI file manager icons
  const ico96svg = `<svg width="96" height="96" viewBox="0 0 96 96" fill="none" xmlns="http://www.w3.org/2000/svg">
  <rect x="0" y="0" width="96" height="96" rx="20" fill="#161618"/>
  <path d="M48 6 L48 70" stroke="#ffffff" stroke-width="7" stroke-linecap="round"/>
  <path d="M26 50 L48 72 L70 50" stroke="#ffffff" stroke-width="7" stroke-linecap="round" stroke-linejoin="round" fill="none"/>
  <path d="M20 86 L76 86" stroke="#ffffff" stroke-width="4" stroke-linecap="round" opacity="0.4"/>
</svg>`;

  // Popup window icon SVG — same as 64x64 but used for set_icon() on sub-windows
  const popupWindowIconSvg = ico64svg;

  // Generate popup-icon.png right here where the SVG is defined
  await generatePng(popupWindowIconSvg, 64, join(tsDir, 'popup-icon.png'));

  const icoSizes = [
    { size: 16, svg: ico16svg },
    { size: 24, svg: ico24svg },
    { size: 32, svg: ico32svg },
    { size: 48, svg: ico48svg },
    { size: 64, svg: ico64svg },
    { size: 96, svg: ico96svg },
    { size: 256, svg: windowIconSvg },
  ];
  const icoImages = [];
  for (const { svg } of icoSizes) {
    const buf = await sharp(Buffer.from(svg))
      .png()
      .toBuffer();
    icoImages.push(buf);
  }

  const icoEncoder = new Encoder(icoImages);
  const icoBuf = icoEncoder.encode();
  await writeFile(join(tsDir, 'icon.ico'), icoBuf);
  console.log(`  ✓ ${join(tsDir, 'icon.ico')}`);

  console.log('\nAll icons generated successfully!');
}

generateAll().catch((e) => {
  console.error('Error:', e);
  process.exit(1);
});

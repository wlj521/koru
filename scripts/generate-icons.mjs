import sharp from 'sharp';
import icoEndec from 'ico-endec';
import { mkdir, writeFile } from 'fs/promises';
import { join } from 'path';

const { Encoder } = icoEndec;

const ROOT = join(import.meta.dirname, '..');

// Main app icon SVG — 岩灰主题 箭头盾形
const APP_ICON_SVG = `<svg width="192" height="192" viewBox="0 0 192 192" fill="none" xmlns="http://www.w3.org/2000/svg">
  <defs>
    <linearGradient id="iconGradMain" x1="96" y1="24" x2="96" y2="168" gradientUnits="userSpaceOnUse">
      <stop offset="0" stop-color="#60a5fa"/>
      <stop offset="1" stop-color="#2563eb"/>
    </linearGradient>
    <linearGradient id="arrowGrad" x1="96" y1="72" x2="96" y2="136" gradientUnits="userSpaceOnUse">
      <stop offset="0" stop-color="#ffffff" stop-opacity="0.95"/>
      <stop offset="1" stop-color="#e0e7ff" stop-opacity="0.7"/>
    </linearGradient>
  </defs>
  <rect x="8" y="8" width="176" height="176" rx="40" fill="#161618" stroke="#27272a" stroke-width="1.5"/>
  <rect x="8" y="8" width="176" height="176" rx="40" fill="url(#iconGradMain)" opacity="0.08"/>
  <path d="M96 56 L96 124" stroke="url(#arrowGrad)" stroke-width="10" stroke-linecap="round"/>
  <path d="M72 104 L96 128 L120 104" stroke="url(#arrowGrad)" stroke-width="10" stroke-linecap="round" stroke-linejoin="round" fill="none"/>
  <path d="M64 144 L128 144" stroke="url(#iconGradMain)" stroke-width="6" stroke-linecap="round" opacity="0.5"/>
</svg>`;

// Small icon SVG — simplified for small sizes (no gradients, solid colors)
function smallIconSvg(size) {
  const sw = size <= 32 ? 14 : 10;
  const lw = size <= 32 ? 8 : 6;
  return `<svg width="${size}" height="${size}" viewBox="0 0 192 192" fill="none" xmlns="http://www.w3.org/2000/svg">
  <rect x="8" y="8" width="176" height="176" rx="40" fill="#161618" stroke="#27272a" stroke-width="4"/>
  <path d="M96 56 L96 124" stroke="#60a5fa" stroke-width="${sw}" stroke-linecap="round"/>
  <path d="M72 104 L96 128 L120 104" stroke="#60a5fa" stroke-width="${sw}" stroke-linecap="round" stroke-linejoin="round" fill="none"/>
  ${size > 16 ? `<path d="M64 144 L128 144" stroke="#3b82f6" stroke-width="${lw}" stroke-linecap="round" opacity="0.5"/>` : ''}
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
    <defs>
      <linearGradient id="wg" x1="96" y1="24" x2="96" y2="168" gradientUnits="userSpaceOnUse">
        <stop offset="0" stop-color="#60a5fa"/>
        <stop offset="1" stop-color="#2563eb"/>
      </linearGradient>
    </defs>
    <rect x="8" y="8" width="176" height="176" rx="40" fill="#161618" stroke="#27272a" stroke-width="3"/>
    <rect x="8" y="8" width="176" height="176" rx="40" fill="url(#wg)" opacity="0.1"/>
    <path d="M96 52 L96 124" stroke="#60a5fa" stroke-width="14" stroke-linecap="round"/>
    <path d="M66 98 L96 128 L126 98" stroke="#60a5fa" stroke-width="14" stroke-linecap="round" stroke-linejoin="round" fill="none"/>
    <path d="M58 148 L134 148" stroke="#3b82f6" stroke-width="8" stroke-linecap="round" opacity="0.5"/>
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
  <path d="M8 0 L8 12" stroke="#60a5fa" stroke-width="3.5" stroke-linecap="round"/>
  <path d="M3.5 7 L8 12 L12.5 7" stroke="#60a5fa" stroke-width="3.5" stroke-linecap="round" stroke-linejoin="round" fill="none"/>
  <path d="M2.5 14.5 L13.5 14.5" stroke="#3b82f6" stroke-width="2" stroke-linecap="round" opacity="0.6"/>
</svg>`;

  // 24x24: arrow fills canvas
  const ico24svg = `<svg width="24" height="24" viewBox="0 0 24 24" fill="none" xmlns="http://www.w3.org/2000/svg">
  <rect x="0" y="0" width="24" height="24" rx="5" fill="#161618"/>
  <path d="M12 1 L12 18" stroke="#60a5fa" stroke-width="5" stroke-linecap="round"/>
  <path d="M5 10 L12 18 L19 10" stroke="#60a5fa" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" fill="none"/>
  <path d="M4 22 L20 22" stroke="#3b82f6" stroke-width="3" stroke-linecap="round" opacity="0.6"/>
</svg>`;

  // 32x32
  const ico32svg = `<svg width="32" height="32" viewBox="0 0 32 32" fill="none" xmlns="http://www.w3.org/2000/svg">
  <rect x="0" y="0" width="32" height="32" rx="7" fill="#161618"/>
  <path d="M16 2 L16 24" stroke="#60a5fa" stroke-width="6" stroke-linecap="round"/>
  <path d="M7 15 L16 25 L25 15" stroke="#60a5fa" stroke-width="6" stroke-linecap="round" stroke-linejoin="round" fill="none"/>
  <path d="M5 29 L27 29" stroke="#3b82f6" stroke-width="3.5" stroke-linecap="round" opacity="0.5"/>
</svg>`;

  // 48x48
  const ico48svg = `<svg width="48" height="48" viewBox="0 0 48 48" fill="none" xmlns="http://www.w3.org/2000/svg">
  <rect x="0" y="0" width="48" height="48" rx="10" fill="#161618"/>
  <path d="M24 4 L24 35" stroke="#60a5fa" stroke-width="7" stroke-linecap="round"/>
  <path d="M13 23 L24 35 L35 23" stroke="#60a5fa" stroke-width="7" stroke-linecap="round" stroke-linejoin="round" fill="none"/>
  <path d="M9 43 L39 43" stroke="#3b82f6" stroke-width="4.5" stroke-linecap="round" opacity="0.5"/>
</svg>`;

  const icoSizes = [
    { size: 16, svg: ico16svg },
    { size: 24, svg: ico24svg },
    { size: 32, svg: ico32svg },
    { size: 48, svg: ico48svg },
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

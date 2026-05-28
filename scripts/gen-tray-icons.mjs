import sharp from 'sharp';

// Design at 128x128 (high-res), then downscale to target
const svg = `<svg width="128" height="128" viewBox="0 0 128 128" xmlns="http://www.w3.org/2000/svg">
  <rect width="128" height="128" rx="24" fill="#161618"/>
  <path d="M64 16 L64 88" stroke="#60a5fa" stroke-width="10" stroke-linecap="round"/>
  <path d="M40 68 L64 92 L88 68" stroke="#60a5fa" stroke-width="10" stroke-linecap="round" stroke-linejoin="round" fill="none"/>
  <line x1="24" y1="112" x2="104" y2="112" stroke="#3b82f6" stroke-width="6" stroke-linecap="round" opacity="0.5"/>
</svg>`;

for (const [name, size] of [['tray-16', 16], ['tray-20', 20], ['tray-24', 24]]) {
  await sharp(Buffer.from(svg))
    .resize(size, size, { kernel: 'lanczos3' })
    .png()
    .toFile(`src-tauri/icons/${name}.png`);
  const meta = await sharp(`src-tauri/icons/${name}.png`).metadata();
  console.log(`${name}.png: ${meta.width}x${meta.height}`);
}

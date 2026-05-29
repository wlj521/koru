// Generate NSIS defines.nsh and inject !include into browser-integration.nsh
// Called from tauri.conf.json beforeBuildCommand (runs before every `pnpm tauri build`)
import { writeFileSync, mkdirSync, readFileSync } from 'node:fs';
import { resolve, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = dirname(fileURLToPath(import.meta.url));
const projectRoot = resolve(__dirname, '..');
const resourceDir = resolve(projectRoot, 'src-tauri/resources');
const nsisDir = resolve(projectRoot, 'src-tauri/nsis');
const definesFile = resolve(nsisDir, 'defines.nsh');
const hookFile = resolve(nsisDir, 'browser-integration.nsh');

// 1. Create nsis/ if missing (fresh clone)
mkdirSync(nsisDir, { recursive: true });

// 2. Generate defines.nsh with absolute paths for NSIS compile time
const content = [
  `!define RESOURCE_DIR "${resourceDir}"`,
  `!define NATIVE_HOST_EXE "video-tool-nmh.exe"`,
  `!define NATIVE_HOST_NAME "com.videotool.native"`,
  `!define BROWSER_EXTENSION_ID "neiphjlhlemoegdnabobibnbkghhdpnl"`,
  '',
].join('\n');
writeFileSync(definesFile, content, 'utf-8');
console.log(`[nsis-defines] Wrote ${definesFile}`);

// 3. Inject absolute-path !include into browser-integration.nsh
//    NSIS needs the full path because it resolves !include from the generated installer.nsi's directory
let hookContent = readFileSync(hookFile, 'utf-8');
hookContent = hookContent.replace(/^\s*!include\s+.*defines\.nsh.*$/m, '').trimStart();
hookContent = `!include "${definesFile}"\n${hookContent}`;
writeFileSync(hookFile, hookContent, 'utf-8');
console.log(`[nsis-defines] Patched ${hookFile} with !include "${definesFile}"`);

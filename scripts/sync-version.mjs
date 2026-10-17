#!/usr/bin/env node
// 版本号在这个仓库里有 6 处各存一份，而没有 CI 能帮忙同步（仓库在 Gitee）。
// 这个脚本是单一入口：
//
//   node scripts/sync-version.mjs           # 以根 package.json 为准，同步其余 5 处
//   node scripts/sync-version.mjs 2.2.0     # 以给定版本为准，同时写回 package.json
//   node scripts/sync-version.mjs --check    # 只比较不写；不一致时退出码 1
//
// 只用正则替换目标字段本身，不重新序列化整个文件——避免格式化带来的无关 diff。
// Cargo.lock 里也有 koru 的版本，但由 cargo 在下次构建时自动更新，不在这里改。
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");

// pattern 的第 2 个捕获组必须是版本号本身。
const targets = [
  { file: "package.json", pattern: /^(\s*"version"\s*:\s*")([^"]+)(")/m },
  { file: "extension/package.json", pattern: /^(\s*"version"\s*:\s*")([^"]+)(")/m },
  { file: "extension/manifest.json", pattern: /^(\s*"version"\s*:\s*")([^"]+)(")/m },
  { file: "src-tauri/tauri.conf.json", pattern: /^(\s*"version"\s*:\s*")([^"]+)(")/m },
  { file: "src-tauri/Cargo.toml", pattern: /^(version\s*=\s*")([^"]+)(")/m },
  { file: "nmh/Cargo.toml", pattern: /^(version\s*=\s*")([^"]+)(")/m },
];

function fail(message) {
  console.error(`[sync-version] ${message}`);
  process.exit(1);
}

function readVersion(target) {
  const text = readFileSync(join(root, target.file), "utf8");
  const match = target.pattern.exec(text);
  if (!match) fail(`cannot locate version in ${target.file}`);
  return { text, match, version: match[2] };
}

const args = process.argv.slice(2);
const checkOnly = args.includes("--check");
const explicit = args.find((arg) => !arg.startsWith("--"));

if (explicit && !/^\d+\.\d+\.\d+/.test(explicit)) {
  fail(`not a version: ${explicit}`);
}

const current = targets.map((target) => ({ ...target, ...readVersion(target) }));
const expected = explicit ?? current[0].version;

if (checkOnly) {
  const mismatched = current.filter((entry) => entry.version !== expected);
  if (mismatched.length > 0) {
    console.error(`[sync-version] version mismatch (expected ${expected}):`);
    for (const entry of mismatched) {
      console.error(`  ${entry.file}: ${entry.version}`);
    }
    console.error("[sync-version] run: pnpm version:sync");
    process.exit(1);
  }
  console.log(`[sync-version] all ${current.length} files are at ${expected}`);
  process.exit(0);
}

let changed = 0;
for (const entry of current) {
  if (entry.version === expected) continue;
  const next = entry.text.replace(
    entry.pattern,
    (_all, prefix, _old, suffix) => `${prefix}${expected}${suffix}`,
  );
  writeFileSync(join(root, entry.file), next, "utf8");
  console.log(`  ${entry.file}: ${entry.version} -> ${expected}`);
  changed += 1;
}

if (changed === 0) {
  console.log(`[sync-version] already at ${expected}; nothing to do`);
}

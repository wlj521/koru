// 仓库没有 CI，pre-push 是唯一的自动护栏。这个脚本在 `pnpm install` 后自动执行，
// 把 hooksPath 指到 .githooks，避免"新 clone 根本不知道要手动装"。
import { execFileSync } from 'node:child_process';

try {
  execFileSync('git', ['config', 'core.hooksPath', '.githooks'], { stdio: 'ignore' });
  console.log('[koru] pre-push hook enabled (.githooks)');
} catch {
  // 非 git 环境（例如从 tarball 解压）或没有 git：不阻断安装。
}

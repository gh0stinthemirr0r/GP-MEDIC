import { spawn } from 'node:child_process';
import { mkdtempSync, symlinkSync, unlinkSync, rmdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

// Vite treats '#' in filesystem IDs as a URL fragment. A private temporary
// junction gives builds in archived Windows workspaces a clean absolute root.
const root = process.cwd();
let cwd = root;
if (process.platform === 'win32' && root.includes('#')) {
  const tmp = mkdtempSync(join(tmpdir(), 'gp-medic-vite-'));
  cwd = join(tmp, 'project');
  symlinkSync(root, cwd, 'junction');
  process.on('exit', () => {
    unlinkSync(cwd);
    rmdirSync(tmp);
  });
}

const child = spawn(
  process.execPath,
  [
    ...(cwd !== root ? ['--preserve-symlinks', '--preserve-symlinks-main'] : []),
    join(cwd, 'node_modules/vite/bin/vite.js'),
    ...process.argv.slice(2),
  ],
  { cwd, stdio: 'inherit', env: { ...process.env, GP_VITE_LINK: cwd !== root ? '1' : '0' } },
);
for (const signal of ['SIGINT', 'SIGTERM']) process.once(signal, () => child.kill(signal));
child.once('exit', (code) => {
  process.exitCode = code ?? 1;
});

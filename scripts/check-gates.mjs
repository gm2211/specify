import { execFileSync, spawnSync } from 'node:child_process';
import { mkdirSync, writeFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

// Local targets are authoritative. The README tests compare hosted jobs with these settings.
export const gates = {
  'gate-self': { root: '.', policy: 'strict', tools: 'quint,lean,ael,verus,lemmascript' },
  'formal-example': { root: 'examples/counter', policy: '', tools: 'auto' },
};
export const timeout = '600000';

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const base = process.env.SPECIFY_BASE || 'origin/main';
  execFileSync('git', ['rev-parse', '--verify', '--end-of-options', base + '^{commit}']);
  mkdirSync('reports', { recursive: true });
  for (const [name, { root, policy }] of Object.entries(gates)) {
    console.log('Checking ' + root + ' against ' + base);
    const args = [
      'gate',
      '--root',
      root,
      '--base',
      base,
      '--format',
      'markdown',
      '--no-cache',
      '--timeout-ms',
      timeout,
    ];
    if (policy) args.push('--policy', policy);
    const result = spawnSync('./specify', args, {
      stdio: ['ignore', 'pipe', 'inherit'],
      maxBuffer: 32 * 1024 * 1024,
    });
    if (result.error) throw result.error;
    writeFileSync('reports/' + name + '.md', result.stdout);
    process.stdout.write(result.stdout);
    if (result.status !== 0) process.exitCode = result.status || 1;
  }
}

// Existing managed updaters invoke node package/dist/src/cli/index.js.
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
const binary = fileURLToPath(new URL('../../../bin/specify', import.meta.url));
const result = spawnSync(binary, process.argv.slice(2), { stdio: 'inherit' });
if (result.error) throw result.error;
process.exitCode = result.status ?? 2;

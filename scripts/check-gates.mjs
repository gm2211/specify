// Local counterpart to the reusable formal jobs. Use the checked-out CLI and fresh local reports.
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { parse } from 'yaml';

const defaults = parse(readFileSync('.github/workflows/formal.yml', 'utf8')).on.workflow_call
  .inputs;
const { jobs } = parse(readFileSync('.github/workflows/ci.yml', 'utf8'));
const base = process.env.SPECIFY_BASE || 'origin/main';
execFileSync('git', ['rev-parse', '--verify', '--end-of-options', base + '^{commit}']);
const gates = Object.values(jobs).filter((job) => job.uses === './.github/workflows/formal.yml');
if (!gates.length) throw new Error('No CI gate jobs found');
for (const job of gates) {
  const inputs = Object.fromEntries(
    Object.entries(defaults).map(([key, field]) => [key, job.with?.[key] ?? field.default]),
  );
  const root = inputs.root;
  console.log('Checking ' + root + ' against ' + base);
  const args = ['gate', '--root', root, '--base', base, '--format', 'text', '--no-cache'];
  args.push('--timeout-ms', String(inputs['timeout-ms']));
  if (inputs.policy) args.push('--policy', inputs.policy);
  if (inputs.tools && inputs.tools !== 'auto' && !inputs.tools.includes(',')) {
    args.push('--tool', inputs.tools);
  }
  execFileSync('./specify', args, { stdio: 'inherit' });
}

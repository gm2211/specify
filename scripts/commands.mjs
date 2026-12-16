import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { format, resolveConfig } from 'prettier';

const cli = (...args) =>
  execFileSync('./specify', [...args, '--format', 'text'], { encoding: 'utf8' }).trimEnd();
const topics = JSON.parse(execFileSync('./specify')).topics;
const source = [
  '<!-- Generated from CLI guidance. Run node scripts/commands.mjs --write to refresh. -->',
  '# Specify command reference',
  ...topics.map(({ topic }) => cli('guide', topic).split('\n\n## Formal tools')[0]),
  cli('capabilities').split('\n').slice(2).join('\n'),
].join('\n\n');
const target = 'docs/commands.md';
const result = await format(source, { ...(await resolveConfig(target)), filepath: target });
if (process.argv[2] === '--write') writeFileSync(target, result);
else if (process.argv[2] !== '--check' || readFileSync(target, 'utf8') !== result) {
  throw new Error('Run node scripts/commands.mjs --write');
}

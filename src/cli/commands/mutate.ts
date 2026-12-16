import { checkMutations } from '../../formal/mutants.js';
import { writeOutput } from '../output.js';
import type { CliContext } from '../types.js';

interface MutateOptions {
  root?: string;
  plan?: string;
  report?: string;
  requirement?: string;
}

export function mutate(options: MutateOptions, ctx: CliContext): number {
  const summary = checkMutations(
    options.root ?? '.',
    options.report ?? 'reports/mutations.json',
    options.plan ?? 'formal/mutations.json',
    options.requirement,
  );
  const human = ctx.outputFormat === 'text' || ctx.outputFormat === 'markdown';
  const lines = summary.results.map((item) =>
    [item.requirement, item.id, item.case, item.status, item.message].filter(Boolean).join(' | '),
  );
  if (!lines.length && summary.message) lines.push(summary.message);
  lines.push('Mutation evidence covers only the recorded cases.');
  writeOutput(human && !ctx.fields ? lines.join('\n') : summary, ctx);
  return summary.valid ? 0 : 1;
}

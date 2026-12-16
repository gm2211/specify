import { checkRefinement } from '../../formal/refinement.js';
import { writeOutput } from '../output.js';
import type { CliContext } from '../types.js';

interface RefineOptions {
  root?: string;
  contract?: string;
  report?: string;
  requirement?: string;
}

export function refine(options: RefineOptions, ctx: CliContext): number {
  const report = checkRefinement(
    options.root ?? '.',
    options.report,
    options.contract,
    options.requirement,
  );
  const human = (ctx.outputFormat === 'text' || ctx.outputFormat === 'markdown') && !ctx.fields;
  writeOutput(
    human
      ? [
          (report.valid ? 'PASS' : 'FAIL') +
            ' — ' +
            report.matched +
            '/' +
            report.total +
            ' reviewed cases matched. Evidence covers these finite cases only.',
          ...report.failures.map((message) => '- ' + message),
        ].join('\n')
      : report,
    ctx,
  );
  return report.valid ? 0 : 1;
}

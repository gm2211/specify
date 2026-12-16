import { impactReport } from '../../formal/impact.js';
import type { CliContext } from '../types.js';
import { writeOutput } from '../output.js';

export function impact(options: { root?: string; base?: string }, ctx: CliContext): number {
  const report = impactReport(options.root ?? '.', options.base);
  const human = !ctx.fields && (ctx.outputFormat === 'text' || ctx.outputFormat === 'markdown');
  writeOutput(
    human
      ? [
          `Compared with ${report.base} (base lock ${report.baseLock}, current lock ${report.lockStatus})`,
          ...report.affected.map((row) =>
            [row.requirementId, ...row.reasons, ...row.tests.map((test) => 'rerun ' + test)].join(
              ' | ',
            ),
          ),
          ...report.unmapped.map((file) => 'Unmapped: ' + file),
        ].join('\n')
      : report,
    ctx,
  );
  return 0;
}

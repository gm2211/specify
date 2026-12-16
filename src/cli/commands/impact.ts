import { resolve } from 'node:path';
import { adoptionReport, formatAdoption, type InspectOptions } from '../../formal/adoption.js';
import { impactReport } from '../../formal/impact.js';
import type { CliContext } from '../types.js';
import { writeOutput } from '../output.js';

export function impact(options: InspectOptions & { root?: string }, ctx: CliContext): number {
  const root = resolve(options.root ?? '.');
  const adoption = adoptionReport(root, options);
  const humanOutput =
    !ctx.fields && (ctx.outputFormat === 'text' || ctx.outputFormat === 'markdown');
  if (options.file || !adoption.base || !adoption.initialized) {
    writeOutput(humanOutput ? formatAdoption('impact', adoption) : adoption, ctx);
    return 0;
  }
  const report = impactReport(root, options.base);
  if (options.requirement)
    report.affected = report.affected.filter((r) => r.requirementId === options.requirement);

  writeOutput(
    humanOutput
      ? [
          `Compared with ${report.base} (base lock ${report.baseLock}, current lock ${report.lockStatus})`,
          ...report.affected.map((row) =>
            [row.requirementId, ...row.reasons, ...row.tests.map((test) => 'rerun ' + test)].join(
              ' | ',
            ),
          ),
          ...report.unmapped.map((file) => 'Unmapped: ' + file),
        ].join('\n')
      : { ...adoption, ...report },
    ctx,
  );
  return 0;
}

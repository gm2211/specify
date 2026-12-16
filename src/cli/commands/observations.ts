import { checkConformance, discoverProperties } from '../../formal/observations.js';
import { writeOutput } from '../output.js';
import type { CliContext } from '../types.js';

interface Options {
  root?: string;
  observations?: string;
  rules?: string;
  requirement?: string;
}

function human(ctx: CliContext): boolean {
  return !ctx.fields && (ctx.outputFormat === 'text' || ctx.outputFormat === 'markdown');
}

export function discover(options: Options, ctx: CliContext): number {
  if (!options.observations) throw new Error('discover needs --observations');
  const report = discoverProperties(options.root ?? '.', options.observations, options.requirement);
  writeOutput(
    human(ctx)
      ? [
          'Advisory candidates from ' +
            report.checked +
            ' observations. Review against independent intent before adoption.',
          ...report.candidates.map(
            ({ support, total, ...rule }) =>
              support + '/' + total + ' events · ' + JSON.stringify(rule),
          ),
          ...report.discontinuities.map(
            (item) => 'Discontinuity on line ' + item.line + ' — ' + item.message,
          ),
          ...(report.candidates.length ? [] : ['No supported relationships discovered.']),
        ].join('\n')
      : report,
    ctx,
  );
  return 0;
}

export function conform(options: Options, ctx: CliContext): number {
  if (!options.observations || !options.rules)
    throw new Error('conform needs --observations and --rules');
  const report = checkConformance(
    options.root ?? '.',
    options.observations,
    options.rules,
    options.requirement,
  );
  writeOutput(
    human(ctx)
      ? [
          (report.valid ? 'Passed' : 'Failed') +
            ' on ' +
            report.checked +
            ' observations. Only recorded executions are covered.',
          ...report.failures.map(({ line, rule, message }) =>
            [line && 'line ' + line, rule && 'rule ' + rule, message].filter(Boolean).join(' — '),
          ),
        ].join('\n')
      : report,
    ctx,
  );
  return report.valid ? 0 : 1;
}

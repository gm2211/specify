import fs from 'node:fs';
import path from 'node:path';
import { adoptionReport, formatAdoption, type InspectOptions } from '../../formal/adoption.js';
import { BASELINE, writeBaseline } from '../../formal/baseline.js';
import { CONFIG_FILE } from '../../formal/config.js';
import { writeLock } from '../../formal/gate.js';
import { discover } from '../../formal/discovery.js';
import { inventory } from '../../formal/inventory.js';
import { LOCK_FILE } from '../../formal/lock.js';
import { projectFile } from '../../init/installation.js';
import type { CliContext } from '../types.js';
import { writeOutput } from '../output.js';
import { init, type InitOptions } from './init.js';

export function start(options: InitOptions, ctx: CliContext) {
  const root = path.resolve(options.root ?? '.');
  const fresh = !fs.existsSync(projectFile(root, CONFIG_FILE));
  const placeholder = projectFile(root, 'openspec/specs/.gitkeep');
  const lock = projectFile(root, LOCK_FILE);
  const baseline = projectFile(root, BASELINE);
  const inv = inventory(root);
  return init(options, ctx, {
    policy:
      inv.existing ||
      fs.existsSync(path.join(root, 'openspec')) ||
      inv.truncated ||
      discover(root).truncated
        ? 'incremental'
        : 'strict',
    afterInit: () => {
      if (!options.skipOpenspec) {
        fs.mkdirSync(path.dirname(placeholder), { recursive: true });
        if (!fs.readdirSync(path.dirname(placeholder)).length)
          fs.writeFileSync(placeholder, '', { flag: 'wx' });
      }
      if (!fresh) return { preserved: true };
      const debt = fs.existsSync(baseline) ? undefined : writeBaseline(root, false);
      if (!fs.existsSync(lock)) writeLock(root);
      return {
        maturity: inv.maturity,
        baseline: BASELINE,
        unbound: Object.keys(debt?.sources ?? {}).length,
        gaps: Object.keys(debt?.findings ?? {}).length,
        reportsToReview: inv.reports,
        next: 'specify status',
      };
    },
  });
}

export function inspect(
  command: string,
  options: InspectOptions & { root?: string; refresh?: boolean },
  ctx: CliContext,
) {
  const root = path.resolve(options.root ?? '.');
  const human = !ctx.fields && (ctx.outputFormat === 'text' || ctx.outputFormat === 'markdown');
  if (command === 'baseline') {
    projectFile(root, BASELINE);
    writeOutput(writeBaseline(root, !!options.refresh), ctx);
  } else {
    const report = adoptionReport(root, options);
    writeOutput(human ? formatAdoption(command, report) : report, ctx);
  }
  return 0;
}

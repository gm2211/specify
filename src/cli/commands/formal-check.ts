import { checkFormal } from '../../formal/check.js';
import { formatReport } from '../../formal/report.js';
import { writeOutput } from '../output.js';
import type { CliContext } from '../types.js';

export interface FormalCheckOptions {
  root?: string;
  timeoutMs?: string;
  quintBin?: string;
  leanBin?: string;
  lakeBin?: string;
  lemmascriptBin?: string;
  verusBin?: string;
  aelBin?: string;
  tool?: string;
  change?: string;
}

export async function formalCheck(options: FormalCheckOptions, ctx: CliContext): Promise<number> {
  const timeout = options.timeoutMs ?? '60000';
  if (!/^\d+$/.test(timeout) || Number(timeout) < 1 || Number(timeout) > 600000) {
    throw new Error('--timeout-ms must be an integer between 1 and 600000');
  }
  if (
    options.tool !== undefined &&
    options.tool !== 'quint' &&
    options.tool !== 'lean' &&
    options.tool !== 'lemmascript' &&
    options.tool !== 'verus' &&
    options.tool !== 'ael'
  ) {
    throw new Error('--tool must be quint, lean, lemmascript, verus or ael');
  }
  const report = await checkFormal({
    root: options.root ?? '.',
    timeoutMs: Number(timeout),
    quintBin: options.quintBin,
    leanBin: options.leanBin,
    lakeBin: options.lakeBin,
    lemmascriptBin: options.lemmascriptBin,
    verusBin: options.verusBin,
    aelBin: options.aelBin,
    tool: options.tool,
    change: options.change,
  });
  const human = ctx.outputFormat === 'text' || ctx.outputFormat === 'markdown';
  writeOutput(human && !ctx.fields ? formatReport(report) : report, ctx);
  return report.valid ? 0 : 1;
}

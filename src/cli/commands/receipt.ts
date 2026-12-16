import { createReceipt } from '../../formal/receipt.js';
import { writeOutput } from '../output.js';
import type { CliContext } from '../types.js';

export function receipt(options: { root?: string }, ctx: CliContext): number {
  writeOutput(createReceipt(options.root ?? '.'), ctx);
  return 0;
}

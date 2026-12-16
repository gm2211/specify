import { createAudit } from '../../formal/audit.js';
import type { AuditOptions } from '../../formal/audit.js';
import { writeOutput } from '../output.js';
import type { CliContext } from '../types.js';

export type { AuditOptions };

export async function audit(options: AuditOptions, ctx: CliContext): Promise<number> {
  const report = createAudit(options);
  const human = (ctx.outputFormat === 'text' || ctx.outputFormat === 'markdown') && !ctx.fields;
  writeOutput(
    human
      ? [
          report.codeProof.prompt,
          '',
          '## Independent English audit',
          ...report.englishAudit.map((step) => `- ${step}`),
          '',
          '## ClaimCheck',
          report.claimcheck.message,
          ...(report.claimcheck.status === 'prepared'
            ? ['Export the file-mode mapping with `--format json --fields claimcheck.mapping`.']
            : []),
        ].join('\n')
      : report,
    ctx,
  );
  return 0;
}

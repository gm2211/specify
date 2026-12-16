import * as fs from 'node:fs';
import * as path from 'node:path';
import { mergeManagedRegion, regionMarkers } from './managed-regions.js';

export const AGENTS_REGION = 'formal-workflow';
/** Regions written by older Specify versions; removed when the new region is installed. */
const LEGACY_REGIONS = ['intent-workflow', 'spec-workflow'];

export function agentsBody(command: string): string {
  return `## Formal properties (Specify)

Use \`${command} capabilities\` and \`${command} guide\` for current commands and examples.
Run \`${command} discover\` to inventory existing evidence and \`${command} status\` to choose one gap.
Run \`${command} investigate --deep\` to examine a suspected bug. Confirm intent, reproduce the
counterexample through a production caller and keep a passing control. Preview
\`${command} capture --input finding.json\` before writing a proposal. Review changed paths with
\`${command} drift\`.

For an offline HTML walkthrough, run \`${command} investigate --walkthrough --deep\`.
Trace one user action through requirements, callers and counterexamples. Cite sources, distinguish
declared checks from results and flag evidence gaps.

Use \`${command} guide --workflow design\` to review contrasting examples, decisions and open questions.
Save Markdown drafts with \`${command} design --area <area> --change <name> --save\`. Propose them
for review before accepting an agreed revision with its decision source.

Review inferred properties with the owner. Update OpenSpec requirements before changing behavior.
Use \`${command} impact --base origin/main\` with the project's target branch to find affected
requirements. Link production callers with \`Implementation:\`, native harnesses with \`Test-source:\`,
imported contracts with \`Dependency:\` and tests with \`Verify: test\`. Attach checked \`Evidence:\`
for \`conform\`, \`refine\` or \`mutate\`. Include a matching OpenSpec delta in the same diff when
changing intent, selectors, bounds or bindings. Explain any \`Formal: none\` waiver.
For positive Quint properties include a negative case with \`expect=fails\`.
Distinguish observed results from hypothetical counterexamples. Run native tests to refresh reports.
Regenerate configured receipts with \`${command} receipt\` after fresh runs.

Run \`${command} gate\` before finishing. Review link changes before refreshing the lock.
Report proof scope, model checks, implementation tests and remaining gaps separately.
Use \`${command} doctor\` to check installation drift.`;
}

/** Build an update without touching disk so upgrades can be previewed. */
export function agentsContent(contentBefore: string, body: string): string {
  let existing = contentBefore;
  for (const legacy of LEGACY_REGIONS) existing = removeRegion(existing, legacy);
  const { begin, end } = regionMarkers(AGENTS_REGION);
  checkMarkers(existing, AGENTS_REGION);
  const content = existing.includes(begin)
    ? mergeManagedRegion(existing, AGENTS_REGION, body).content
    : `${existing}${existing ? '\n\n' : ''}${begin}\n${body.trim()}\n${end}\n`;
  return content;
}

function checkMarkers(text: string, region: string): void {
  const { begin, end } = regionMarkers(region);
  const begins = text.split(begin).length - 1;
  const ends = text.split(end).length - 1;
  if (begins !== ends || begins > 1 || (begins && text.indexOf(end) < text.indexOf(begin))) {
    throw new Error(`Malformed ${region} markers; repair instructions before initializing`);
  }
}

function removeRegion(text: string, region: string): string {
  const { begin, end } = regionMarkers(region);
  if (!text.includes(begin) && !text.includes(end)) return text;
  checkMarkers(text, region);
  return text.slice(0, text.indexOf(begin)) + text.slice(text.indexOf(end) + end.length);
}

/** Standalone entry point exercised by the managed-region trace replay. */
export function installAgentsRegion(target: string, body: string): void {
  const stat = fs.lstatSync(target, { throwIfNoEntry: false });
  if (stat && !stat.isFile()) throw new Error('Agent instructions must be a regular file');
  const content = agentsContent(stat ? fs.readFileSync(target, 'utf8') : '', body);
  fs.mkdirSync(path.dirname(target), { recursive: true });
  fs.writeFileSync(target, content);
}

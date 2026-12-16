import { discover } from '../../formal/discovery.js';
import fs from 'node:fs';
import path from 'node:path';
import { PROJECT_WORKFLOWS as workflows } from '../commands-manifest.js';
import { writeOutput } from '../output.js';
import type { CliContext } from '../types.js';

export interface GuideOptions {
  root?: string;
  workflow?: string;
}
export const PROJECT_GUIDANCE: Record<(typeof workflows)[number], string[]> = {
  adopt: [
    'Run `specify discover` and `specify status`. Start from the user’s requested outcome and inspect the existing project before proposing a structure.',
    'Preserve its language, conventions, build, and test commands. Identify where requirements and verification already live.',
    'Separate explicit user intent from your inference. Ask only for decisions that materially change behavior.',
    'In an empty repo start with one user-visible behavior. In an existing repo select a risky path, run its native checks and map any existing contracts before extending coverage.',
    'Use `specify init` for setup. Retain existing policy and CI. Use `specify design --area <area>` for accepted requirements and `specify gate` for current coverage.',
  ],
  design: [
    'Translate user intent into concise, human-readable English requirements and observable scenarios.',
    'Keep explicit decisions distinct from inferred assumptions. Label uncertainty and request review where it changes scope.',
    'Inspect existing implementation and tests across languages before proposing changes. Reuse established project structure.',
    'Read `specify design --area <area>`. Keep stable titles. In each complete draft put intent, alternatives, decisions with sources, ## Assumptions and ## Open questions before ### Requirement: <title>. Write a SHALL rule, then #### Scenario: <name> with separate - **WHEN** and - **THEN** lines. Show a contrasting case.',
    'Resolve questions and assumptions before proposing. Remove their headings. Present the behavior diff, retain history and use only a real decision for acceptance. Add evidence afterward.',
    'Supply Markdown on stdin to `specify design --area <area> --change <name> --save`. Review the draft and use `specify design --area <area> --change <name> --propose`. After a decision, publish the delta with `specify design --area <area> --change <name> --accept <revision> --decision <quote>`.',
  ],
  investigate: [
    'Reproduce reported behavior. For an open-ended hunt, rank paths by impact, recent changes and evidence gaps. Start with one invariant grounded in an independent source.',
    'Try a boundary input, retry, reorder or interruption. Minimize the counterexample on the production path. Record expected and observed results and a replay command.',
    'Treat inferred invariants as hypotheses. For confirmed defects, save an English scenario, link a failing native regression with Verify: test and add a Formal: property where applicable. Demonstrate failure before repair and success after.',
    'Run `specify investigate --deep`, then preview `specify capture --input finding.json`. Trace the failing path through relevant source, tests, configuration, and verification artifacts. Distinguish evidence from hypotheses.',
    'Check neighboring behavior and failure modes, then propose the smallest fix with a regression check.',
    'Report unresolved assumptions and let the user review behavior changes that were not explicit in their request.',
  ],
  develop: [
    'Start with an accepted scenario. Exercise its public entry point before editing. Trace inputs, checked code and returned effects through the real caller.',
    'Link native JUnit or TAP test names with Verify: test. Link applicable models or contracts with Formal: and replay model traces on production code. Run `specify lock` after reviewing link changes, then `specify gate`.',
    'Use requirements and scenarios as the intent source. Do not silently convert guesses into user decisions.',
    'Run relevant existing tests, builds, and proofs, adding regression coverage when behavior warrants it.',
    'Summarize changed behavior, checks actually run, failures, and any decision that needs user review.',
  ],
  reconcile: [
    'Compare requested English behavior with the current implementation, tests, and formal or static checks.',
    'Treat filenames and declarations as discovery signals only. Inspect contents and run checks before claiming evidence.',
    'Run `specify drift`, `specify status` and `specify gate`. Compare changed paths to each requirement, including callers and persistence. Replay the examples. A green gate alone cannot detect a changed intent or a discarded return value.',
    'Distinguish code defects, outdated specs, missing checks and unresolved intent. Preserve counterexamples and review changes before refreshing the lock.',
    'Recommend a focused next action and ask the user to review any change to the accepted intent.',
  ],
};

export function guide(options: GuideOptions, ctx: CliContext): number {
  if (options.workflow && !workflows.includes(options.workflow as (typeof workflows)[number]))
    throw new Error(`Unknown workflow: ${options.workflow}`);
  const root = path.resolve(options.root ?? process.cwd());
  const exists = fs.existsSync(root) && fs.statSync(root).isDirectory();
  const report = {
    root,
    workflow: options.workflow ?? 'adopt',
    workflows,
    inventory: exists
      ? discover(root)
          .files.slice(0, 80)
          .map((f) => f.path)
      : [],
    inventoryStatus: exists
      ? 'bounded read-only signals; contents and check results are not validated'
      : 'unknown: root is unavailable',
    guidance: PROJECT_GUIDANCE[(options.workflow ?? 'adopt') as (typeof workflows)[number]],
  };
  const human = (ctx.outputFormat === 'text' || ctx.outputFormat === 'markdown') && !ctx.fields;
  writeOutput(
    human
      ? [
          `# Specify agent guide: ${report.workflow}`,
          `Root: ${root}`,
          '',
          '## Guidance',
          ...report.guidance.map((line) => `- ${line}`),
          '',
          '## Read-only inventory',
          report.inventoryStatus,
          ...(report.inventory.length
            ? report.inventory.map((item) => `- ${item}`)
            : ['- No recognizable signals found.']),
        ].join('\n')
      : report,
    ctx,
  );
  return 0;
}

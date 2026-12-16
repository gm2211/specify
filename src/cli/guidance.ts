import { version } from '../version.js';
import {
  BACKENDS,
  COMMANDS,
  globalFlags,
  globalValues,
  PROJECT_WORKFLOWS,
} from './commands-manifest.js';
import { ExitCode } from './exit-codes.js';
import { writeOutput } from './output.js';
import type { CliContext, Guidance } from './types.js';

interface Workflow {
  topic: string;
  purpose: string;
  steps: string[];
  commands: string[];
}

export const WORKFLOWS: Workflow[] = [
  {
    topic: 'general',
    purpose: 'Start using Specify in any repository',
    steps: [
      'Prefer the project’s pinned launcher. Substitute it for `specify` in the examples. Run `specify capabilities --format json` to check the installed interface.',
      'Start read-only with `specify discover`. Map the whole project, then choose one behavior to improve. Run `specify guide discover` to compare existing evidence and identify gaps.',
      'If setup is missing, review the proposed scope before `specify init`. Keep existing test, proof and CI workflows. For an initialized project, check `specify doctor`.',
      'Use `specify guide implement` before changing behavior, `specify guide verify` before merging and `specify guide improve` to reduce coverage gaps over time.',
      'For guidance based on this checkout, use a project workflow such as `specify guide --workflow design`. Choose a topic or a workflow in each invocation.',
      'Report the intended behavior, production path, checks actually run, assumptions and missing evidence. Include the next highest-risk gap.',
    ],
    commands: ['discover', 'doctor', 'guide', 'capabilities'],
  },
  {
    topic: 'discover',
    purpose: 'Find valuable properties without assuming existing behavior is correct',
    steps: [
      'Run `specify discover` before writing files. Inspect repository instructions and map each subsystem to its entry points, languages, specs, tests, CI jobs, reports and proofs. Check scan omissions manually.',
      'For an offline HTML walkthrough use `specify investigate --walkthrough --deep`. Trace one user action, cite sources and separate declared checks from results.',
      'Use `specify investigate` for suggested counterexamples and evidence gaps. For a focused review, try `specify investigate --area src` or `specify investigate --changed` in Git. If discovery is partial, narrow the area or use `specify discover --deep`.',
      'With sanitized JSON Lines observations from the production caller, run `specify discover --observations events.jsonl` separately. Review support counts, missing cases and trace continuity. A repeated bug can look like an invariant. Check each candidate against independent intent and unseen cases.',
      'For an empty project, start from a user goal and one observable success and failure scenario. For untested code, characterize a high-risk path before refactoring it.',
      'For tested code, reuse native tests and reports. For partially verified systems, inspect proof assumptions, model boundaries and production callers. In mixed repositories, choose the approach independently per subsystem.',
      'Trace each candidate to sources. Keep intended requirements and decisions separate from observed behavior, inferred invariants, contradictions and unknowns. Look at bug fixes, rejected inputs, assertions, schemas, retries and state changes.',
      'Prioritize severity, frequency of change and missing evidence. Try to falsify a candidate with a boundary case and an independent oracle. For example, a duplicate delivery test suggests idempotence. Check whether the guarantee survives a process restart and whether the requirement actually promises that.',
      'Record the evidence location, affected code, proposed statement and uncertainty. Show the current result, intended result and any hypothetical failing result separately. Test equality and neighboring inputs at boundaries. Resolve conflicting intent with an authoritative decision before promoting a hypothesis into an OpenSpec requirement.',
      'Report a repository-wide map and a short ranked backlog. Adopt one requirement with its evidence first. Keep unrelated gaps visible.',
    ],
    commands: ['discover', 'investigate', 'status', 'init', 'audit'],
  },
  {
    topic: 'implement',
    purpose: 'Change the requirement and its production implementation together',
    steps: [
      'Run `specify impact` and trace the affected path from public entry point through the decision to its observable effects. Check callers, alternative implementations and data conversions.',
      'For new behavior, write a testable OpenSpec requirement and scenarios first. For changed intent, open a change proposal naming the affected requirement. Include edge cases, exclusions and expected failures. Validate the specs with OpenSpec.',
      'Inspect current requirements with `specify design --area queue --details`. Use `specify guide --workflow design` to iterate on Markdown drafts, review the behavior diff and record the decision for the exact proposed revision.',
      'Map the requirement to the real path with `- Implementation: src/queue.py`. Record related files under Test-source, Caller, Dependency and Decision as applicable. Inspect how the checked decision reaches users.',
      'Add a native regression that fails on the old path. Use a stable report name and add `- Verify: test rejects duplicate delivery` under the requirement. Run the project’s own test command.',
      'For a newly discovered rule, save the output of `specify guide --format json --fields template` as `finding.json`. Replace the example with the original revision, reproduction, control case and expected and observed results. Preview `specify capture --input finding.json`. Review the draft before running `specify capture --input finding.json --write` to create an OpenSpec proposal. For existing requirements, use a MODIFIED delta and preserve prior evidence.',
      'Choose a Formal link from `specify guide verify` when it adds confidence. Otherwise document a specific reason with `- Formal: none (external I/O covered by integration tests)`. Keep each link on its own list item. Use project-relative paths.',
      'Prefer contracts on the actual implementation. For a model, document the state and action mapping and replay traces through the production API. Test propagation of the result through callers, including a deliberately wrong return value.',
      'Implement the smallest change, rerun the regression and inspect the final diff for untracked behavior changes. Update the lock after reviewing link and property changes.',
    ],
    commands: ['design', 'impact', 'capture', 'formal check', 'trace export', 'lock'],
  },
  {
    topic: 'verify',
    purpose: 'Check the evidence behind each requirement',
    steps: [
      'Use the project’s native runner in any language. Write fresh JUnit XML or TAP reports for this revision and configure testReports in `formal/specify.json`. Specify reads these reports and does not run application tests.',
      'Check the exact test names and assertions. A matching name alone cannot show that the production path ran. Exercise both a success and a counterexample.',
      'Choose evidence that could falsify the claim. Compare recorded executions against independent rules with `specify conform --observations events.jsonl --rules rules.json`. For a finite decision, run `specify refine` against reviewed cases. For integration faults, run `specify mutate` against native observations from the original and changed caller.',
      'Link native evidence under the corresponding requirement. Use one list item per check, such as `- Evidence: conform rules.json events.jsonl`, `- Evidence: refine formal/refinement.json reports/refinement.json` or `- Evidence: mutate formal/mutations.json reports/mutations.json`. Keep Formal and Verify links for their own checks.',
      'Review the English requirement against the checked statement, inputs, assumptions and observable output. Try a mutation that should violate it. Every positive Quint property needs a matching `expect=fails` control on the same property.',
      'For changed Quint models run `specify trace export` and replay the traces in native tests. After reviewing changes to intent, selectors, links, properties, dependencies or report paths, run `specify lock` and commit the lock. Compare drift with the intended Git base.',
      'When a receipt path is configured, save the JSON output of `specify receipt` at that path in the native test job after all reports are complete. Transfer the receipt with those reports. Rerun the jobs if inputs change.',
      'Run `specify verify` without filtering for the final verdict. Resolve missing tools, missing reports, unexpected outcomes and drift. Never weaken a property, flip expectations or remove links just to pass.',
      'Separate proof outcomes, exhaustive finite checks, bounded or sampled runs, architecture checks, native tests, advisory findings and unverified assumptions. Include scope, bounds, skipped or cached checks and counterexamples.',
    ],
    commands: [
      'verify',
      'gate',
      'formal check',
      'conform',
      'refine',
      'mutate',
      'receipt',
      'drift',
      'audit',
    ],
  },
  {
    topic: 'improve',
    purpose: 'Expand coverage without freezing existing behavior',
    steps: [
      'Review `specify status` and `specify drift` regularly and on each change. Revisit candidates after incidents and fixes. Treat mismatches as questions about intent before editing a spec.',
      'Keep strict enforcement where it already works. Initial setup selects strict for empty projects and incremental for existing projects. Review the new baseline and lock before committing them. Setup preserves existing configuration. For a legacy project using warn, review gaps, run `specify baseline` if needed and set policy to incremental in `formal/specify.json`.',
      'Incremental policy accepts unchanged baseline gaps. New or changed gaps block. For an unbound production file, use `specify impact --file src/queue.py` to trace the behavior. Add `- Implementation: src/queue.py` to the relevant requirement, close its coverage gaps and exercise the actual change.',
      'Missing or failing Verify results and failed formal checks still block a full incremental gate. Check report paths and exact test names, rerun native tests and fix failures. The baseline cannot excuse them.',
      'Run `specify baseline --refresh` after resolving debt. Inspect and commit the reduction. If refresh rejects growth, fix each new gap and retry. Preserve the previous baseline for comparison.',
      'Run the native suite and a full gate in CI. Move to strict policy when historical gaps are closed. Recheck mappings after refactors, especially wrappers, generated code and proof assumptions.',
      'For upgrades, use the new release CLI directly, bypassing the old pin. Run `specify doctor`, preview `specify upgrade --dry-run` and review the managed diff before applying it. Check the pinned launcher and rerun verification.',
    ],
    commands: ['status', 'drift', 'baseline', 'gate', 'doctor', 'upgrade'],
  },
];

export function registry() {
  return {
    version,
    topics: WORKFLOWS.map(({ topic, purpose }) => ({ topic, purpose })),
    workflows: PROJECT_WORKFLOWS,
    commands: COMMANDS,
    global_options: [...globalValues, ...globalFlags],
    exit_codes: ExitCode,
    backends: BACKENDS,
  };
}

const inline = (value: string): string => '`' + value + '`';

function instructions(info: Guidance): string[] {
  return [
    info.description,
    '',
    '- **When** ' + info.when,
    '- **Prerequisites** ' + info.prerequisites,
    '- **Examples** ' + info.examples.map((example) => inline(example)).join(' '),
    '- **Evidence** ' + info.evidence,
    '- **Limits** ' + info.limits,
    '- **On failure** ' + info.failure,
  ];
}

export function renderCapabilities(): string {
  return [
    '## Guide topics',
    '',
    ...WORKFLOWS.map(
      ({ topic, purpose }) => '- ' + inline('specify guide ' + topic) + ' — ' + purpose,
    ),
    '',
    '## Project workflows',
    '',
    'Choose one workflow for instructions with a read-only inventory of the project.',
    '',
    ...PROJECT_WORKFLOWS.map((name) => '- ' + inline('specify guide --workflow ' + name)),
    '',
    '## Commands',
    '',
    'Global options include ' +
      registry()
        .global_options.map((name) => inline(name))
        .join(', ') +
      '.',
    ...COMMANDS.flatMap((command) => [
      '',
      '### specify ' + command.name,
      '',
      ...instructions(command),
      ...command.parameters.map((param) => '- ' + inline(param.name) + ' — ' + param.description),
    ]),
    '',
    ...renderBackends(),
  ].join('\n');
}

function renderBackends(): string[] {
  return [
    '## Formal tools',
    '',
    'Use these links under the corresponding OpenSpec requirement. Adapt paths and identifiers to your project.',
    ...Object.entries(BACKENDS).flatMap(([name, info]) => [
      '',
      '### ' + name,
      '',
      ...instructions(info),
    ]),
  ];
}

export function renderWorkflow(flow: Workflow): string {
  return [
    '## ' + flow.purpose,
    '',
    ...flow.steps.map((step, i) => String(i + 1) + '. ' + step),
    '',
    'Related commands include ' +
      flow.commands.map((name) => inline('specify ' + name)).join(', ') +
      '.',
  ].join('\n');
}

function human(ctx: CliContext): boolean {
  return (ctx.outputFormat === 'text' || ctx.outputFormat === 'markdown') && !ctx.fields;
}

export function guideReport(topic = 'general') {
  const flow = WORKFLOWS.find((entry) => entry.topic === topic);
  if (!flow) {
    throw new Error(
      'Unknown guide topic. Choose ' + WORKFLOWS.map((entry) => entry.topic).join(', '),
    );
  }
  return {
    version,
    ...flow,
    topics: registry().topics,
    ...(topic === 'verify' ? { backends: BACKENDS } : {}),
  };
}

export function guide(topic: string, ctx: CliContext): number {
  const report = guideReport(topic);
  const output = [renderWorkflow(report)];
  if (topic === 'verify') {
    output.push('', ...renderBackends());
  }
  writeOutput(human(ctx) ? output.join('\n') : report, ctx);
  return 0;
}

export function capabilities(ctx: CliContext): number {
  writeOutput(
    human(ctx) ? '# Specify ' + version + '\n\n' + renderCapabilities() : registry(),
    ctx,
  );
  return 0;
}

import type { FormalCheck } from '../formal/types.js';
import type { CommandDefinition, Guidance, ParameterDefinition } from './types.js';

export const PROJECT_WORKFLOWS = [
  'adopt',
  'design',
  'investigate',
  'develop',
  'reconcile',
] as const;
export const globalValues = new Set(['--format', '--output-format', '--fields']);
export const globalFlags = new Set(['--json', '--quiet', '-q']);

/** Every link the parser can produce needs instructions. */
export const BACKENDS = {
  quint: {
    description: 'Explore a state machine for safety or progress violations',
    when: 'Ordering, retries or concurrency can break a requirement.',
    prerequisites:
      'Quint, a model with finite constants and the selected checker. State fairness assumptions for liveness.',
    examples: [
      '- Formal: quint formal/Queue.qnt noLoss',
      '- Formal: quint formal/Queue_before.qnt noLoss expect=fails',
    ],
    evidence:
      'TLC explores reachable states for those constants. Apalache bounds the steps. Simulation samples traces.',
    limits:
      'Each result covers the model. Replay traces against the production entry point to check the mapping.',
    failure:
      'Minimize the counterexample and reproduce it in a native test. Ensure the before model violates the same property.',
  },
  lean: {
    description: 'Prove a theorem about an explicit mathematical statement',
    when: 'A claim needs induction or holds over an unbounded domain.',
    prerequisites:
      'Lean with built imports. For independent comparison, use Lake Comparator and a reviewed challenge and witness.',
    examples: [
      '- Formal: lean formal/Queue.lean Queue.noLoss',
      '- Formal: lean formal/Queue.lean Queue.noLoss challenge=formal/Approved.lean witness=Queue.example',
    ],
    evidence: 'The named theorem, its statement and axioms, or comparison against the challenge.',
    limits:
      'Review assumptions, definitions and the correspondence with executable code. Use trusted inputs.',
    failure:
      'Check the statement, imports, axiom report and witness. Resolve mismatches before changing the challenge.',
  },
  lemmascript: {
    description: 'Check contracts on executable TypeScript with Dafny',
    when: 'A production decision fits the supported TypeScript subset.',
    prerequisites: 'LemmaScript (lsc), Dafny and a standalone module with contracts.',
    examples: ['- Formal: lemmascript src/policy.ts'],
    evidence: 'Verification of the supported module translation and its contracts.',
    limits: 'Callers, runtime data and the translation remain trust boundaries.',
    failure:
      'Separate unsupported syntax from failed obligations. Test input validation and return values at the caller.',
  },
  verus: {
    description: 'Check contracts on Rust code with Verus',
    when: 'A Rust library implements the decision that needs a proof.',
    prerequisites:
      'Verus and a standalone library. For a negative control, supply a unique replacement recipe.',
    examples: [
      '- Formal: verus src/policy.rs',
      '- Formal: verus src/policy.rs mutation=formal/guard.json',
    ],
    evidence:
      'Verification of linked Rust contracts. Mutation checks first verify the original and then require rejection of the edit.',
    limits:
      'Trusted code, build integration and use of the result by callers need separate checks.',
    failure:
      'Inspect the failed obligation. If the mutation survives, check its relevance and strengthen the contract.',
  },
  ael: {
    description: 'Enforce architectural decisions across modules',
    when: 'A requirement restricts dependencies or component boundaries.',
    prerequisites: 'AEL with a configured .ael project and bindings to the relevant files.',
    examples: ['- Formal: ael .ael'],
    evidence: 'A strict check of the declared architectural constraints.',
    limits: 'Unbound files, dynamic behavior and function semantics remain outside this check.',
    failure:
      'Inspect the reported dependency and binding coverage. Test a forbidden edge before trusting the rule.',
  },
} satisfies Record<FormalCheck['tool'], Guidance>;

export function assertTool(
  value: string | undefined,
): asserts value is FormalCheck['tool'] | undefined {
  if (value !== undefined && !Object.hasOwn(BACKENDS, value)) {
    throw new Error('--tool must be one of ' + Object.keys(BACKENDS).join(', '));
  }
}

const string = (name: string, description: string, required = false): ParameterDefinition => ({
  name,
  description,
  required,
  type: 'string',
});
const flag = (name: string, description: string): ParameterDefinition => ({
  name,
  description,
  required: false,
  type: 'boolean',
});
const root = string('--root', 'Project root containing openspec/ (default: current directory)');

const observations = string('--observations', 'Recorded JSON Lines events', true);
const report = string('--report', 'Native report relative to root');
const timeout = string('--timeout-ms', 'Deadline per check, 1–600000 milliseconds (default 60000)');
const quintBin = string('--quint-bin', 'Quint executable (default quint on PATH)');
const verusBin = string('--verus-bin', 'Verus executable (default verus on PATH)');
const aelBin = string('--ael-bin', 'AEL executable (default ael on PATH)');
const lakeBin = string('--lake-bin', 'Lake Comparator executable (default lake on PATH)');
const lemmascriptBin = string('--lemmascript-bin', 'LemmaScript executable (default lsc on PATH)');
const leanBin = string('--lean-bin', 'Lean executable (default lean on PATH)');

const tool = string('--tool', 'Filter by tool (' + Object.keys(BACKENDS).join(', ') + ')');
const checkOptions = [tool, timeout, quintBin, leanBin, lakeBin, lemmascriptBin, verusBin, aelBin];

const gateOptions = [
  root,
  string('--policy', 'strict, incremental or warn (default: formal/specify.json, else warn)'),
  flag('--changed', 'Skip unchanged Quint and ordinary Lean links'),
  string('--base', 'Git ref the drift lock and --changed compare against (default HEAD)'),
  flag(
    '--skip-verify',
    'Skip reported test outcomes, native evidence reports and receipt comparison',
  ),
  flag('--no-cache', 'Re-run every check instead of reusing cached passing results'),
  string(
    '--jobs',
    'Checks to run at the same time (default: 1; Quint runs may interfere when concurrent)',
  ),
  string('--test-report', 'Comma-separated JUnit XML or TAP files (default: config)'),
  string('--hook', 'stop or pre-push: report on stderr; a missing tool does not block'),
  ...checkOptions,
];
const requirement = string('--requirement', 'OpenSpec capability/requirement');
const selection = [root, requirement];
const file = string('--file', 'Project-relative source file');
const comparisonBase = string('--base', 'Git ref for change comparison (default HEAD)');
const inspectOptions = [root, comparisonBase, requirement];

const scope = [
  root,
  string('--area', 'File or directory under the project root'),
  flag('--changed', 'Inspect changed and untracked paths'),
  string('--base', 'Git base for change review (implies --changed)'),
  flag('--deep', 'Expand the bounded inventory and candidate search'),
];
const focus = [
  requirement,
  string('--test-report', 'Read this native JUnit or TAP report instead of configured reports'),
  string('--change', 'Overlay an active OpenSpec change'),
];
/** Public surface: the gate and formal checks for OpenSpec requirements, plus project setup. */
export const COMMANDS: CommandDefinition[] = [
  {
    name: 'init',
    description: 'Set up OpenSpec, formal/, the gate policy, agent instructions and hooks',
    when: 'After discovery, when the repository needs its first setup.',
    prerequisites: 'A writable root. Install OpenSpec or allow npx to run it for a new project.',
    examples: ['specify init'],
    evidence: 'Reports setup paths and hook installation.',
    limits: 'Writes project files. Existing specs still need coverage review.',
    failure: 'Check OpenSpec availability, file permissions and existing hooks before retrying.',
    parameters: [
      root,
      string('--agents', 'Agent instruction file (default AGENTS.md under the root)'),
      string('--tools', 'Tools passed to `openspec init --tools` (default claude,codex)'),
      string('--openspec-bin', 'OpenSpec executable (default openspec on PATH, else npx)'),
      flag('--skip-openspec', 'Do not run openspec init'),
      flag('--ci', 'Install the pinned GitHub Actions workflow'),
    ],
  },
  {
    name: 'design',
    description: 'Read behavior, iterate on Markdown drafts and publish a reviewed OpenSpec delta',
    when: 'Exploring or agreeing on behavior before implementing it.',
    prerequisites:
      'An area name. To save, supply a change name and a complete Markdown draft on stdin.',
    examples: ['specify design --area queue --details'],
    evidence:
      'Reviewed behavior, revision history and declared evidence. Acceptance records a decision for a specific revision.',
    limits: 'Only accept after an explicit decision. Declared links still need verification.',
    failure:
      'Resolve assumptions, inspect the latest diff and propose again when the baseline changes.',
    parameters: [
      root,
      string('--area', 'OpenSpec capability', true),
      string('--change', 'Change name, required for writes'),
      flag('--save', 'Read a complete Markdown draft from stdin'),
      flag('--propose', 'Propose the saved draft for review'),
      string('--accept', 'Accept the current proposed revision by digest'),
      string('--decision', 'User decision or review reference for acceptance'),
      flag('--history', 'Show earlier iterations'),
      flag('--details', 'Show evidence declarations separately'),
    ],
  },
  {
    name: 'audit',
    description: 'Prepare an offline advisory review of requirements, claims and code',
    when: 'The translation from prose to a proof or test needs an independent challenge.',
    prerequisites:
      'A requirement. Select a project file for a code review or a Dafny lemma for a ClaimCheck mapping.',
    examples: ['specify audit --requirement queue/Delivery'],
    evidence: 'A review prompt and, with suitable inputs, a mapping for external review.',
    limits: 'Advisory only. The handoff runs no external reviewer and supplies no gate evidence.',
    failure: 'Check the requirement ID, file and lemma. Reproduce findings with native tests.',
    parameters: [
      root,
      requirement,
      file,
      string('--lane', 'Meta code-proof lane (breeze or flight)'),
      string('--semantics', 'Breeze semantics (wp or sc)'),
      string('--lemma', 'Dafny lemma for ClaimCheck'),
    ],
  },
  {
    name: 'conform',
    description: 'Check recorded executions against reviewed rules',
    when: 'A reviewed rule can be checked against real inputs, outputs or state transitions.',
    prerequisites:
      'Ordered JSON Lines events from the production boundary and independent JSON rules.',
    examples: ['specify conform --observations events.jsonl --rules rules.json'],
    evidence: 'Matching rule counts and failures for the supplied observations.',
    limits:
      'The sample covers only the recorded cases. Missing triggers and uncovered events fail the check.',
    failure:
      'Inspect the event and rule numbers, check trace continuity and reproduce mismatches through the caller.',
    parameters: [...selection, observations, string('--rules', 'Reviewed rules file', true)],
  },
  {
    name: 'refine',
    description: 'Compare actual outputs with reviewed finite cases',
    when: 'A decision has a small domain or a reviewed set of critical inputs.',
    prerequisites:
      'A reviewed case list, declared sources and build artifacts, and a digest-bound native report.',
    examples: ['specify refine --contract formal/refinement.json --report reports/refinement.json'],
    evidence: 'Matched cases, witnesses and counterexamples for the declared build inputs.',
    limits:
      'Agreement covers the listed inputs. The runner and completeness of the case list need independent review.',
    failure:
      'Rebuild stale inputs. Inspect missing cases and replay wrong results through the production entry point.',
    parameters: [
      ...selection,
      report,
      string('--contract', 'Approved cases file (default formal/refinement.json)'),
    ],
  },
  {
    name: 'mutate',
    description: 'Check caller mutations against the reviewed inventory',
    when: 'Checking whether tests detect a caller ignoring or misusing a verified result.',
    prerequisites:
      'A reviewed mutation plan and a native report with input hashes and original and mutated observations.',
    examples: ['specify mutate --plan formal/mutations.json --report reports/mutations.json'],
    evidence: 'Each recorded case is classified as killed, survived or inconclusive.',
    limits:
      'The native harness performs mutations. This check reads the report and cannot attest which binary ran.',
    failure:
      'Verify the original control and predicted violation. Strengthen the test when a relevant mutation survives.',
    parameters: [
      ...selection,
      report,
      string('--plan', 'Mutation inventory (default formal/mutations.json)'),
    ],
  },
  {
    name: 'receipt',
    description: 'Write a JSON snapshot of native evidence and declared inputs to stdout',
    when: 'Transferring completed test reports to a separate verification job or guarding against stale inputs.',
    prerequisites:
      'Configure receipt in formal/specify.json. Produce the lock, linked inputs and native reports first.',
    examples: ['specify receipt'],
    evidence:
      'A file inventory and digests to save at the configured receipt path for gate comparison.',
    limits:
      'A receipt can detect later changes. It cannot establish who ran a test or validate missing dependencies.',
    failure:
      'Investigate changed inputs, rerun the native jobs and regenerate the receipt in the same trusted job.',
    parameters: [root],
  },
  {
    name: 'formal check',
    description: 'Run the formal checks linked from OpenSpec requirements',
    when: 'Developing one property or evaluating an OpenSpec change before merging it.',
    prerequisites: 'A Formal link under a requirement and its selected toolchain.',
    examples: ['specify formal check --tool lean'],
    evidence: 'Linked outcomes, expectations, evidence scopes and uncovered requirements.',
    limits: 'A filtered run omits other tools. Run the gate for policy, reports and drift.',
    failure:
      'Distinguish tool errors from violations. Inspect the failing obligation or counterexample.',
    parameters: [
      root,
      string('--change', 'Include an OpenSpec change: its delta specs override the main specs'),
      ...checkOptions,
    ],
  },
  {
    name: 'gate',
    description:
      'One verdict: formal checks, coverage policy, Verify test results and the drift lock',
    when: 'Before merging a change or enforcing requirements in CI.',
    prerequisites:
      'Current linked artifacts, configured tools, fresh native reports and the review base for comparison.',
    examples: ['specify gate --policy strict --no-cache'],
    evidence:
      'One policy verdict over selected checks, expected outcomes, tests, native evidence, receipt and lock.',
    limits:
      'Partial checks and hook tolerances can omit evidence. A pass applies only to the covered claims.',
    failure:
      'Repair the cause or propose a reviewed requirement change. Preserve negative controls and required checks.',
    parameters: gateOptions,
  },
  {
    name: 'lock',
    description: 'Snapshot requirements, links and reviewed inputs in formal/specify.lock',
    when: 'Intent, checks, reviewed dependencies, evidence bindings or report paths have changed.',
    prerequisites:
      'Review the diff and name affected requirements in the OpenSpec change proposal.',
    examples: ['specify lock'],
    evidence: 'A new formal/specify.lock snapshot for comparison and commit.',
    limits: 'A snapshot records inputs. It cannot demonstrate correctness or approve a change.',
    failure:
      'Check link syntax and paths. Resolve unexpected deletions before committing the lock.',
    parameters: [root],
  },
  {
    name: 'trace export',
    description: 'Write ITF traces of the Quint models for conformance tests to replay',
    when: 'Adding a model or updating the implementation replay after model changes.',
    prerequisites: 'Quint and at least one linked model expected to hold.',
    examples: ['specify trace export --traces 3 --seed 1'],
    evidence: 'Sampled ITF traces written to disk for replay.',
    limits: 'Export alone exercises no production code and samples only some behaviors.',
    failure:
      'Check the model entry point, initial states and tool diagnostics. Keep a failing trace as a regression.',
    parameters: [
      root,
      string('--out', 'Output directory (default formal/traces)'),
      string('--traces', 'Traces per model (default 10)'),
      string('--max-steps', 'Steps per trace (default 20)'),
      string('--seed', 'Random seed (default 1)'),
      quintBin,
    ],
  },
  {
    name: 'discover',
    description: 'Inventory the project or infer candidate rules from recorded executions',
    when: 'Starting in a new or unfamiliar repository, including an empty one.',
    prerequisites: 'Read access to the project root. No prior Specify setup required.',
    examples: ['specify discover', 'specify discover --observations events.jsonl'],
    evidence:
      'Repository signals or observed relationships with support counts and trace discontinuities.',
    limits:
      'Use inventory options separately from recorded events. Neither establishes intent or proves that checks pass.',
    failure:
      'Confirm the project root and inspect unrecognized build, spec and test conventions manually.',
    parameters: [
      ...scope,
      { ...observations, required: false },
      string('--requirement', 'Filter recorded events by requirement. Requires --observations.'),
    ],
  },
  {
    name: 'status',
    description: 'Inspect current coverage and remaining gaps',
    when: 'Resuming work or choosing the next requirement to adopt.',
    prerequisites: 'Project files and an optional requirement ID to narrow the review.',
    examples: ['specify status'],
    evidence: 'An overview of existing links and gaps.',
    limits: 'Inventory alone cannot tell whether a test exercises the intended behavior.',
    failure: 'Verify the selected requirement and review malformed or absent links.',
    parameters: [root, comparisonBase, ...focus],
  },
  {
    name: 'impact',
    description: 'List affected requirements, drift and unmapped files',
    when: 'Planning edits and again after reviewing the final diff.',
    prerequisites: 'A change comparison or a project-relative file to investigate.',
    examples: ['specify impact --file src/queue.py'],
    evidence: 'Affected requirements, tests to rerun and gaps in the available mapping.',
    limits: 'Indirect callers and unlinked sources may be missed.',
    failure:
      'Check the base ref and path. Trace indirect effects through callers and tests manually.',
    parameters: [...inspectOptions, file],
  },
  {
    name: 'drift',
    description: 'Look for discrepancies between requirements and implementation evidence',
    when: 'After changes to code, requirements, checks or their mappings.',
    prerequisites: 'Current project files and a suitable review base.',
    examples: ['specify drift'],
    evidence: 'Drift signals for review.',
    limits: 'A clean comparison cannot establish semantic equivalence.',
    failure:
      'Identify the intended behavior, reproduce the discrepancy and fix code or propose a spec change.',
    parameters: inspectOptions,
  },
  {
    name: 'guide',
    description: 'Get a finding template, topic instructions or a project-aware workflow',
    when: 'Starting work or choosing how to investigate, implement or verify a requirement.',
    prerequisites: 'Only the Specify CLI.',
    examples: ['specify guide discover'],
    evidence: 'Instructions and examples for the selected task.',
    limits: 'Guidance does not modify the repository or verify claims.',
    failure: 'Run the guide without a topic to list available topics.',
    parameters: [
      string('topic', 'Optional guide topic. Omit when selecting a project workflow.'),
      root,
      string('--workflow', 'Project workflow (' + PROJECT_WORKFLOWS.join(', ') + ')'),
    ],
  },
  {
    name: 'investigate',
    description: 'Prioritize counterexample searches using evidence, gaps and Git changes',
    when: 'Prioritizing behaviors to challenge before or after a change.',
    prerequisites:
      'Read access to the project. Include a change or native test report to focus the investigation.',
    examples: ['specify investigate --requirement queue/Delivery'],
    evidence:
      'A prioritized review of requirements, candidate properties, test results and Git drift.',
    limits: 'A lead needs independent confirmation. No test or verifier is executed.',
    failure:
      'Check the selected requirement and change. If history is unavailable, inspect the affected files directly.',
    parameters: [
      ...scope,
      ...focus,
      flag(
        '--walkthrough',
        'Prepare an evidence brief for an agent to write an offline HTML walkthrough',
      ),
    ],
  },
  {
    name: 'capture',
    description: 'Preview or write an OpenSpec proposal for a regression',
    when: 'A reproduced regression reveals a missing requirement.',
    prerequisites:
      'Adapt the finding template from the guide. Include intent, reproduction, control and existing evidence files.',
    examples: ['specify capture --input finding.json'],
    evidence:
      'A preview of the proposal and added requirement. Opt in to write a new OpenSpec change.',
    limits: 'The draft cannot validate the finding, run checks or modify an existing requirement.',
    failure:
      'Check paths, change IDs and evidence links. For an existing requirement, propose a MODIFIED delta retaining prior links.',
    parameters: [
      root,
      string('--input', 'JSON finding file, see specify guide', true),
      flag('--write', 'Write a new proposal and delta without replacing existing requirements'),
    ],
  },
  {
    name: 'capabilities',
    description: 'List supported commands, parameters, guide topics and formal tools',
    when: 'An agent needs to discover the installed interface or diagnose outdated instructions.',
    prerequisites: 'Only the Specify CLI.',
    examples: ['specify capabilities --format json'],
    evidence: 'The command and backend registry shipped with this version.',
    limits: 'Support in the CLI does not imply the tools are installed in the project.',
    failure: 'Check the resolved executable and version, then inspect project setup with doctor.',
    parameters: [],
  },
  {
    name: 'doctor',
    description: 'Inspect the project’s Specify installation',
    when: 'After setup, before upgrading or when agent instructions look outdated.',
    prerequisites: 'Read access to the project root.',
    examples: ['specify doctor'],
    evidence: 'Diagnostics for managed instructions, skills, hooks, version pin and CI.',
    limits: 'Healthy setup says nothing about requirement coverage or correctness.',
    failure:
      'Use the new release CLI directly to preview an upgrade. Review changed files before applying it.',
    parameters: [root],
  },
  {
    name: 'upgrade',
    description: 'Refresh managed project guidance',
    when: 'The installed CLI has changed or managed instructions are stale.',
    prerequisites: 'An initialized project. Review local edits and any breaking changes first.',
    examples: ['specify upgrade --dry-run'],
    evidence: 'A preview or result of updating managed files.',
    limits:
      'Downgrades and unknown schemas are refused. Check custom instructions, hooks and CI separately.',
    failure:
      'Resolve customization conflicts and review the migration before allowing a breaking update.',
    parameters: [
      root,
      flag('--dry-run', 'Preview changes without writing'),
      flag('--allow-breaking', 'Allow a breaking migration'),
    ],
  },
  {
    name: 'baseline',
    description: 'Record existing gaps for incremental enforcement',
    when: 'Adopting Specify in a repository with known historical coverage gaps.',
    prerequisites: 'Review current gaps and decide which can be tracked temporarily.',
    examples: ['specify baseline'],
    evidence: 'A snapshot of existing debt in formal/specify.baseline.json for future comparisons.',
    limits:
      'Recorded gaps remain unverified. Refresh only removes resolved debt and rejects growth.',
    failure: 'Inspect the diff and resolve new gaps before explicitly refreshing reviewed debt.',
    parameters: [root, flag('--refresh', 'Remove resolved debt from an existing baseline')],
  },
  {
    name: 'verify',
    description: 'Run the gate using the project’s verification policy',
    when: 'Checking a completed change after refreshing native reports.',
    prerequisites: 'The same tools, linked inputs and reports as gate.',
    examples: ['specify verify --no-cache'],
    evidence: 'The gate verdict and its supporting results.',
    limits:
      'This alias for gate reads existing test reports. Run the native test suite separately.',
    failure:
      'Identify the failing requirement and fix the implementation, evidence or tooling before retrying.',
    parameters: gateOptions,
  },
];

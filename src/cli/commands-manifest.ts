import type { CommandDefinition, ParameterDefinition } from './types.js';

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

const selection = [root, string('--requirement', 'OpenSpec capability/requirement')];
const observations = string('--observations', 'Recorded JSON Lines events', true);
const report = string('--report', 'Native report relative to root');
const timeout = string('--timeout-ms', 'Deadline per check, 1–600000 milliseconds (default 60000)');
const quintBin = string('--quint-bin', 'Quint executable (default quint on PATH)');
const verusBin = string('--verus-bin', 'Verus executable (default verus on PATH)');
const aelBin = string('--ael-bin', 'AEL executable (default ael on PATH)');
const lakeBin = string('--lake-bin', 'Lake Comparator executable (default lake on PATH)');
const lemmascriptBin = string('--lemmascript-bin', 'LemmaScript executable (default lsc on PATH)');
const leanBin = string('--lean-bin', 'Lean executable (default lean on PATH)');

const scope = [
  root,
  string('--area', 'File or directory under the project root'),
  flag('--changed', 'Inspect changed and untracked paths'),
  string('--base', 'Git base for change review (implies --changed)'),
  flag('--deep', 'Expand the bounded inventory and candidate search'),
];
const focus = [
  string('--requirement', 'Capability/requirement to inspect'),
  string('--test-report', 'Read this native JUnit or TAP report instead of configured reports'),
  string('--change', 'Overlay an active OpenSpec change'),
];
/** Public surface: the gate and formal checks for OpenSpec requirements, plus project setup. */
export const COMMANDS: CommandDefinition[] = [
  {
    name: 'init',
    description: 'Set up OpenSpec, formal/, the gate policy, agent instructions and hooks',
    parameters: [
      root,
      string('--agents', 'Agent instruction file (default AGENTS.md under the root)'),
      string('--tools', 'Tools passed to `openspec init --tools` (default claude)'),
      string('--openspec-bin', 'OpenSpec executable (default openspec on PATH, else npx)'),
      flag('--skip-openspec', 'Do not run openspec init'),
    ],
  },
  {
    name: 'guide',
    description: 'Inspect project signals and suggest an agent workflow before or after setup',
    parameters: [root, string('--workflow', 'adopt, design, investigate, develop or reconcile')],
  },
  {
    name: 'design',
    description: 'Read behavior, iterate on Markdown drafts and publish a reviewed OpenSpec delta',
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
    name: 'discover',
    description: 'Inventory a project or infer candidate rules from recorded executions',
    parameters: [
      ...scope,
      { ...observations, required: false },
      string('--requirement', 'Filter recorded events by requirement'),
    ],
  },
  {
    name: 'status',
    description: 'Show requirement links, evidence gaps and reported native test results',
    parameters: [root, ...focus],
  },
  {
    name: 'investigate',
    description: 'Prioritize counterexample searches using evidence, gaps and Git changes',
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
    name: 'drift',
    description: 'Compare requirements and linked files against Git',
    parameters: [root, string('--base', 'Git reference (default HEAD)')],
  },
  {
    name: 'capture',
    description: 'Preview or write an OpenSpec proposal for a regression',
    parameters: [
      root,
      string('--input', 'JSON finding file, see specify guide', true),
      flag('--write', 'Write a new proposal and delta without replacing existing requirements'),
    ],
  },
  {
    name: 'audit',
    description: 'Prepare an offline advisory review of requirements, claims and code',
    parameters: [
      root,
      string('--requirement', 'OpenSpec capability/requirement'),
      string('--file', 'Project-relative source file'),
      string('--lane', 'Meta code-proof lane (breeze or flight)'),
      string('--semantics', 'Breeze semantics (wp or sc)'),
      string('--lemma', 'Dafny lemma for ClaimCheck'),
    ],
  },
  {
    name: 'impact',
    description: 'List affected requirements, drift and unmapped files',
    parameters: [root, string('--base', 'Git ref to compare against (default HEAD)')],
  },
  {
    name: 'conform',
    description: 'Check recorded executions against reviewed rules',
    parameters: [...selection, observations, string('--rules', 'Reviewed rules file', true)],
  },
  {
    name: 'refine',
    description: 'Compare actual outputs with reviewed finite cases',
    parameters: [...selection, report, string('--contract', 'Approved cases file')],
  },
  {
    name: 'mutate',
    description: 'Check caller mutations against the reviewed inventory',
    parameters: [...selection, report, string('--plan', 'Mutation inventory')],
  },
  {
    name: 'receipt',
    description: 'Write a JSON snapshot of native evidence and declared inputs to stdout',
    parameters: [root],
  },
  {
    name: 'formal check',
    description:
      'Run the Quint, Lean, Verus, LemmaScript and AEL checks linked from OpenSpec requirements',
    parameters: [
      root,
      string('--tool', 'Filter by tool (quint, lean, lemmascript, verus or ael)'),
      string('--change', 'Include an OpenSpec change: its delta specs override the main specs'),
      timeout,
      quintBin,
      leanBin,
      lakeBin,
      lemmascriptBin,
      verusBin,
      aelBin,
    ],
  },
  {
    name: 'gate',
    description:
      'One verdict: formal checks, coverage policy, Verify test results and the drift lock',
    parameters: [
      root,
      string('--policy', 'strict or warn (default: formal/specify.json, else warn)'),
      flag('--changed', 'Skip unchanged Quint and ordinary Lean links'),
      string('--base', 'Git ref the drift lock and --changed compare against (default HEAD)'),
      flag('--skip-verify', 'Do not require test results for Verify lines'),
      flag('--no-cache', 'Re-run every check instead of reusing cached passing results'),
      string(
        '--jobs',
        'Checks to run at the same time (default: 1; Quint runs may interfere when concurrent)',
      ),
      string('--test-report', 'Comma-separated JUnit XML or TAP files (default: config)'),
      string('--hook', 'stop or pre-push: report on stderr; a missing tool does not block'),
      string('--tool', 'Filter by tool (quint, lean, lemmascript, verus or ael)'),
      timeout,
      quintBin,
      leanBin,
      lakeBin,
      lemmascriptBin,
      verusBin,
      aelBin,
    ],
  },
  {
    name: 'lock',
    description: 'Write formal/specify.lock: each link, its expectation and property text hash',
    parameters: [root],
  },
  {
    name: 'trace export',
    description: 'Write ITF traces of the Quint models for conformance tests to replay',
    parameters: [
      root,
      string('--out', 'Output directory (default formal/traces)'),
      string('--traces', 'Traces per model (default 10)'),
      string('--max-steps', 'Steps per trace (default 20)'),
      string('--seed', 'Random seed (default 1)'),
      quintBin,
    ],
  },
];

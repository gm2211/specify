/** What a linked check must observe. `fails` marks a "before" model or mutation that must break. */
export type Expectation = 'holds' | 'fails';
export type QuintKind = 'invariant' | 'temporal';

export interface QuintFormalCheck {
  tool: 'quint';
  /** Relative to the project root (the directory that contains `openspec/`). */
  file: string;
  property: string;
  kind: QuintKind;
  /** `verify` explores states with a model checker; `simulate` samples random traces. */
  mode: 'verify' | 'simulate';
  /** TLC explores every reachable state; Apalache is bounded by maxSteps; simulation uses Quint's own runner. */
  backend: 'tlc' | 'apalache' | 'typescript';
  expect: Expectation;
  main?: string;
  /** Apalache and simulation only. */
  maxSteps?: number;
  /** Simulation only; both required for reproducible sampling. */
  samples?: number;
  seed?: number;
}

export interface LeanFormalCheck {
  tool: 'lean';
  /** Relative to the project root. */
  file: string;
  challenge?: string;
  witness?: string;
  /** Public, fully qualified theorem name. */
  property: string;
  expect: 'holds';
}

export type FormalCheck =
  | QuintFormalCheck
  | LeanFormalCheck
  | { tool: 'verus'; file: string; property: 'crate'; expect: 'holds'; mutation?: never }
  | { tool: 'verus'; file: string; property: 'crate'; expect: 'fails'; mutation: string }
  | { tool: 'lemmascript'; file: string; property: 'module'; expect: 'holds' }
  | { tool: 'ael'; file: '.ael'; property: 'architecture'; expect: 'holds' };

export type EvidenceScope = 'formal-models-only' | 'linked-checks-only' | 'test-reports-only';

export function evidenceScope(results: FormalCheckResult[]): EvidenceScope {
  return results.some(
    ({ check }) =>
      check?.tool === 'lemmascript' || check?.tool === 'verus' || check?.tool === 'ael',
  )
    ? 'linked-checks-only'
    : 'formal-models-only';
}

/** `holds`: no violation / proof accepted. `fails`: counterexample or rejected proof. */
export type FormalStatus = 'holds' | 'fails' | 'error' | 'timeout' | 'unavailable';
export type FormalEvidence =
  | 'simulation'
  | 'bounded-model-check'
  | 'exhaustive-model-check'
  | 'proof'
  | 'architecture'
  | 'lean-comparison'
  | 'mutation'
  | 'typescript-verification'
  | 'rust-verification';

export interface FormalScope {
  mode: 'simulate' | 'verify';
  backend: 'tlc' | 'apalache' | 'typescript';
  kind: QuintKind;
  maxSteps?: number;
  samples?: number;
  seed?: number;
}

export interface FormalOutcome {
  status: FormalStatus;
  evidence: FormalEvidence;
  stdout: string;
  stderr: string;
  durationMs: number;
  exitCode: number | null;
  message?: string;
  axioms?: string[];
  statement?: string;
  sandboxed?: boolean;
  scope?: FormalScope;
  /** The counterexample trace the tool printed, when one was found. */
  trace?: string;
}

export interface ProcessResult {
  exitCode: number | null;
  stdout: string;
  stderr: string;
  timedOut: boolean;
  unavailable: boolean;
  outputLimit: boolean;
  durationMs: number;
  message?: string;
}

export interface RunProcessOptions {
  cwd: string;
  timeoutMs: number;
  env?: NodeJS.ProcessEnv;
}

/** Where a `Formal:` line was written. */
export interface FormalSource {
  /** Spec file relative to the project root. */
  file: string;
  line: number;
  text: string;
}

export interface FormalCheckResult {
  /** `<capability>/<requirement name>`, e.g. `snooze/Resumed worker works again`. */
  requirementId: string;
  source: FormalSource;
  /** Absent when the `Formal:` line could not be parsed. */
  check?: FormalCheck;
  outcome: FormalOutcome;
  /** True only when the observed status equals the expectation. */
  ok: boolean;
  /** Set when the link comes from an active OpenSpec change's delta specs. */
  change?: string;
  /** True when the outcome was reused from the gate cache instead of running the tool. */
  cached?: boolean;
}

/** `Formal: none (reason)`: the requirement is deliberately not modeled. */
export interface FormalWaiver {
  requirementId: string;
  reason: string;
  source: FormalSource;
}

/** `Verify: test "<name>"`: a test in the project's own test report that ties the model to code. */
export interface VerifyLink {
  requirementId: string;
  source: FormalSource;
  /** Substring that must match at least one test case name. Absent when the line is invalid. */
  test?: string;
  error?: string;
}

export interface FormalCheckSummary {
  valid: boolean;
  scope: EvidenceScope;
  root: string;
  results: FormalCheckResult[];
  /** Requirements with no `Formal:` link and no waiver; listed so missing coverage stays visible. */
  unlinkedRequirementIds: string[];
  /** Requirements waived with `Formal: none (reason)`. */
  waivers: FormalWaiver[];
  totals: { checks: number; ok: number; notOk: number };
}

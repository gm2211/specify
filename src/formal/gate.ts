import { assessBaseline } from './baseline.js';
import { checkBindings, type BoundResult } from './evidence.js';
import { checkReceipt } from './receipt.js';
import { verifyFailureBlocksGate } from './policy-strictness.js';
import fs from 'node:fs';
import path from 'node:path';
import { CheckCache, mapLimit } from './cache.js';
import { matchesExpectation, runReferences, type CheckFormalOptions } from './check.js';
import { loadConfig, type Policy } from './config.js';
import { changedFiles, fileAtRef, gitPaths } from './git.js';
import {
  buildLock,
  changedDeltas,
  diffLocks,
  LOCK_FILE,
  parseLock,
  serializeLock,
  type Weakening,
} from './lock.js';
import { listActiveChanges, scanOpenSpec, type FormalReference } from './openspec.js';
import { evaluatePolicy, type PolicyFinding } from './policy.js';
import {
  evidenceScope,
  type EvidenceScope,
  type FormalCheckResult,
  type FormalWaiver,
} from './types.js';
import { checkVerifyLinks, loadTestReports, type VerifyResult } from './verify.js';

export interface GateOptions extends Omit<CheckFormalOptions, 'change'> {
  /** Overrides `formal/specify.json`. */
  policy?: Policy;
  /** Run only checks whose spec or model file differs from the base ref. */
  changed?: boolean;
  /** Git ref the drift lock and `changed` compare against (default HEAD). */
  base?: string;
  /** Do not require test results for `Verify:` lines (hooks run before the tests do). */
  skipVerify?: boolean;
  /** Test report files; overrides `testReports` in the config. */
  testReports?: string[];
  /** A missing tool does not fail the gate (for local hooks; CI installs the tools). */
  tolerateUnavailable?: boolean;
  /** Re-run every check instead of reusing passing results cached under `.specify/cache/gate`. */
  noCache?: boolean;
  /** Checks run at the same time (default 1; concurrent Quint runs can interfere, see DEFAULT_JOBS). */
  jobs?: number;
}

/**
 * Serial by default: concurrent `quint verify` runs share one Apalache/TLC working directory
 * (`_apalache-out`) and returned unrecognized output in CI. `--jobs` opts in to concurrency.
 */
const DEFAULT_JOBS = 1;

export type LockStatus = 'ok' | 'missing' | 'stale' | 'invalid';

export interface MatrixRow {
  requirementId: string;
  model: string;
  rust?: string;
  typescript?: string;
  mutation?: string;
  architecture?: string;
  before: string;
  test: string;
}

export interface GateSummary {
  valid: boolean;
  scope: EvidenceScope;
  root: string;
  policy: Policy;
  results: FormalCheckResult[];
  /** Checks left out by `--changed` because neither their spec nor their model changed. */
  skippedChecks: number;
  /** Checks answered from the cache of passing results instead of being run. */
  cachedChecks: number;
  waivers: FormalWaiver[];
  findings: PolicyFinding[];
  verify: VerifyResult[];
  evidence: BoundResult[];
  lock: { status: LockStatus; weakenings: Weakening[] };
  matrix: MatrixRow[];
  /** Why the gate is closed; empty when `valid`. */
  failures: string[];
  /** Reported but not failing (the `warn` policy, tolerated missing tools). */
  warnings: string[];
  totals: { requirements: number; checks: number; ok: number; notOk: number };
}

const FROM_CHANGE = 'openspec/changes/';

export async function runGate(options: GateOptions): Promise<GateSummary> {
  const root = path.resolve(options.root);
  const config = loadConfig(root);
  const policy = options.policy ?? config.policy;
  const strict = policy !== 'warn';
  const scan = scanOpenSpec(root);
  const changed = changedFiles(root, options.base);

  // Main specs, then the delta specs of every active change.

  const pending: Array<{ ref: FormalReference; change?: string }> = scan.references.map((ref) => ({
    ref,
  }));
  const findings = evaluatePolicy(scan);
  const sections = [...scan.requirements];
  const verifyLinks = [...scan.verifies];
  for (const change of listActiveChanges(root)) {
    const overlay = scanOpenSpec(root, change);
    const fromChange = <T extends { source: { file: string } }>(items: T[]): T[] =>
      items.filter((item) => item.source.file.startsWith(FROM_CHANGE));

    pending.push(...fromChange(overlay.references).map((ref) => ({ ref, change })));
    sections.push(...fromChange(overlay.requirements));
    verifyLinks.push(...fromChange(overlay.verifies));
    const known = new Set(findings.map((finding) => `${finding.rule}\n${finding.requirementId}`));
    for (const finding of evaluatePolicy(overlay)) {
      if (
        (policy === 'incremental' &&
          fromChange(overlay.requirements).some(
            (r) => r.requirementId === finding.requirementId,
          )) ||
        !known.has(`${finding.rule}\n${finding.requirementId}`)
      ) {
        findings.push({ ...finding, change });
      }
    }
  }

  const touchedFile = (file: string) => gitPaths(root, file).some((name) => changed?.has(name));
  const touched = new Set(
    sections
      .filter((r) => r.bindings?.some((b) => touchedFile(b.file)))
      .map((r) => r.requirementId),
  );
  const dependent = new Set(
    sections
      .filter((r) => r.bindings?.some((b) => b.kind === 'Dependency'))
      .map((r) => r.requirementId),
  );
  const selected =
    options.changed && changed
      ? pending.filter(
          ({ ref }) =>
            ref.check?.tool === 'ael' ||
            ref.check?.tool === 'verus' ||
            ref.check?.tool === 'lemmascript' ||
            (ref.check?.tool === 'lean' && ref.check.challenge !== undefined) ||
            touched.has(ref.requirementId) ||
            changed.has(ref.source.file) ||
            (ref.check && touchedFile(ref.check.file)),
        )
      : pending;
  const byTool = selected.filter(
    ({ ref }) => !options.tool || !ref.check || ref.check.tool === options.tool,
  );
  const cache = new CheckCache({
    root,
    quintBin: options.quintBin ?? 'quint',
    leanBin: options.leanBin ?? 'lean',
    disabled: options.noCache,
  });
  let cachedChecks = 0;
  const results = await mapLimit(byTool, options.jobs ?? DEFAULT_JOBS, async ({ ref, change }) => {
    const hit =
      ref.check && !dependent.has(ref.requirementId) ? await cache.get(ref.check) : undefined;
    let result: FormalCheckResult;
    if (ref.check && hit) {
      cachedChecks++;
      result = {
        requirementId: ref.requirementId,
        source: ref.source,
        check: ref.check,
        outcome: hit,
        ok: matchesExpectation(hit.status, ref.check.expect),
        cached: true,
      };
    } else {
      [result] = await runReferences([ref], options);
      if (result.check && result.ok) await cache.set(result.check, result.outcome);
    }
    return change ? { ...result, change } : result;
  });

  const reports = options.testReports ?? config.testReports;
  const verify = checkVerifyLinks(verifyLinks, loadTestReports(root, reports));

  // Drift lock: the committed lock must match the specs, and nothing may be weaker than at base.
  const current = buildLock(root, scan);
  const lockPath = path.join(root, LOCK_FILE);
  let status: LockStatus = 'ok';
  if (!fs.existsSync(lockPath)) {
    status = Object.keys(current.requirements).length ? 'missing' : 'ok';
  } else if (fs.readFileSync(lockPath, 'utf8') !== serializeLock(current)) {
    status = 'stale';
  }
  let weakenings: Weakening[] = [];
  const baseText = changed ? fileAtRef(root, options.base ?? 'HEAD', LOCK_FILE) : undefined;
  if (baseText !== undefined) {
    try {
      weakenings = diffLocks(
        parseLock(baseText),
        current,
        new Set(changedDeltas(root, changed).keys()),
      );
    } catch {
      status = 'invalid';
    }
  }

  const baseline = assessBaseline(
    root,
    scan,
    options.base ?? 'HEAD',
    policy === 'incremental',
    sections
      .slice(scan.requirements.length)
      .filter((r) => !findings.some((f) => f.change && f.requirementId === r.requirementId)),
  );
  const failures: string[] = [...baseline.errors];
  const warnings: string[] = [...baseline.warnings];
  const policyProblem = (message: string): void => {
    (strict ? failures : warnings).push(message);
  };
  const evidence = checkBindings(root, sections, options.skipVerify);
  if (!options.skipVerify && config.receipt) {
    const problem = checkReceipt(root, reports);
    evidence.push({
      requirementId: 'project',
      kind: 'receipt',
      scope: 'declared-files',
      valid: !problem,
      detail: problem ?? config.receipt,
    });
  }
  for (const entry of evidence)
    if (!entry.valid) policyProblem(`${entry.requirementId}: ${entry.kind} ${entry.detail}`);
  for (const result of results) {
    if (result.ok) continue;
    const label = `${result.requirementId}: ${result.outcome.message ?? result.outcome.status}`;
    if (options.tolerateUnavailable && result.outcome.status === 'unavailable') {
      warnings.push(`${label} (not run here; CI runs it)`);
    } else failures.push(label);
  }
  for (const finding of findings) {
    const scope = finding.change ? ` (change ${finding.change})` : '';
    const message = `${finding.requirementId}${scope}: ${finding.message}`;
    if (baseline.grandfathered(finding)) warnings.push('Baseline gap: ' + message);
    else policyProblem(message);
  }
  for (const entry of verify) {
    if (entry.ok) continue;
    const label = `${entry.requirementId}: ${entry.message ?? entry.status}`;
    if (verifyFailureBlocksGate(strict, entry.status === 'invalid', options.skipVerify ?? false))
      failures.push(label);
    else if (!options.skipVerify) warnings.push(label);
  }
  if (status === 'missing') {
    policyProblem(`${LOCK_FILE} is missing; run "specify lock" and commit it`);
  } else if (status === 'stale') {
    policyProblem(`${LOCK_FILE} does not match the specs; run "specify lock" and commit it`);
  } else if (status === 'invalid') {
    policyProblem(`${LOCK_FILE} at ${options.base ?? 'HEAD'} is not a readable lock`);
  }
  for (const weakening of weakenings) {
    if (weakening.covered) continue;
    policyProblem(
      `${weakening.requirementId}: ${weakening.kind} without an OpenSpec change proposal (${weakening.detail})`,
    );
  }
  const requirements = new Set(scan.requirementIds).size;
  if (
    requirements &&
    policy !== 'incremental' &&
    !results.length &&
    !scan.waivers.length &&
    !(pending.length - byTool.length)
  ) {
    failures.push('No Formal lines or waivers found under any OpenSpec requirement');
  }

  const ok = results.filter((result) => result.ok).length;
  return {
    valid: failures.length === 0,
    scope: !results.length && verify.length ? 'test-reports-only' : evidenceScope(results),
    root,
    policy,
    results,
    skippedChecks: pending.length - selected.length,
    cachedChecks,
    waivers: scan.waivers,
    findings,
    verify,
    evidence,
    lock: { status, weakenings },
    matrix: buildMatrix(scan.requirementIds, results, scan.waivers, verify),
    failures,
    warnings,
    totals: { requirements, checks: results.length, ok, notOk: results.length - ok },
  };
}

function buildMatrix(
  requirementIds: string[],
  results: FormalCheckResult[],
  waivers: FormalWaiver[],
  verify: VerifyResult[],
): MatrixRow[] {
  const mark = (ok: boolean): string => (ok ? '✓' : '✗');
  return [...new Set(requirementIds)].map((requirementId) => {
    const own = results.filter(
      (result) => result.requirementId === requirementId && !result.change,
    );
    const rust = own.filter(({ check }) => check?.tool === 'verus' && !check.mutation);
    const mutation = own.filter(({ check }) => check?.tool === 'verus' && check.mutation);
    const typescript = own.filter(({ check }) => check?.tool === 'lemmascript');
    const architecture = own.filter(({ check }) => check?.tool === 'ael');
    const holds = own.filter(
      ({ check }) =>
        check?.expect !== 'fails' &&
        check?.tool !== 'ael' &&
        check?.tool !== 'verus' &&
        check?.tool !== 'lemmascript',
    );
    const before = own.filter(({ check }) => check?.tool === 'quint' && check.expect === 'fails');
    const tests = verify.filter((entry) => entry.requirementId === requirementId);
    const summarize = (items: FormalCheckResult[], empty: string): string =>
      items.length
        ? `${items.filter((item) => item.ok).length}/${items.length} ${mark(items.every((item) => item.ok))}`
        : empty;
    const waiver = waivers.find((entry) => entry.requirementId === requirementId);
    return {
      requirementId,
      model: summarize(holds, waiver ? 'waived' : '-'),
      ...(typescript.length ? { typescript: summarize(typescript, '-') } : {}),
      ...(mutation.length ? { mutation: summarize(mutation, '-') } : {}),
      ...(rust.length ? { rust: summarize(rust, '-') } : {}),
      ...(architecture.length ? { architecture: summarize(architecture, '-') } : {}),
      before: summarize(before, '-'),
      test: tests.length
        ? `${tests.filter((entry) => entry.ok).length}/${tests.length} ${mark(tests.every((entry) => entry.ok))}`
        : '-',
    };
  });
}

/** Write `formal/specify.lock` from the current specs. */
export function writeLock(root: string): { file: string; requirements: number; changed: boolean } {
  const resolved = path.resolve(root);
  const text = serializeLock(buildLock(resolved, scanOpenSpec(resolved)));
  const file = path.join(resolved, LOCK_FILE);
  const changed = !fs.existsSync(file) || fs.readFileSync(file, 'utf8') !== text;
  if (changed) {
    fs.mkdirSync(path.dirname(file), { recursive: true });
    fs.writeFileSync(file, text);
  }
  return { file, requirements: Object.keys(parseLock(text).requirements).length, changed };
}

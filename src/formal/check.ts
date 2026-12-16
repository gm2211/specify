import fs from 'node:fs';
import path from 'node:path';
import { runAel } from './ael.js';
import { compareLean } from './comparator.js';
import { runLemmaScript } from './lemmascript.js';
import { runMutation, runVerus } from './verus.js';
import { verdictWasm } from './verdict.generated.js';
import { evidenceScope } from './types.js';
import { checkLean } from './lean.js';
import { scanOpenSpec, type FormalReference } from './openspec.js';
import { checkQuint, evidenceForQuint, scopeForQuint } from './quint.js';
import type {
  Expectation,
  FormalCheck,
  FormalCheckResult,
  FormalCheckSummary,
  FormalOutcome,
  FormalStatus,
} from './types.js';

export interface CheckFormalOptions {
  /** Project root: the directory containing `openspec/`. */
  root: string;
  quintBin?: string;
  leanBin?: string;
  lakeBin?: string;
  lemmascriptBin?: string;
  verusBin?: string;
  aelBin?: string;
  timeoutMs?: number;
  /** Run only links for this tool. */
  tool?: FormalCheck['tool'];
  /** Overlay this OpenSpec change's delta specs on the main specs. */
  change?: string;
}

const DEFAULT_TIMEOUT_MS = 60_000;

// The same executable Rust functions checked by Verus. Keep the ABI mapping explicit:
// 0 and 1 are the only matchable statuses. All other values fail closed.
const verdict = new WebAssembly.Instance(new WebAssembly.Module(Buffer.from(verdictWasm, 'base64')))
  .exports as {
  matches_expectation(status: number, expected: number): number;
  valid_run(total: number, passed: number): number;
};
const statusCode: Record<FormalStatus, number> = {
  holds: 0,
  fails: 1,
  error: 2,
  timeout: 3,
  unavailable: 4,
};

/** A check passes only when the observed status equals its expectation; errors never pass. */
export function matchesExpectation(status: FormalStatus, expect: Expectation): boolean {
  return verdict.matches_expectation(statusCode[status] ?? 2, statusCode[expect] ?? 2) === 1;
}

/** A run is valid only when at least one check ran and every check matched its expectation. */
export function isValidRun(oks: boolean[]): boolean {
  return verdict.valid_run(oks.length, oks.filter(Boolean).length) === 1;
}

export async function checkFormal(options: CheckFormalOptions): Promise<FormalCheckSummary> {
  const root = path.resolve(options.root);
  const scan = scanOpenSpec(root, options.change);
  const covered = new Set([
    ...scan.references.map((ref) => ref.requirementId),
    ...scan.waivers.map((waiver) => waiver.requirementId),
  ]);
  const results = await runReferences(scan.references, options);
  const ok = results.filter((result) => result.ok).length;
  return {
    valid: isValidRun(results.map((result) => result.ok)),
    scope: evidenceScope(results),
    root,
    results,
    unlinkedRequirementIds: scan.requirementIds.filter((id) => !covered.has(id)),
    waivers: scan.waivers,
    totals: { checks: results.length, ok, notOk: results.length - ok },
  };
}

/** Run the given links in order. Invalid lines become error results. */
export async function runReferences(
  references: FormalReference[],
  options: CheckFormalOptions,
): Promise<FormalCheckResult[]> {
  const root = path.resolve(options.root);
  const results: FormalCheckResult[] = [];
  for (const ref of references) {
    if (options.tool && ref.check && ref.check.tool !== options.tool) continue;
    if (!ref.check) {
      results.push({
        requirementId: ref.requirementId,
        source: ref.source,
        outcome: errorOutcome('proof', `Invalid Formal line: ${ref.error ?? 'unparsed'}`),
        ok: false,
      });
      continue;
    }
    const outcome = await runReference(ref.check, path.resolve(root, ref.check.file), options);
    results.push({
      requirementId: ref.requirementId,
      source: ref.source,
      check: ref.check,
      outcome,
      ok: matchesExpectation(outcome.status, ref.check.expect),
    });
  }
  return results;
}

function errorOutcome(evidence: FormalOutcome['evidence'], message: string): FormalOutcome {
  return {
    status: 'error',
    evidence,
    stdout: '',
    stderr: '',
    durationMs: 0,
    exitCode: null,
    message,
  };
}

async function runReference(
  check: FormalCheck,
  file: string,
  options: CheckFormalOptions,
): Promise<FormalOutcome> {
  const timeoutMs = options.timeoutMs ?? DEFAULT_TIMEOUT_MS;
  const cwd = path.resolve(options.root);
  if (check.tool === 'ael') return runAel(cwd, options.aelBin ?? 'ael', timeoutMs);
  if (check.tool === 'lemmascript')
    return runLemmaScript(cwd, check.file, options.lemmascriptBin ?? 'lsc', timeoutMs);
  if (check.tool === 'lean' && check.challenge)
    return compareLean(cwd, check, check.challenge, options.lakeBin ?? 'lake', timeoutMs);
  if (check.tool === 'verus' && check.mutation)
    return runMutation(cwd, check.file, check.mutation, options.verusBin ?? 'verus', timeoutMs);
  if (check.tool === 'verus')
    return runVerus(cwd, check.file, options.verusBin ?? 'verus', timeoutMs);
  let isFile = false;
  try {
    isFile = fs.statSync(file).isFile();
  } catch {
    // Missing and unreadable source files are reported as a structured check error.
  }
  if (!isFile) {
    return {
      ...errorOutcome(
        check.tool === 'quint' ? evidenceForQuint(check) : 'proof',
        `Formal source file not found: ${file}`,
      ),
      statement: check.property,
      ...(check.tool === 'quint' ? { scope: scopeForQuint(check) } : {}),
    };
  }

  if (check.tool === 'quint') {
    return checkQuint(check, file, { executable: options.quintBin ?? 'quint', cwd, timeoutMs });
  }
  return checkLean(check, file, { executable: options.leanBin ?? 'lean', cwd, timeoutMs });
}

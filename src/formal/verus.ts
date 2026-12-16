import { tmpdir } from 'node:os';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import { runProcess } from './process.js';
import type { FormalOutcome } from './types.js';

function verificationResults(stdout: string): Record<string, unknown> | undefined {
  try {
    const document = JSON.parse(stdout) as Record<string, unknown>;
    const results = document?.['verification-results'];
    if (results && typeof results === 'object' && !Array.isArray(results)) {
      return results as Record<string, unknown>;
    }
  } catch {
    // Missing or malformed verifier output cannot establish a successful check.
  }
  return undefined;
}

/** Verify one standalone Rust crate root using the caller's Verus installation. */
export async function runVerus(
  root: string,
  file: string,
  bin: string,
  timeoutMs: number,
): Promise<FormalOutcome> {
  const sourceFile = resolve(root, file);
  const pending = {
    evidence: 'rust-verification',
    stdout: '',
    stderr: '',
    durationMs: 0,
    exitCode: null,
  } as const;
  let source: string;
  try {
    source = await readFile(sourceFile, 'utf8');
  } catch {
    return { ...pending, status: 'error', message: `Could not read Verus source: ${file}` };
  }

  // This catches common explicit exclusions in the linked source. It is not an audit of
  // the expanded Rust program or of the trusted Verus toolchain and libraries.
  const uncommented = source.replaceAll(/\/\*[^]*?\*\/|\/\/[^\r\n]*/g, ' ');
  const bypass = /\b(?:verifier|verus)\s*::\s*(?:r#)?(?:external\w*|trusted|internal)\b/u.exec(
    uncommented,
  );
  if (bypass) {
    return { ...pending, status: 'error', message: `Verus source declares ${bypass[0]}` };
  }

  const result = await runProcess(
    bin,
    [sourceFile, '--crate-type=lib', '--no-cheating', '--output-json'],
    { cwd: root, timeoutMs },
  );
  const common = {
    evidence: 'rust-verification',
    stdout: result.stdout,
    stderr: result.stderr,
    durationMs: result.durationMs,
    exitCode: result.exitCode,
  } as const;
  if (result.unavailable) {
    return { ...common, status: 'unavailable', message: result.message ?? 'Verus is unavailable' };
  }
  if (result.outputLimit) {
    return { ...common, status: 'error', message: 'Verus output exceeded the 1 MiB limit' };
  }
  if (result.timedOut) {
    return { ...common, status: 'timeout', message: result.message ?? 'Verus check timed out' };
  }

  const summary = verificationResults(result.stdout);
  const verified = summary?.['verified'];
  const errors = summary?.['errors'];
  if (
    result.exitCode !== null &&
    summary?.['is-verifying-entire-crate'] === true &&
    summary['encountered-vir-error'] === false &&
    typeof verified === 'number' &&
    Number.isSafeInteger(verified) &&
    verified >= 0 &&
    typeof errors === 'number' &&
    Number.isSafeInteger(errors) &&
    errors >= 0
  ) {
    if (
      result.exitCode === 0 &&
      summary['success'] === true &&
      summary['encountered-error'] === false &&
      errors === 0
    ) {
      return verified > 0
        ? { ...common, status: 'holds' }
        : { ...common, status: 'error', message: 'Verus verified no functions' };
    }
    if (
      result.exitCode !== 0 &&
      summary['success'] === false &&
      summary['encountered-error'] === true &&
      errors > 0
    ) {
      return {
        ...common,
        status: 'fails',
        message: 'Verus reported failed verification conditions',
      };
    }
  }
  return {
    ...common,
    status: 'error',
    message: result.message ?? 'Verus did not report a valid whole-crate verification result',
  };
}

/** Verify the baseline and the single-site mutant from the same standalone source snapshot. */
export async function runMutation(
  root: string,
  file: string,
  recipe: string,
  bin: string,
  timeoutMs: number,
): Promise<FormalOutcome> {
  const started = performance.now();
  const pending = {
    evidence: 'mutation',
    stdout: '',
    stderr: '',
    durationMs: 0,
    exitCode: null,
  } as const;
  const dir = await mkdtemp(resolve(tmpdir(), 'specify-mutant-'));
  try {
    const source = await readFile(resolve(root, file), 'utf8');
    const { from, to } = JSON.parse(await readFile(resolve(root, recipe), 'utf8')) as {
      from: unknown;
      to: unknown;
    };
    if (
      typeof from !== 'string' ||
      !from ||
      typeof to !== 'string' ||
      from === to ||
      source.indexOf(from) < 0 ||
      source.indexOf(from) !== source.lastIndexOf(from)
    ) {
      return {
        ...pending,
        status: 'error',
        message: 'Mutation must change exactly one occurrence',
      };
    }
    const path = resolve(dir, 'subject.rs');
    await writeFile(path, source);
    const baseline = await runVerus(root, path, bin, timeoutMs);
    if (baseline.status !== 'holds')
      return {
        ...baseline,
        evidence: 'mutation',
        status: baseline.status === 'fails' ? 'error' : baseline.status,
        message: 'Original did not verify: ' + (baseline.message ?? baseline.status),
      };
    await writeFile(
      path,
      source.replace(from, () => to),
    );
    const remaining = timeoutMs - (performance.now() - started);
    if (remaining <= 0)
      return { ...pending, status: 'timeout', message: 'Mutation check timed out' };
    const mutant = await runVerus(root, path, bin, remaining);
    return {
      ...mutant,
      evidence: 'mutation',
      durationMs: performance.now() - started,
      message: mutant.status === 'holds' ? 'Verus accepted the mutant' : mutant.message,
    };
  } catch (error) {
    return { ...pending, status: 'error', message: 'Invalid mutation input: ' + String(error) };
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
}

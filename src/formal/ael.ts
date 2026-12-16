import { lstat } from 'node:fs/promises';
import { join } from 'node:path';
import { runProcess } from './process.js';
import type { FormalOutcome } from './types.js';

interface AelDiagnostic {
  severity: 'info' | 'warning' | 'error';
  rule: string;
  message: string;
}

interface AelReport {
  status?: string;
  strict?: boolean;
  entities?: number;
  phases?: Record<string, string>;
  diagnostics?: unknown;
}

function isDiagnostic(value: unknown): value is AelDiagnostic {
  const diagnostic = value as Partial<AelDiagnostic> | null;
  return (
    (diagnostic?.severity === 'info' ||
      diagnostic?.severity === 'warning' ||
      diagnostic?.severity === 'error') &&
    typeof diagnostic.rule === 'string' &&
    diagnostic.rule.length > 0 &&
    typeof diagnostic.message === 'string' &&
    diagnostic.message.length > 0
  );
}

function readReport(
  stdout: string,
  exitCode: number | null,
): Pick<FormalOutcome, 'status' | 'message'> {
  const report = JSON.parse(stdout) as AelReport | null;
  const diagnostics: unknown = report?.diagnostics;
  if (
    report?.status !== 'evaluated' ||
    report.strict !== true ||
    !Array.isArray(diagnostics) ||
    !diagnostics.every(isDiagnostic)
  ) {
    return { status: 'error', message: 'AEL did not emit a strict, evaluated check report.' };
  }

  const failure = diagnostics.find(({ severity }) => severity !== 'info');
  const complete =
    typeof report.entities === 'number' &&
    Number.isSafeInteger(report.entities) &&
    report.entities > 0 &&
    ['spec_compile', 'static_graph', 'code_boundaries', 'drift_and_pins'].every(
      (phase) => report.phases?.[phase] === 'ran',
    );
  if (exitCode === 1 && failure) {
    return {
      status: complete ? 'fails' : 'error',
      message: `${failure.rule} – ${failure.message}`,
    };
  }
  if (exitCode !== 0 || failure) {
    return { status: 'error', message: 'AEL did not complete a successful strict check.' };
  }
  if (!complete) {
    return { status: 'error', message: 'AEL did not evaluate a nonempty model against source.' };
  }
  return { status: 'holds', message: 'AEL accepted the declared static architecture checks.' };
}

export async function runAel(root: string, bin: string, timeoutMs: number): Promise<FormalOutcome> {
  const started = Date.now();
  const outcome: FormalOutcome = {
    status: 'error',
    evidence: 'architecture',
    stdout: '',
    stderr: '',
    durationMs: 0,
    exitCode: null,
  };
  try {
    const directory = join(root, '.ael');
    const manifest = await lstat(join(directory, 'kcl.mod')).catch(() => undefined);
    const directoryInfo = await lstat(directory).catch(() => undefined);
    if (!directoryInfo?.isDirectory() || !manifest?.isFile() || manifest.size === 0) {
      outcome.message = 'AEL requires a nonempty .ael/kcl.mod in the project root.';
      return outcome;
    }

    // Validate the working tree. Specify's lock and gate review changes to the linked model.
    const result = await runProcess(
      bin,
      ['check', '--root', '.', '--no-daemon', '--strict', '--json', '--allow-spec-edit'],
      { cwd: root, timeoutMs },
    );
    outcome.stdout = result.stdout;
    outcome.stderr = result.stderr;
    outcome.exitCode = result.exitCode;
    if (result.unavailable) {
      outcome.status = 'unavailable';
      outcome.message = 'AEL executable is unavailable.';
    } else if (result.timedOut) {
      outcome.status = 'timeout';
      outcome.message = 'AEL check exceeded its time limit.';
    } else if (result.outputLimit) {
      outcome.message = 'AEL output exceeded the capture limit.';
    } else {
      Object.assign(outcome, readReport(result.stdout, result.exitCode));
    }
    return outcome;
  } catch (error) {
    outcome.message =
      error instanceof SyntaxError ? 'AEL did not emit a valid JSON check report.' : String(error);
    return outcome;
  } finally {
    outcome.durationMs = Date.now() - started;
  }
}

import { mkdtemp, readFile, realpath, rm, stat, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { basename, isAbsolute, join, relative, resolve, sep } from 'node:path';
import { performance } from 'node:perf_hooks';
import { runProcess } from './process.js';
import type { FormalOutcome, ProcessResult } from './types.js';

interface Declaration {
  ensures?: unknown;
}

interface TypedInfo {
  schema?: number;
  file?: string;
  options?: { 'unread-annotations'?: string };
  functions?: Declaration[];
  classes?: unknown[];
  externs?: unknown[];
  dafny?: { axioms?: unknown[]; unprobedAxioms?: unknown[] };
}

type Decision = Pick<FormalOutcome, 'status' | 'message'>;

// A conservative syntax guard. Recognize class heads with optional names, type
// parameters and comment trivia without flagging ordinary mentions of "class".
function hasClassHead(input: string): boolean {
  // TypeScript rejects escapes in keywords (TS1260), but lsc can recover a
  // class and silently skip its methods. Decode escaped letters for this guard
  // only. Leave comments, delimiters and the verifier input unchanged.
  const source = input.replace(
    /\\u(?:([\da-fA-F]{4})|\{([\da-fA-F]+)\})/gu,
    (escape: string, fixed: string | undefined, braced: string) => {
      const code = Number.parseInt(fixed ?? braced, 16);
      return code >= 97 && code <= 122 ? String.fromCharCode(code) : escape;
    },
  );
  const trivia = /\s+|\/\*[\s\S]*?\*\/|\/\/[^\r\n\u2028\u2029]*/uy;
  const name = /[\p{ID_Continue}$\u200C\u200D]+|\\u(?:[\dA-Fa-f]{4}|\{[\dA-Fa-f]+\})/uy;
  const body = /[<{]|(?:extends|implements)\b/uy;
  const endOf = (offset: number, token: RegExp) => {
    token.lastIndex = offset;
    while (token.test(source)) offset = token.lastIndex;
    return offset;
  };

  for (const { index } of source.matchAll(/\bclass\b/gu)) {
    const start = endOf(index + 'class'.length, trivia);
    body.lastIndex = start;
    if (body.test(source)) return true;

    const end = endOf(start, name);
    if (end === start) continue;
    body.lastIndex = endOf(end, trivia);
    if (body.test(source)) return true;
  }
  return false;
}

function isWithin(root: string, file: string): boolean {
  const rel = relative(root, file);
  return !!rel && !isAbsolute(rel) && rel !== '..' && !rel.startsWith(`..${sep}`);
}

function processProblem(result: ProcessResult): Decision | undefined {
  if (result.unavailable)
    return { status: 'unavailable', message: 'LemmaScript lsc is unavailable' };
  if (result.timedOut) return { status: 'timeout', message: 'LemmaScript check timed out' };
  if (result.outputLimit)
    return { status: 'error', message: 'LemmaScript output exceeded the 1 MiB limit' };
  if (result.exitCode === null) {
    return { status: 'error', message: result.message ?? 'LemmaScript exited without a result' };
  }
  return undefined;
}

function inspectContracts(stdout: string, source: string): Decision | undefined {
  let info: TypedInfo | null;
  try {
    info = JSON.parse(stdout) as TypedInfo | null;
  } catch {
    info = null;
  }
  if (
    info?.schema !== 1 ||
    info.file !== source ||
    info.options?.['unread-annotations'] !== 'error' ||
    !Array.isArray(info.functions) ||
    !Array.isArray(info.classes) ||
    !Array.isArray(info.externs) ||
    !Array.isArray(info.dafny?.axioms) ||
    !Array.isArray(info.dafny?.unprobedAxioms)
  ) {
    return { status: 'error', message: 'LemmaScript did not report strict typed Dafny metadata' };
  }
  if (info.externs.length || info.dafny.axioms.length || info.dafny.unprobedAxioms.length) {
    return {
      status: 'error',
      message: 'LemmaScript reported external declarations or Dafny axioms',
    };
  }
  if (info.classes.length) {
    return { status: 'error', message: 'LemmaScript requires a standalone function module' };
  }
  if (!info.functions.some((entry) => Array.isArray(entry?.ensures) && entry.ensures.length)) {
    return { status: 'error', message: 'LemmaScript selected no declaration with a postcondition' };
  }
  return undefined;
}

interface DafnyEvent {
  type?: string;
  value?: unknown;
}

function readDafnyEvents(stdout: string): DafnyEvent[] {
  const events: DafnyEvent[] = [];
  for (const line of stdout.split(/\r?\n/u)) {
    if (!line.startsWith('{')) continue;
    try {
      events.push(JSON.parse(line) as DafnyEvent);
    } catch {
      return [];
    }
  }
  return events;
}

function verificationDecision(result: ProcessResult): Decision {
  if (result.exitCode === 1 && /^ERROR: `dafny` not found on PATH\b/mu.test(result.stderr)) {
    return { status: 'unavailable', message: 'Dafny is unavailable on PATH' };
  }
  const events = readDafnyEvents(result.stdout);
  const summaries = events.filter((event) => event.type === 'status');
  const value = summaries[0]?.value;
  const summary =
    summaries.length === 1 && typeof value === 'string'
      ? /^Dafny program verifier finished with (\d+) verified, (\d+) errors?$/u.exec(value.trim())
      : null;
  if (summary) {
    const verified = Number(summary[1]);
    const errors = Number(summary[2]);
    const diagnostics = events
      .filter((event) => event.type === 'diagnostic')
      .map((event) => event.value as { severity?: number; source?: string } | null);
    if (result.exitCode === 0 && errors === 0 && diagnostics.length === 0) {
      return verified > 0 && Number.isSafeInteger(verified)
        ? { status: 'holds' }
        : { status: 'error', message: 'Dafny verified no declarations' };
    }
    if (
      result.exitCode === 1 &&
      errors > 0 &&
      Number.isSafeInteger(errors) &&
      diagnostics.some((entry) => entry?.severity === 1 && entry.source === 'Verifier')
    ) {
      return { status: 'fails', message: 'Dafny reported failed verification conditions' };
    }
  }
  return {
    status: 'error',
    message: 'LemmaScript did not report a valid Dafny verification result',
  };
}

/** Verify the contracts in one standalone TypeScript source using LemmaScript and Dafny. */
export async function runLemmaScript(
  root: string,
  file: string,
  bin: string,
  timeoutMs: number,
): Promise<FormalOutcome> {
  const started = performance.now();
  let scratch: string | undefined;
  let result: ProcessResult | undefined;
  const outcome = (decision: Decision): FormalOutcome => ({
    ...decision,
    evidence: 'typescript-verification',
    stdout: result?.stdout ?? '',
    stderr: result?.stderr ?? '',
    durationMs: Math.round(performance.now() - started),
    exitCode: result?.exitCode ?? null,
  });
  const requested = resolve(root, file);
  if (isAbsolute(file) || !file.endsWith('.ts') || !isWithin(resolve(root), requested)) {
    return outcome({
      status: 'error',
      message: 'LemmaScript requires a project-relative .ts file',
    });
  }

  try {
    const sourcePath = await realpath(requested);
    const sourceInfo = await stat(sourcePath);
    if (!isWithin(await realpath(root), sourcePath) || !sourceInfo.isFile()) {
      return outcome({
        status: 'error',
        message: 'LemmaScript requires a file inside the project',
      });
    }
    const source = await readFile(sourcePath, 'utf8');
    // These directives can replace or omit executable behavior or enter unchecked assumptions.
    const bypass = /\/\/@\s+(assume|extern|skip|havoc|autohavoc|type|declare-type)\b/u.exec(source);
    if (bypass) {
      return outcome({ status: 'error', message: `LemmaScript source declares ${bypass[0]}` });
    }

    // lsc treats clauses on unselected declarations as read, even in strict mode.
    // A verify directive opts into selective checking and classes are skipped by default.
    if (/\/\/@\s+verify\b/u.test(source)) {
      return outcome({
        status: 'error',
        message: 'LemmaScript does not allow selective //@ verify',
      });
    }
    if (hasClassHead(source)) {
      return outcome({ status: 'error', message: 'LemmaScript does not check class declarations' });
    }

    // lsc writes proof artifacts beside the source and may reuse existing .dfy additions.
    // Verify a fresh snapshot with a strict config so none of those files participate.
    scratch = await mkdtemp(join(tmpdir(), 'specify-lemmascript-'));
    const snapshot = join(scratch, basename(file));
    const config = join(scratch, 'lemmascript.json');
    await Promise.all([
      writeFile(snapshot, source),
      writeFile(config, JSON.stringify({ 'run-log': false, 'unread-annotations': 'error' })),
      writeFile(join(scratch, 'tsconfig.json'), '{"compilerOptions":{"noResolve":true}}'),
    ]);
    const executable = /[/\\]/u.test(bin) ? resolve(root, bin) : bin;
    const run = (args: string[]) =>
      runProcess(executable, [...args, `--config=${config}`, snapshot], {
        cwd: scratch!,
        timeoutMs: Math.max(1, timeoutMs - (performance.now() - started)),
        env: { LSC_RUN_LOG: 'false' },
      });

    result = await run(['info', '--typed', '--axioms']);
    const inspection =
      processProblem(result) ??
      (result.exitCode === 0
        ? inspectContracts(result.stdout, snapshot)
        : { status: 'error' as const, message: 'LemmaScript could not inspect the linked source' });
    if (inspection) return outcome(inspection);
    if (performance.now() - started >= timeoutMs) {
      return outcome({ status: 'timeout', message: 'LemmaScript check timed out' });
    }

    result = await run(['check', '--backend=dafny', '--extra-flags=--json-output']);
    return outcome(processProblem(result) ?? verificationDecision(result));
  } catch (error) {
    return outcome({
      status: 'error',
      message: `Could not check LemmaScript source ${file}: ${String(error)}`,
    });
  } finally {
    if (scratch) await rm(scratch, { recursive: true, force: true });
  }
}

import { randomUUID } from 'node:crypto';
import { copyFile, mkdtemp, readFile, rm, stat, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { runProcess } from './process.js';
import type { LeanFormalCheck, FormalOutcome } from './types.js';

// These inputs are standalone modules. Do not import a candidate's Lake configuration,
// manifest, cached oleans or comparator settings into the comparison.
export async function compareLean(
  root: string,
  check: LeanFormalCheck,
  challenge: string,
  lake: string,
  timeoutMs: number,
): Promise<FormalOutcome> {
  const trusted = process.env.SPECIFY_TRUSTED_LOCAL_LEAN === '1' && !process.env.CI;
  const pending = {
    evidence: 'lean-comparison',
    statement: check.property,
    sandboxed: !trusted,
    stdout: '',
    stderr: '',
    durationMs: 0,
    exitCode: null,
  } as const;
  const dir = await mkdtemp(join(tmpdir(), 'specify-comparator-'));
  try {
    const approved = resolve(root, challenge),
      solution = resolve(root, check.file);
    const a = await stat(approved),
      b = await stat(solution);
    if (!a.isFile() || !b.isFile() || (a.dev === b.dev && a.ino === b.ino)) {
      return {
        ...pending,
        status: 'error',
        message: 'Comparator requires two distinct Lean files',
      };
    }
    // Let Elan find a project-local version even without a global default.
    await copyFile(join(root, 'lean-toolchain'), join(dir, 'lean-toolchain')).catch(
      (error: NodeJS.ErrnoException) => {
        if (error.code !== 'ENOENT') throw error;
      },
    );
    // Fixed module names would let an otherwise empty solution resolve an
    // accidental "import Challenge" against the approved proof in this project.
    const suffix = randomUUID().replaceAll('-', '');
    const challengeModule = 'Challenge' + suffix;
    const solutionModule = 'Solution' + suffix;
    await writeFile(join(dir, challengeModule + '.lean'), await readFile(approved));
    await writeFile(join(dir, solutionModule + '.lean'), await readFile(solution));
    await writeFile(
      join(dir, 'lakefile.toml'),
      [
        'name = "specify"',
        ...[challengeModule, solutionModule].flatMap((name) => [
          '[[lean_lib]]',
          'name = ' + JSON.stringify(name),
        ]),
        '',
      ].join('\n'),
    );
    await writeFile(
      join(dir, 'lake-manifest.json'),
      JSON.stringify({
        version: '1.3.0',
        packagesDir: '.lake/packages',
        packages: [],
        name: 'specify',
        lakeDir: '.lake',
        fixedToolchain: false,
      }),
    );
    await writeFile(
      join(dir, 'comparator.json'),
      JSON.stringify({
        challenge_module: challengeModule,
        solution_module: solutionModule,
        theorem_names: check.witness ? [check.property, check.witness] : [check.property],
        permitted_axioms: ['propext', 'Classical.choice', 'Quot.sound'],
      }),
    );
    const executable = /[/\\]/u.test(lake) ? resolve(root, lake) : lake;
    const result = await runProcess(
      executable,
      ['comparator', ...(trusted ? ['--inadvisably-no-sandbox'] : [])],
      { cwd: dir, timeoutMs },
    );
    const common = {
      ...pending,
      stdout: result.stdout,
      stderr: result.stderr,
      exitCode: result.exitCode,
      durationMs: result.durationMs,
    };
    if (result.unavailable)
      return { ...common, status: 'unavailable', message: 'Lake Comparator unavailable' };
    if (result.timedOut)
      return { ...common, status: 'timeout', message: 'Lean comparison timed out' };
    if (result.outputLimit)
      return { ...common, status: 'error', message: 'Lean comparison exceeded output limit' };
    if (result.exitCode === 0 && /^Your solution is okay!$/m.test(result.stdout))
      return { ...common, status: 'holds' };
    if (!trusted && /needs Linux namespaces|needs .bwrap. to sandbox/.test(result.stderr))
      return {
        ...common,
        status: 'unavailable',
        message:
          'Lake Comparator requires bubblewrap on Linux. See docs/formal.md for trusted local runs.',
      };
    const diagnostic = result.stderr.trim().split('\n').at(-1);
    return {
      ...common,
      status: 'error',
      message: 'Lean comparison failed: ' + (diagnostic || 'no acceptance from Lake Comparator'),
    };
  } catch (error) {
    return { ...pending, status: 'error', message: String(error) };
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
}

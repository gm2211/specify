import { spawnSync } from 'node:child_process';
import * as fs from 'node:fs';
import * as path from 'node:path';
import { version } from '../../version.js';
import { CONFIG_FILE, loadConfig } from '../../formal/config.js';
import { DEFAULT_TOOLS, planInstallation, projectFile } from '../../init/installation.js';
import { writeOutput } from '../output.js';
import { ExitCode } from '../exit-codes.js';
import type { CliContext } from '../types.js';

/** OpenSpec version used when `openspec` is not on PATH. */
export const OPENSPEC_PACKAGE = '@fission-ai/openspec@1.16.0';

export interface InitOptions {
  root?: string;
  agents?: string;
  ci?: boolean;
  tools?: string;
  openspecBin?: string;
  skipOpenspec?: boolean;
}

export interface Adoption {
  policy: string;
  testReports?: string[];
  afterInit?: (root: string) => unknown;
}

function checkPaths(root: string) {
  const config = projectFile(root, CONFIG_FILE);
  loadConfig(root);
  const readme = projectFile(root, 'formal/README.md');
  projectFile(root, 'openspec/config.yaml');
  return { config, readme };
}

export function init(options: InitOptions, ctx: CliContext, adoption?: Adoption): number {
  const root = path.resolve(options.root ?? '.');
  if (!fs.existsSync(root) || !fs.statSync(root).isDirectory()) {
    throw new Error(`Project root is not a directory: ${root}`);
  }

  let { config, readme } = checkPaths(root);
  let plan = planInstallation(root, version, options);
  const hadSpecs = fs.existsSync(path.join(root, 'openspec'));
  let openspec: 'initialized' | 'existing' | 'skipped' = 'skipped';
  if (!options.skipOpenspec) {
    if (hadSpecs) {
      openspec = 'existing';
    } else {
      const failure = runOpenspecInit(root, { ...options, tools: plan.tools.join(',') });
      if (failure) {
        process.stderr.write(`${failure}\n`);
        return ExitCode.SETUP_FAILED;
      }
      openspec = 'initialized';
      // OpenSpec can itself install agent files. Re-read before applying our changes.
      ({ config, readme } = checkPaths(root));
      plan = planInstallation(root, version, options);
    }
  }

  const formalDir = path.join(root, 'formal');
  fs.mkdirSync(formalDir, { recursive: true });
  if (!fs.existsSync(readme))
    fs.writeFileSync(
      readme,
      `# Formal models\n\nRun \`${plan.command} guide\` from the project root for current usage.\n`,
      { flag: 'wx' },
    );
  if (!fs.existsSync(config)) {
    const policy = adoption?.policy ?? (hadSpecs ? 'warn' : 'strict');
    const testReports = adoption?.testReports ?? [];
    fs.writeFileSync(
      config,
      `${JSON.stringify({ schemaVersion: 1, policy, testReports }, null, 2)}\n`,
      {
        flag: 'wx',
      },
    );
  }
  plan.apply();
  const result = adoption?.afterInit?.(root);
  writeOutput(
    {
      root,
      openspec,
      formal: formalDir,
      config,
      ...plan,
      skill: plan.skills[0],
      initialized: true,
      adoption: result,
    },
    ctx,
  );
  return ExitCode.SUCCESS;
}

interface UpgradeOptions {
  root?: string;
  dryRun?: boolean;
  allowBreaking?: boolean;
}

function inspect(options: UpgradeOptions, ctx: CliContext, upgrading: boolean): number {
  const root = path.resolve(options.root ?? '.');
  try {
    const config = projectFile(root, CONFIG_FILE);
    if (!fs.existsSync(config)) throw new Error(`Missing ${CONFIG_FILE}. Run init first.`);
    loadConfig(root);
    const plan = planInstallation(root, version, options);
    const apply = upgrading && !options.dryRun;
    if (apply) plan.apply();
    const ok = upgrading || (plan.findings.length === 0 && plan.changes.length === 0);
    const next = [];
    if (plan.findings.length) next.push('Review version pins in project-owned workflows.');
    if (!upgrading && plan.changes.length)
      next.push('Review installation drift with upgrade --dry-run.');
    if (!apply && plan.localSetup.length) next.push('Run init to install the local pre-push hook.');
    writeOutput(
      {
        root,
        ...plan,
        ok,
        applied: apply,
        ...(!apply && plan.localSetup.length
          ? { hooks: { ...plan.hooks, prePush: 'missing' } }
          : {}),
        ...(next.length ? { next: next.join(' ') } : {}),
      },
      ctx,
    );
    return ok ? ExitCode.SUCCESS : ExitCode.CHECKS_NOT_AS_EXPECTED;
  } catch (error) {
    writeOutput({ root, ok: false, findings: [(error as Error).message] }, ctx);
    return upgrading ? ExitCode.SETUP_FAILED : ExitCode.CHECKS_NOT_AS_EXPECTED;
  }
}

export function doctor(options: { root?: string }, ctx: CliContext): number {
  return inspect(options, ctx, false);
}

export function upgrade(options: UpgradeOptions, ctx: CliContext): number {
  return inspect(options, ctx, true);
}

/** Returns an error message, or undefined on success. OpenSpec output goes to stderr. */
function runOpenspecInit(root: string, options: InitOptions): string | undefined {
  const args = ['init', '--tools', options.tools ?? DEFAULT_TOOLS, '.'];
  const stdio: ['ignore', number, number] = ['ignore', 2, 2];
  const candidates: Array<[string, string[]]> = options.openspecBin
    ? [[options.openspecBin, args]]
    : [
        ['openspec', args],
        ['npx', ['--yes', OPENSPEC_PACKAGE, ...args]],
      ];
  for (const [executable, argv] of candidates) {
    const result = spawnSync(executable, argv, { cwd: root, stdio });
    if ((result.error as NodeJS.ErrnoException | undefined)?.code === 'ENOENT') continue;
    if (result.error) return `openspec init failed: ${result.error.message}`;
    if (result.status !== 0) return `openspec init exited with status ${result.status}`;
    return undefined;
  }
  return 'OpenSpec is not installed and npx is unavailable; install @fission-ai/openspec or pass --skip-openspec';
}

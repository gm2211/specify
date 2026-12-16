import { spawnSync } from 'node:child_process';

export function advisoryGit(
  root: string,
  args: string[],
  overrides: string[] = [],
): string | undefined {
  const result = spawnSync(
    'git',
    ['--no-optional-locks', '-c', 'core.fsmonitor=false', ...overrides, '-C', root, ...args],
    {
      encoding: 'utf8',
      stdio: ['ignore', 'pipe', 'ignore'],
      env: { ...process.env, GIT_NO_LAZY_FETCH: '1', GIT_TERMINAL_PROMPT: '0' },
      maxBuffer: 16 * 1024 * 1024,
      timeout: 10_000,
    },
  );
  return result.status === 0 ? result.stdout : undefined;
}

/** Enumerate NUL-separated changed paths without configured filter, diff or submodule helpers. */
export function gitPathDiff(
  root: string,
  revisions: string[],
  workingTree: boolean,
): string | undefined {
  const overrides: string[] = [];
  if (workingTree) {
    // A name-only working-tree diff can still clean file contents to compare them with the index.
    const config = advisoryGit(root, ['config', '--null', '--name-only', '--list']);
    if (config === undefined) return undefined;
    const keys = [...new Set(config.split('\0'))].filter((key) => {
      const setting = key.split('.').at(-1);
      return key.startsWith('filter.') && ['clean', 'process', 'required'].includes(setting ?? '');
    });
    if (keys.length > 128 || keys.some((key) => key.includes('='))) return undefined;
    for (const key of keys)
      overrides.push('-c', `${key}=${key.endsWith('.required') ? 'false' : ''}`);
  }
  return advisoryGit(
    root,
    [
      'diff',
      '--no-ext-diff',
      '--no-textconv',
      '--ignore-submodules=all',
      '--no-renames',
      '--name-only',
      '-z',
      '--relative',
      ...revisions,
      '--',
      '.',
    ],
    overrides,
  );
}

const git = advisoryGit;

function lines(output: string | undefined): string[] {
  return (output ?? '').split('\0').filter(Boolean);
}

/**
 * Files that differ from `base` (default HEAD), plus untracked files, as paths relative to the
 * root. `undefined` when the root is not in a git work tree.
 */
export function changedFiles(root: string, base?: string): Set<string> | undefined {
  const ref = revision(root, base);
  if (base !== undefined && !ref) throw new Error(`Unknown git base: ${base}`);
  if (git(root, ['rev-parse', '--is-inside-work-tree'])?.trim() !== 'true') return undefined;
  if (!ref) return new Set(workingFiles(root));
  const tracked = gitPathDiff(root, [ref], true);
  const extra = git(root, ['ls-files', '-z', '--others', '--exclude-standard', '--', '.']);
  if (tracked === undefined || extra === undefined) throw new Error('Cannot enumerate Git changes');
  return new Set([...lines(tracked), ...lines(extra)]);
}

/** Contents of a root-relative file at a git ref, or `undefined` when it does not exist there. */
export function fileAtRef(root: string, ref: string, file: string): string | undefined {
  const name = `${ref}:./${file}`;
  const content = git(root, ['show', name]);
  if (content === undefined && git(root, ['cat-file', '-e', name]) !== undefined)
    throw new Error(`Cannot read ${file} at ${ref}`);
  return content;
}

export function revision(root: string, ref = 'HEAD'): string | undefined {
  if (!/^[\w./@^~][\w./@^~-]*$/.test(ref)) return undefined;
  return git(root, ['rev-parse', '--verify', `${ref}^{commit}`])?.trim();
}

export function workingFiles(root: string): string[] | undefined {
  if (git(root, ['rev-parse', '--is-inside-work-tree'])?.trim() !== 'true') return;
  const output = git(root, [
    'ls-files',
    '-z',
    '--cached',
    '--others',
    '--exclude-standard',
    '--',
    '.',
  ]);
  if (output === undefined) throw new Error('Could not enumerate project files');
  return [...new Set(lines(output))].sort();
}

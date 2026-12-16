import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

/** Keep the declared spelling in the lock but match both the link and its target in Git. */
export function gitPaths(root: string, file: string): string[] {
  const absolute = path.resolve(root, file);
  const relative = (base: string, target: string) =>
    path.relative(base, target).split(path.sep).join('/');
  const declared = relative(root, absolute);
  try {
    const target = relative(fs.realpathSync(root), fs.realpathSync(absolute));
    if (
      target !== declared &&
      target !== '..' &&
      !target.startsWith('../') &&
      !path.isAbsolute(target)
    )
      return [declared, target];
  } catch {
    // Deletions still match the declared name.
  }
  return [declared];
}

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

function lines(output: string | undefined): string[] {
  return (output ?? '').split('\0').filter(Boolean);
}

/**
 * Files that differ from `base` (default HEAD), plus untracked files, as paths relative to the
 * root. `undefined` when the root is not in a git work tree.
 */
export function changedFiles(root: string, base?: string): Set<string> | undefined {
  const ref = base ?? 'HEAD';
  const sha = advisoryGit(root, [
    'rev-parse',
    '--verify',
    '--end-of-options',
    ref + '^{commit}',
  ])?.trim();
  if (!sha) {
    if (base) throw new Error('Cannot resolve Git base ' + base);
    return undefined;
  }
  const diff = gitPathDiff(root, [sha], true);
  const untracked = advisoryGit(root, [
    'ls-files',
    '--others',
    '--exclude-standard',
    '-z',
    '--',
    '.',
  ]);
  if (diff === undefined || untracked === undefined)
    throw new Error('Cannot enumerate changed files');
  const files = new Set([...lines(diff), ...lines(untracked)]);
  // A proposal left in a stale checkout may have been archived upstream.
  // Only a change on this branch can authorize a new obligation.
  if (base && [...files].some((file) => file.startsWith('openspec/changes/'))) {
    const fork = advisoryGit(root, ['merge-base', sha, 'HEAD'])?.trim();
    if (!fork) throw new Error('Cannot resolve common ancestor with ' + base);
    if (fork !== sha) {
      const own = gitPathDiff(root, [fork], true);
      if (own === undefined) throw new Error('Cannot compare proposal changes');
      const authored = new Set([...lines(own), ...lines(untracked)]);
      for (const file of files)
        if (file.startsWith('openspec/changes/') && !authored.has(file)) files.delete(file);
    }
  }
  return files;
}

/** Contents of a root-relative file at a git ref, or `undefined` when it does not exist there. */
export function fileAtRef(root: string, ref: string, file: string): string | undefined {
  const sha = advisoryGit(root, [
    'rev-parse',
    '--verify',
    '--end-of-options',
    ref + '^{commit}',
  ])?.trim();
  if (!sha) throw new Error('Cannot resolve Git base ' + ref);
  const entry = advisoryGit(root, ['ls-tree', '--name-only', sha, '--', file]);
  if (entry === undefined) throw new Error('Cannot inspect ' + file + ' at ' + ref);
  if (!entry) return;
  const content = advisoryGit(root, ['show', `${sha}:./${file}`]);
  if (content === undefined) throw new Error('Cannot read ' + file + ' at ' + ref);
  return content;
}

export function revision(root: string, ref = 'HEAD'): string | undefined {
  if (!/^[\w./@^~][\w./@^~-]*$/.test(ref)) return undefined;
  return advisoryGit(root, ['rev-parse', '--verify', `${ref}^{commit}`])?.trim();
}

export function workingFiles(root: string): string[] | undefined {
  if (advisoryGit(root, ['rev-parse', '--is-inside-work-tree'])?.trim() !== 'true') return;
  const output = advisoryGit(root, [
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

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

function git(root: string, args: string[]): string | undefined {
  const result = spawnSync('git', ['-C', root, ...args], {
    encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'ignore'],
    maxBuffer: 16 * 1024 * 1024,
  });
  return result.status === 0 ? result.stdout : undefined;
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
  const sha = git(root, ['rev-parse', '--verify', '--end-of-options', ref + '^{commit}'])?.trim();
  if (!sha) {
    if (base) throw new Error('Cannot resolve Git base ' + base);
    return undefined;
  }
  const diff = git(root, [
    'diff',
    '--name-only',
    '--relative',
    '--no-renames',
    '-z',
    sha,
    '--',
    '.',
  ]);
  const untracked = git(root, ['ls-files', '--others', '--exclude-standard', '-z', '--', '.']);
  if (diff === undefined || untracked === undefined)
    throw new Error('Cannot enumerate changed files');
  return new Set([...lines(diff), ...lines(untracked)]);
}

/** Contents of a root-relative file at a git ref, or `undefined` when it does not exist there. */
export function fileAtRef(root: string, ref: string, file: string): string | undefined {
  const sha = git(root, ['rev-parse', '--verify', '--end-of-options', ref + '^{commit}'])?.trim();
  if (!sha) throw new Error('Cannot resolve Git base ' + ref);
  const entry = git(root, ['ls-tree', '--name-only', sha, '--', file]);
  if (entry === undefined) throw new Error('Cannot inspect ' + file + ' at ' + ref);
  if (!entry) return;
  const content = git(root, ['show', `${sha}:./${file}`]);
  if (content === undefined) throw new Error('Cannot read ' + file + ' at ' + ref);
  return content;
}

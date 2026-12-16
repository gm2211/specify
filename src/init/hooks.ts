import { spawnSync } from 'node:child_process';
import * as fs from 'node:fs';
import * as path from 'node:path';

const KNOWN_COMMANDS = ['specify', 'npx specify', './specify', './formal/specify'];

interface HookCommand {
  type?: string;
  command?: string;
}
interface HookGroup {
  hooks?: HookCommand[];
}

function stopCommand(command: string): string {
  return `${command} gate --hook stop --changed --skip-verify`;
}

/** Preserve custom hooks, even if they also contain a Specify command. */
export function stopSettings(source: string | undefined, command: string): string {
  let settings: Record<string, unknown>;
  try {
    settings = JSON.parse(source ?? '{}') as Record<string, unknown>;
  } catch {
    // JSON parse messages can quote credentials from an unrelated setting.
    throw new Error('.claude/settings.json must be valid JSON');
  }
  if (!settings || typeof settings !== 'object' || Array.isArray(settings)) {
    throw new Error('.claude/settings.json must be a JSON object');
  }
  const hooks = (settings.hooks ?? {}) as Record<string, HookGroup[]>;
  if (
    typeof hooks !== 'object' ||
    Array.isArray(hooks) ||
    ('Stop' in hooks && !Array.isArray(hooks.Stop))
  ) {
    throw new Error('Malformed .claude/settings.json hooks');
  }
  const stop = hooks.Stop ?? [];
  const entries = stop
    .flatMap((group) => group.hooks ?? [])
    .filter(
      (hook) =>
        hook.type === 'command' &&
        KNOWN_COMMANDS.some((value) => hook.command === stopCommand(value)),
    );
  if (source && entries.length && entries.every((entry) => entry.command === stopCommand(command)))
    return source;
  if (entries.length) {
    for (const entry of entries) entry.command = stopCommand(command);
  } else {
    stop.push({ hooks: [{ type: 'command', command: stopCommand(command) }] });
  }
  settings.hooks = { ...hooks, Stop: stop };
  return `${JSON.stringify(settings, null, 2)}\n`;
}

export const PRE_PUSH = '.git/hooks/pre-push';
export type PrePushResult = 'installed' | 'present' | 'skipped-existing-hook' | 'skipped-no-git';

export function prePushScript(command: string): string {
  return `#!/bin/sh\n# Installed by specify init: run the gate on changed models before pushing.\nexec ${command} gate --hook pre-push --changed --skip-verify\n`;
}

/** A worktree can share .git with other checkouts. Never edit shared or custom hooks. */
export function prePushStatus(root: string, command: string): PrePushResult {
  const gitDir = path.join(root, '.git');
  if (!fs.lstatSync(gitDir, { throwIfNoEntry: false })?.isDirectory()) return 'skipped-no-git';
  const result = spawnSync('git', ['-C', root, 'config', '--get', 'core.hooksPath'], {
    encoding: 'utf8',
  });
  if (result.status !== 1) return 'skipped-existing-hook';
  const hooks = fs.lstatSync(path.join(gitDir, 'hooks'), { throwIfNoEntry: false });
  if (hooks && !hooks.isDirectory()) return 'skipped-existing-hook';
  const file = path.join(root, PRE_PUSH);
  const stat = fs.lstatSync(file, { throwIfNoEntry: false });
  if (!stat) return 'installed';
  if (!stat.isFile() || stat.nlink !== 1) return 'skipped-existing-hook';
  const source = fs.readFileSync(file, 'utf8');
  if (source === prePushScript(command) && stat.mode & 0o100) return 'present';
  return KNOWN_COMMANDS.some((value) => source === prePushScript(value))
    ? 'installed'
    : 'skipped-existing-hook';
}

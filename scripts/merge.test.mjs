import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import test from 'node:test';

test('ci-workflow/One script prepares a machine and runs the whole check', () => {
  const check = readFileSync('scripts/check.sh', 'utf8');
  assert.match(check, /^set -euo pipefail$/m, 'the first failure must fail the check');
  const lines = check.split('\n');
  const steps = [
    'bash formal/install-tools.sh ael lean quint verus lemmascript',
    'bash scripts/install-shellcheck.sh',
    'npm run check',
  ];
  const at = steps.map((step) => lines.indexOf(step));
  assert.ok(
    at.every((line, index) => line > (at[index - 1] ?? -1)),
    `check.sh must run, in order and unconditionally: ${steps.join('; ')}`,
  );
});

test('ci-workflow/Agents leave merging to Argos', () => {
  const run = (tool) =>
    spawnSync('sh', ['.claude/hooks/merge-through-argos.sh'], {
      input: JSON.stringify(tool),
      encoding: 'utf8',
    });
  const bash = (command) => run({ tool_name: 'Bash', tool_input: { command } });
  for (const command of [
    'gh pr merge 12 --squash',
    'cd docs && gh pr merge 12',
    'GH_TOKEN=x gh pr merge 12',
    'gh api -X PUT repos/o/r/pulls/12/merge',
    'git push origin main',
    'git push origin HEAD:main',
    'git -C docs push origin HEAD:refs/heads/main',
  ]) {
    const result = bash(command);
    assert.equal(result.status, 2, `must refuse: ${command}`);
    assert.match(result.stderr, /argos-merge/);
  }
  assert.equal(run({ tool_name: 'mcp__github__merge_pull_request', tool_input: {} }).status, 2);
  for (const command of [
    'gh pr view 12',
    'git push -u origin feature/main-menu',
    'git merge origin/main',
    'git fetch origin main',
    'gh api repos/o/r/pulls/12',
    "gh api -X POST repos/o/r/issues/12/labels -f 'labels[]=argos-merge'",
    'grep -rn "gh pr merge" docs',
  ]) {
    assert.equal(bash(command).status, 0, `must allow: ${command}`);
  }
  const settings = JSON.parse(readFileSync('.claude/settings.json', 'utf8'));
  const hooks = settings.hooks.PreToolUse.flatMap((entry) => entry.hooks);
  assert.ok(hooks.some((hook) => hook.command.endsWith('/merge-through-argos.sh')));
});

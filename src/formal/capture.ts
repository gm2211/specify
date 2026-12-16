import fs from 'node:fs';
import path from 'node:path';
import { listActiveChanges, scanOpenSpec, scanSpecMarkdown } from './openspec.js';
import { evaluatePolicy } from './policy.js';

export const template = {
  change: 'add-retry-limit',
  capability: 'delivery',
  name: 'Retry limit',
  statement: 'Delivery SHALL stop after three attempts including the initial attempt.',
  intent: 'Operations handbook, Retry policy',
  when: 'Three consecutive sends fail',
  expected: 'No fourth send occurs',
  control: 'A second attempt is allowed after one failure',
  revision: 'before-fix commit',
  reproduce: 'go test ./delivery -run TestRetryLimit',
  observed: 'A fourth send occurred',
  implementation: ['delivery/send.go'],
  tests: ['delivery/send_test.go'],
  verify: 'TestRetryLimit',
  formal: ['quint formal/Retry.qnt limit', 'quint formal/Before.qnt limit expect=fails'],
};

function finding(input: unknown) {
  if (!input || typeof input !== 'object' || Array.isArray(input))
    throw new Error('Expected a JSON finding object');
  const values = input as Record<string, unknown>;
  const single = (item: unknown): item is string =>
    typeof item === 'string' &&
    !!item.trim() &&
    item.trim() === item &&
    !/[\r\n\u2028\u2029]/u.test(item);
  for (const [key, example] of Object.entries(template)) {
    const value = values[key];
    if (
      Array.isArray(example)
        ? !Array.isArray(value) || !value.length || !value.every(single)
        : !single(value)
    )
      throw new Error('Invalid or missing ' + key + ' (see specify guide)');
  }
  for (const key of Object.keys(values))
    if (!Object.hasOwn(template, key)) throw new Error('Unknown finding field ' + key);
  const data = input as typeof template;
  for (const slug of [data.change, data.capability])
    if (
      !/^[a-z][a-z0-9-]*$/.test(slug) ||
      slug.includes('--') ||
      slug.endsWith('-') ||
      slug === 'archive'
    )
      throw new Error('Expected lowercase change and capability slugs');
  if (
    !/\bSHALL\b/.test(data.statement) ||
    !/^([\p{L}\p{N}])/u.test(data.statement) ||
    data.name.endsWith('#') ||
    data.expected === data.observed
  )
    throw new Error('Use a named SHALL rule and distinct expected and observed outcomes');
  return data;
}

function regular(root: string, relative: string) {
  if (path.win32.isAbsolute(relative) || relative.includes('\\'))
    throw new Error('Expected project path');
  let current = root;
  for (const part of relative.split('/')) {
    if (!part || part === '.' || part === '..' || part.toLowerCase() === '.git')
      throw new Error('Invalid evidence path ' + relative);
    current = path.join(current, part);
    if (fs.lstatSync(current).isSymbolicLink())
      throw new Error('Symlink in evidence path ' + relative);
  }
  if (!fs.statSync(current).isFile()) throw new Error('Expected evidence file ' + relative);
}

function validateDelta(root: string, data: typeof template, delta: string) {
  const scan = scanSpecMarkdown(delta, data.capability, 'spec.md');
  const checks = scan.references.map((ref) => {
    if (!ref.check) throw new Error(ref.error);
    return ref.check;
  });
  if (
    scan.verifies[0]?.test !== data.verify ||
    scan.requirementIds.length !== 1 ||
    checks.length + scan.waivers.length !== data.formal.length
  )
    throw new Error('Malformed evidence links');
  const expectations = new Map<string, string>();
  for (const check of checks) {
    if (check.tool !== 'quint') continue;
    const { expect, ...execution } = check;
    const key = JSON.stringify({ ...execution, file: path.posix.normalize(execution.file) });
    if (expectations.has(key) && expectations.get(key) !== expect)
      throw new Error('Opposite expectations require distinct Quint checks');
    expectations.set(key, expect);
  }
  const problem = evaluatePolicy(scan)[0];
  if (problem) throw new Error(problem.message);
  if (!checks.some((check) => check.expect === 'holds') && scan.waivers.length !== 1)
    throw new Error('Provide a positive check or one explicit waiver');
  for (const file of [...data.implementation, ...data.tests]) regular(root, file);
  for (const check of checks) {
    regular(root, check.tool === 'ael' ? '.ael/kcl.mod' : check.file);
    if (check.tool === 'verus' && check.mutation) regular(root, check.mutation);
    if (check.tool === 'lean' && check.challenge) regular(root, check.challenge);
  }
  return scan.requirementIds[0];
}

function directory(parent: string, name: string) {
  const target = path.join(parent, name);
  const entry = fs.lstatSync(target, { throwIfNoEntry: false });
  if (entry && !entry.isDirectory()) throw new Error('Expected a project directory at ' + target);
  return target;
}

export function capture(root: string, input: unknown, write: boolean) {
  const data = finding(input);
  const delta = `## ADDED Requirements

### Requirement: ${data.name}

${data.statement}

#### Scenario: Regression

- **WHEN** ${data.when}
- **THEN** ${data.expected}

#### Scenario: Control

- **WHEN** checking the neighboring case
- **THEN** ${data.control}

${data.implementation.map((file) => '- Implementation: ' + file).join('\n')}
${data.tests.map((file) => '- Test-source: ' + file).join('\n')}
${data.formal.map((link) => '- Formal: ' + link).join('\n')}
- Verify: test ${data.verify}
`;
  const requirementId = validateDelta(root, data, delta);
  const proposal = `## Why

Proposed invariant for review. Confirm intent against ${data.intent}.

## What Changes

Add ${requirementId} with native regression and declared evidence.

## Reproduction

- Revision: ${data.revision}
- Run: ${data.reproduce}
- Observed: ${data.observed}
- Expected: ${data.expected}

## Impact

Review ${data.implementation.join(', ')} and ${data.tests.join(', ')} together. Replay before and after the fix. Check that the caller uses the verified result.
`;
  const base = 'openspec/changes/' + data.change;
  const spec = base + '/specs/' + data.capability + '/spec.md';
  const openspec = directory(root, 'openspec');
  const specs = directory(openspec, 'specs');
  const changes = directory(openspec, 'changes');
  const folder = path.join(changes, data.change);
  if (fs.existsSync(folder)) throw new Error('Change already exists: ' + data.change);
  if (fs.existsSync(specs)) {
    for (const change of [undefined, ...listActiveChanges(root)]) {
      if (scanOpenSpec(root, change).requirementIds.includes(requirementId))
        throw new Error(
          'Already specified. Propose a MODIFIED requirement preserving existing evidence.',
        );
    }
  }
  if (write) {
    if (!fs.existsSync(specs))
      throw new Error(
        'Missing openspec/specs/. Run specify init for a new project or restore the missing specs directory in an existing checkout.',
      );
    if (!fs.existsSync(changes)) fs.mkdirSync(changes);
    fs.mkdirSync(folder);
    try {
      fs.mkdirSync(path.dirname(path.join(root, spec)), { recursive: true });
      fs.writeFileSync(path.join(folder, 'proposal.md'), proposal, { flag: 'wx' });
      fs.writeFileSync(path.join(root, spec), delta, { flag: 'wx' });
    } catch (error) {
      fs.rmSync(folder, { recursive: true, force: true });
      throw error;
    }
  }
  return {
    requirementId,
    written: write,
    proposal,
    delta,
    spec,
    change: data.change,
    review: 'Proposed only. Validate the change, replay native tests and run specify gate.',
  };
}

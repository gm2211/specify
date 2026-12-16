import fs from 'node:fs';
import path from 'node:path';
import { changedFiles, fileAtRef, gitPaths } from './git.js';
import {
  buildLock,
  changedDeltas,
  diffLocks,
  LOCK_FILE,
  parseLock,
  serializeLock,
} from './lock.js';
import { listActiveChanges, scanOpenSpec } from './openspec.js';

export function impactReport(root: string, base = 'HEAD') {
  const changed: Set<string> = new Set(changedFiles(root, base));
  const main = scanOpenSpec(root);
  const lock = buildLock(root, main);
  const prior = fileAtRef(root, base, LOCK_FILE);
  const previous = prior === undefined ? undefined : parseLock(prior);
  const deltas = changedDeltas(root, changed);
  const drift = previous ? diffLocks(previous, lock, new Set(deltas.keys())) : [];
  const tests = new Map<string, Set<string>>();
  const affected = new Map<string, Set<string>>();
  const unmapped = new Set(changed);
  function add(id: string, reason: string) {
    const reasons = affected.get(id) ?? new Set<string>();
    reasons.add(reason);
    affected.set(id, reasons);
  }
  function match(id: string, kind: string, file: string, directory = false) {
    for (const candidate of gitPaths(root, file)) {
      const paths = directory
        ? [...changed].filter(
            (name) => !candidate || name === candidate || name.startsWith(candidate + '/'),
          )
        : [candidate];
      for (const name of paths)
        if (changed.has(name)) {
          add(id, kind + ' ' + name);
          unmapped.delete(name);
        }
    }
  }
  for (const scan of [
    main,
    ...listActiveChanges(root).map((change) => scanOpenSpec(root, change)),
  ]) {
    for (const link of scan.verifies) {
      if (!link.test) continue;
      const selected = tests.get(link.requirementId) ?? new Set<string>();
      selected.add(link.test);
      tests.set(link.requirementId, selected);
    }
    for (const { requirementId: id, source, bindings } of scan.requirements) {
      match(id, 'spec', source.file);
      for (const binding of bindings ?? []) {
        match(id, binding.kind, binding.file);
        if (binding.kind === 'Evidence') match(id, 'report', binding.report);
      }
    }
    for (const { check, requirementId: id } of scan.references) {
      if (!check) continue;
      match(id, check.tool, check.file, check.tool === 'ael');
      if (check.tool === 'lean' && check.challenge) match(id, 'challenge', check.challenge);
      if (check.tool === 'verus' && check.mutation) match(id, 'mutation', check.mutation);
    }
  }
  for (const [id, files] of deltas) for (const file of files) match(id, 'spec', file);
  for (const entry of drift)
    add(entry.requirementId, entry.kind + (entry.covered ? ' (covered)' : ' (needs delta)'));
  const current = path.join(root, LOCK_FILE);
  const lockStatus = !fs.existsSync(current)
    ? 'missing'
    : fs.readFileSync(current, 'utf8') === serializeLock(lock)
      ? 'ok'
      : 'stale';
  return {
    base,
    baseLock: previous?.version ?? 'missing',
    lockStatus,
    drift,
    affected: [...affected]
      .sort(([a], [b]) => a.localeCompare(b))
      .map(([requirementId, why]) => ({
        requirementId,
        reasons: [...why].sort(),
        tests: [...(tests.get(requirementId) ?? [])].sort(),
      })),
    unmapped: [...unmapped].sort(),
  };
}

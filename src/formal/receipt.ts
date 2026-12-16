import { createHash } from 'node:crypto';
import { existsSync, readFileSync, realpathSync } from 'node:fs';
import { boundFile } from './bindings.js';
import path from 'node:path';
import { isDeepStrictEqual } from 'node:util';
import { CONFIG_FILE, loadConfig } from './config.js';
import { LOCK_FILE } from './lock.js';
import { findSpecFiles, listActiveChanges, scanSpecMarkdown } from './openspec.js';

interface Receipt {
  version: 1;
  reports: string[];
  files: Record<string, string>;
}

function projectConfig(root: string) {
  if (existsSync(path.join(root, CONFIG_FILE)))
    boundFile(root, CONFIG_FILE.split(path.sep).join('/'));
  return loadConfig(root);
}

/** Include all spec files, even a delta that only removes requirements. */
function snapshot(root: string, reports: string[]): Receipt {
  const files = new Set([
    CONFIG_FILE.split(path.sep).join('/'),
    LOCK_FILE.split(path.sep).join('/'),
    ...reports,
  ]);
  const hashes = new Map<string, string>();
  const read = (file: string) => {
    const bytes = readFileSync(boundFile(root, file));
    hashes.set(file, createHash('sha256').update(bytes).digest('hex'));
    return bytes;
  };
  if (existsSync(path.join(root, 'openspec/changes'))) boundFile(root, 'openspec/changes', true);
  const dirs = [
    'openspec/specs',
    ...listActiveChanges(root).map((change) => 'openspec/changes/' + change + '/specs'),
  ];
  for (const dir of dirs) {
    boundFile(root, dir, true);
    for (const full of findSpecFiles(path.join(root, dir))) {
      const file = path.relative(root, full).split(path.sep).join('/');
      files.add(file);
      const text = read(file).toString('utf8');
      const capability =
        path.relative(path.join(root, dir), path.dirname(full)).split(path.sep).join('/') || '.';
      for (const { bindings } of scanSpecMarkdown(text, capability, file).requirements) {
        for (const binding of bindings ?? []) {
          files.add(binding.file);
          if (binding.kind === 'Evidence') files.add(binding.report);
        }
      }
    }
  }
  for (const file of [...files].sort()) if (!hashes.has(file)) read(file);
  return { version: 1, reports, files: Object.fromEntries(hashes) };
}

export function createReceipt(root: string): Receipt {
  const base = realpathSync(root);
  const config = projectConfig(base);
  if (!config.receipt) throw new Error('Configure receipt in formal/specify.json first');
  return snapshot(base, config.testReports);
}

/** Compare against today's inventory. Never follow paths supplied by a receipt. */
export function checkReceipt(root: string, reports: string[]): string | undefined {
  try {
    const base = realpathSync(root);
    const { receipt } = projectConfig(base);
    if (!receipt) return;
    const data = readFileSync(boundFile(base, receipt), 'utf8');
    let saved: unknown;
    try {
      saved = JSON.parse(data);
    } catch {
      return 'Invalid evidence receipt JSON: ' + receipt;
    }
    const current = snapshot(base, reports);
    if (isDeepStrictEqual(saved, current)) return;
    if (
      saved &&
      typeof saved === 'object' &&
      'files' in saved &&
      saved.files &&
      typeof saved.files === 'object'
    ) {
      const files = saved.files as Record<string, unknown>;
      for (const file of new Set([...Object.keys(current.files), ...Object.keys(files)])) {
        if (files[file] !== current.files[file]) return 'Stale evidence receipt for ' + file;
      }
    }
    return 'Invalid or stale evidence receipt (version or test report selection): ' + receipt;
  } catch (error) {
    return (
      'Cannot verify evidence receipt: ' + (error instanceof Error ? error.message : String(error))
    );
  }
}

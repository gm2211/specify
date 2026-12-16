import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { loadConfig } from './config.js';
import { bindingHash } from './bindings.js';
import type { OpenSpecScan } from './openspec.js';
import { scanSpecMarkdown } from './openspec.js';
import type { FormalCheck } from './types.js';

export const LOCK_FILE = path.join('formal', 'specify.lock');

export interface LockLink {
  /** The link without its expectation, e.g. `quint formal/c.qnt safe invariant tlc main=Counter`. */
  link: string;
  expect: 'holds' | 'fails';
  /** Hash of the property or approved input (`file:` prefix: whole file). */
  definition: string;
}

export type LockEntry = { links: LockLink[] } | { waived: string };

export interface Lock {
  version: 1 | 2;
  review?: Record<
    string,
    {
      intent: string;
      tests: string[];
      bindings: string[];
      bounds: string[];
      models: string[];
    }
  >;
  requirements: Record<string, LockEntry>;
}

export type WeakeningKind =
  | 'requirement-removed'
  | 'waived'
  | 'link-removed'
  | 'expect-flipped'
  | 'intent-changed'
  | 'tests-changed'
  | 'bindings-changed'
  | 'bounds-changed'
  | 'model-changed'
  | 'definition-changed';

export interface Weakening {
  kind: WeakeningKind;
  requirementId: string;
  detail: string;
  /** True when an OpenSpec change proposal names the requirement. */
  covered: boolean;
}

function sha(text: string): string {
  return createHash('sha256').update(text).digest('hex').slice(0, 16);
}

function squash(text: string): string {
  return text.replaceAll(/\s+/g, ' ').trim();
}

function isQuintDeclaration(line: string): boolean {
  const text = line.trim().replace(/^pure\s+/, '');
  return (
    text.startsWith('}') ||
    /^(val|def|temporal|action|var|const|type|import|export|module|run|nondet|assume)\b/.test(text)
  );
}

function isBlankOrComment(line: string): boolean {
  const text = line.trim();
  return text === '' || text.startsWith('//');
}

/** Net open brackets on a line, ignoring strings and `//` comments. */
function nesting(line: string): number {
  const code = line.replaceAll(/"(?:[^"\\]|\\.)*"/g, '').replace(/\/\/.*$/, '');
  let depth = 0;
  for (const char of code) {
    if ('{(['.includes(char)) depth++;
    else if ('})]'.includes(char)) depth--;
  }
  return depth;
}

/** The text that defines a linked property, so edits to it show up in the lock. */
export function definitionText(source: string, check: FormalCheck): string | undefined {
  // A theorem statement alone misses changes in the predicates it mentions.
  if (check.tool === 'lean') return source;
  if (check.tool !== 'quint') return undefined;
  let lines = source.split(/\r?\n/);
  if (check.main) {
    const start = lines.findIndex((line) => /^\s*module\s+(\w+)/.exec(line)?.[1] === check.main);
    if (start === -1) return undefined;
    lines = lines.slice(start + 1);
  }
  const declares = (line: string): boolean =>
    /^(?:val|def|temporal)\s+(\w+)/.exec(line.trim().replace(/^pure\s+/, ''))?.[1] ===
    check.property;
  const first = lines.findIndex((line) => declares(line));
  if (first === -1) return undefined;
  // The whole definition: everything up to the next declaration at the same nesting level, so
  // blank lines inside it (and nested `val`/`def` inside a block body) stay part of it.
  const body = [lines[first]];
  let depth = nesting(lines[first]);
  for (const line of lines.slice(first + 1)) {
    if (depth <= 0 && isQuintDeclaration(line)) break;
    body.push(line);
    depth += nesting(line);
  }
  // Trailing blank lines and comments belong to what follows.
  while (body.length > 1 && isBlankOrComment(body.at(-1) ?? '')) body.pop();
  return squash(body.join(' '));
}

function definitionHash(root: string, check: FormalCheck): string {
  let source: string;
  try {
    if (check.tool === 'ael') {
      const dir = path.join(root, check.file);
      const files = fs
        .readdirSync(dir, { recursive: true, withFileTypes: true })
        .filter((entry) => entry.isFile())
        .map((entry) =>
          path.relative(dir, path.join(entry.parentPath, entry.name)).split(path.sep).join('/'),
        )
        .filter((name) => !name.startsWith('.gen/') && name !== '.gitignore')
        .sort();
      return (
        'tree:' +
        sha(
          JSON.stringify(
            files.map((name) => [name, sha(fs.readFileSync(path.join(dir, name), 'utf8'))]),
          ),
        )
      );
    }
    const file = check.tool === 'lean' && check.challenge ? check.challenge : check.file;
    source = fs.readFileSync(path.resolve(root, file), 'utf8');
    if (check.tool === 'verus' && check.mutation)
      source = JSON.stringify([
        source,
        fs.readFileSync(path.resolve(root, check.mutation), 'utf8'),
      ]);
  } catch {
    return 'missing';
  }
  const text = definitionText(source, check);
  return text === undefined ? `file:${sha(source)}` : sha(text);
}

function linkKey(check: FormalCheck): string {
  if (check.tool === 'lean')
    return [
      'lean',
      check.file,
      check.property,
      check.challenge && 'challenge=' + check.challenge,
      check.witness && 'witness=' + check.witness,
    ]
      .filter(Boolean)
      .join(' ');
  if (check.tool === 'verus' && check.mutation)
    return 'verus ' + check.file + ' mutation=' + check.mutation;
  if (check.tool !== 'quint') return `${check.tool} ${check.file}`;
  const backend = check.mode === 'simulate' ? 'simulate' : check.backend;
  const main = check.main ? ` main=${check.main}` : '';
  return `quint ${check.file} ${check.property} ${check.kind} ${backend}${main}`;
}

/** The lock for the main specs: every link's identity, expectation and property text hash. */
export function buildLock(root: string, scan: OpenSpecScan): Lock {
  const requirements: Record<string, LockEntry> = {};
  const config = loadConfig(root);
  const review: NonNullable<Lock['review']> = {};
  const ids = [...new Set(scan.requirementIds)].sort((a, b) => a.localeCompare(b));
  for (const id of ids) {
    const sections = scan.requirements.filter((r) => r.requirementId === id);
    const bindings = sections
      .flatMap((r) => r.bindings ?? [])
      .map((binding) =>
        binding.kind === 'Evidence'
          ? `${binding.tool} ${binding.file} ${binding.report} ${bindingHash(root, binding.file)}`
          : binding.kind === 'Dependency'
            ? `Dependency ${binding.file} ${bindingHash(root, binding.file)}`
            : `${binding.kind} ${binding.file}`,
      );
    const tests = scan.verifies
      .filter((v) => v.requirementId === id)
      .map((v) => v.test ?? v.source.text);
    if (tests.length) tests.push(...config.testReports.map((file) => 'report: ' + file));
    if (config.receipt && (bindings.length || tests.length))
      bindings.push('receipt: ' + config.receipt);
    const bounds: string[] = [];
    const models = new Set<string>();
    for (const ref of scan.references) {
      const c = ref.check;
      if (ref.requirementId !== id || c?.tool !== 'quint') continue;
      models.add(c.file + ' ' + bindingHash(root, c.file));
      if (c.maxSteps !== undefined || c.samples !== undefined || c.seed !== undefined)
        bounds.push(
          linkKey(c) +
            ' ' +
            JSON.stringify({ maxSteps: c.maxSteps, samples: c.samples, seed: c.seed }),
        );
    }
    review[id] = {
      intent: sha(JSON.stringify(sections.map((r) => squash(r.text)))),
      tests: tests.sort(),
      bindings: bindings.sort(),
      bounds: bounds.sort(),
      models: [...models].sort(),
    };
    const links = scan.references
      .filter((ref) => ref.requirementId === id)
      .flatMap((ref) => (ref.check ? [ref.check] : []))
      .map((check) => ({
        link: linkKey(check),
        expect: check.expect,
        definition: definitionHash(root, check),
      }))
      .sort((a, b) => a.link.localeCompare(b.link));
    const waiver = scan.waivers.find((entry) => entry.requirementId === id);
    if (links.length) requirements[id] = { links };
    else if (waiver) requirements[id] = { waived: waiver.reason };
  }
  return { version: 2, requirements, review };
}

export function serializeLock(lock: Lock): string {
  return JSON.stringify(lock, null, 2) + '\n';
}

export function parseLock(text: string): Lock {
  const lock = JSON.parse(text) as Lock;
  if (
    (lock.version !== 1 && lock.version !== 2) ||
    (lock.version === 2 &&
      (!lock.review || typeof lock.review !== 'object' || Array.isArray(lock.review))) ||
    typeof lock.requirements !== 'object' ||
    lock.requirements === null
  ) {
    throw new Error(`${LOCK_FILE} is not a supported lock`);
  }
  return lock;
}

/**
 * What `current` no longer guarantees compared with `base`: a dropped requirement or link, a link
 * turned into a waiver, a flipped expectation, or an edited property. An edit cannot be told apart
 * from a weakening, so every edit needs a change proposal.
 */
export function diffLocks(base: Lock, current: Lock, covered: Set<string>): Weakening[] {
  const weakenings: Weakening[] = [];
  for (const [requirementId, before] of Object.entries(base.requirements)) {
    if (!('links' in before)) continue;
    const add = (kind: WeakeningKind, detail: string): void => {
      weakenings.push({ kind, requirementId, detail, covered: covered.has(requirementId) });
    };
    const after = current.requirements[requirementId];
    if (!after) {
      add('requirement-removed', 'the requirement and its formal links are gone');
      continue;
    }
    if (!('links' in after)) {
      add('waived', `formal links were replaced by a waiver (${after.waived})`);
      continue;
    }
    for (const link of before.links) {
      const now = after.links.find((entry) => entry.link === link.link);
      if (!now) add('link-removed', link.link);
      else if (now.expect !== link.expect) {
        add('expect-flipped', `${link.link}: expect=${link.expect} became expect=${now.expect}`);
      } else if (now.definition !== link.definition) {
        add('definition-changed', `${link.link}: the property text changed`);
      }
    }
  }
  // A v1 base still protects its original link identities during migration.
  for (const [requirementId, before] of Object.entries(base.review ?? {})) {
    const after = current.review?.[requirementId];
    const existing = weakenings.filter((w) => w.requirementId === requirementId);
    if (existing.some((w) => w.kind === 'waived' || w.kind === 'requirement-removed')) continue;
    const add = (kind: WeakeningKind, detail: string): void => {
      weakenings.push({ kind, detail, requirementId, covered: covered.has(requirementId) });
    };
    if (!after) {
      add('requirement-removed', 'requirement removed');
      continue;
    }
    if (before.intent !== after.intent)
      add('intent-changed', 'requirement text or scenario changed');
    for (const key of ['tests', 'bindings', 'bounds', 'models'] as const) {
      if (key === 'models' && existing.some((w) => w.kind === 'definition-changed')) continue;
      if (JSON.stringify(before[key]) === JSON.stringify(after[key])) continue;
      const removed = before[key].filter((item) => !after[key].includes(item));
      const added = after[key].filter((item) => !before[key].includes(item));
      add(
        key === 'models' ? 'model-changed' : `${key}-changed`,
        `${key}: removed ${JSON.stringify(removed)}, added ${JSON.stringify(added)}`,
      );
    }
  }
  return weakenings;
}

/**
 * Requirements named by an OpenSpec change proposal: active and archived changes
 * among `changed` files (a change archived in the same diff still covers its requirements).
 */
export function coveredByChanges(root: string, changed: Set<string> | undefined): Set<string> {
  const covered = new Set<string>();
  const changesDir = path.join(root, 'openspec', 'changes');
  const specFiles: string[] = [];
  const walk = (dir: string): void => {
    if (!fs.existsSync(dir)) return;
    for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
      const full = path.join(dir, entry.name);
      if (entry.isDirectory()) walk(full);
      else if (entry.name === 'spec.md') specFiles.push(full);
    }
  };
  if (fs.existsSync(changesDir)) {
    for (const entry of fs.readdirSync(changesDir, { withFileTypes: true })) {
      if (entry.isDirectory() && entry.name !== 'archive') walk(path.join(changesDir, entry.name));
    }
  }
  for (const file of changed ?? []) {
    if (/^openspec\/changes\/archive\/.+\/specs\/.+\/spec\.md$/.test(file)) {
      const full = path.join(root, file);
      if (fs.existsSync(full)) specFiles.push(full);
    }
  }
  for (const file of specFiles) {
    const relative = path.relative(root, file).split(path.sep).join('/');
    if (changed && !changed.has(relative)) continue;
    const capability = /\/specs\/(.+)\/spec\.md$/.exec(relative)?.[1];
    if (!capability) continue;
    const scan = scanSpecMarkdown(fs.readFileSync(file, 'utf8'), capability, relative);
    for (const id of [...scan.requirementIds, ...scan.removedIds]) covered.add(id);
  }
  return covered;
}

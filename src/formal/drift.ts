import fs from 'node:fs';
import path from 'node:path';
import { advisoryGit, gitPathDiff } from './git.js';
import {
  scanOpenSpec,
  scanSpecMarkdown,
  type OpenSpecRequirement,
  type OpenSpecScan,
} from './openspec.js';

export type ImpactKind =
  | 'requirement-added'
  | 'requirement-removed'
  | 'requirement-text-changed'
  | 'verify-changed'
  | 'verify-invalid'
  | 'formal-changed'
  | 'formal-invalid'
  | 'formal-file-changed'
  | 'implementation-link-changed'
  | 'implementation-file-changed'
  | 'test-file-link-changed'
  | 'test-file-changed'
  | 'evidence-link-changed'
  | 'evidence-file-changed'
  | 'evidence-invalid'
  | 'linked-path-missing'
  | 'linked-path-invalid';

export interface ImpactChange {
  kind: ImpactKind;
  severity: 'review' | 'mismatch';
  path: string;
}

export interface ImpactRequirement {
  requirementId: string;
  changes: ImpactChange[];
}

export interface Impact {
  status: 'compared' | 'unknown';
  base: string;
  reason?: string;
  affectedIds: string[];
  requirements: ImpactRequirement[];
  unmappedFiles: string[];
}

type FileChange =
  | 'evidence-file-changed'
  | 'formal-file-changed'
  | 'implementation-file-changed'
  | 'test-file-changed';

interface FileLink {
  file?: string;
  directory?: boolean;
  kind: FileChange;
}

interface Requirement {
  file: string;
  text: string;
  formal: string[];
  verify: string[];
  implementation: string[];
  tests: string[];
  evidence: string[];
  invalidEvidence: boolean;
  invalidFormal: boolean;
  invalidVerify: boolean;
  links: FileLink[];
}

const SPECS = 'openspec/specs';
function gitPaths(output: string): string[] {
  return output.split('\0').filter(Boolean);
}

function projectPath(raw: string): string | undefined {
  if (!raw || path.win32.isAbsolute(raw) || /[\\\0]/.test(raw)) return undefined;
  if (raw.split('/').some((part) => part === '..' || part.toLowerCase() === '.git'))
    return undefined;
  const normalized = path.posix.normalize(raw).replace(/\/$/, '');
  return normalized === '.' ? undefined : normalized;
}

function linkedPath(
  root: string,
  file: string | undefined,
  directory: boolean,
): 'present' | 'missing' | 'invalid' {
  if (!file) return 'invalid';
  const parts = file.split('/');
  let current = root;
  try {
    for (const [index, part] of parts.entries()) {
      current = path.join(current, part);
      const entry = fs.lstatSync(current);
      const needsDirectory = directory || index < parts.length - 1;
      if (needsDirectory ? !entry.isDirectory() : !entry.isFile()) return 'invalid';
    }
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === 'ENOENT') return 'missing';
    throw error;
  }
  return 'present';
}

function requirementText(
  section: OpenSpecRequirement,
): Pick<Requirement, 'text' | 'implementation' | 'tests'> {
  const paths = (kind: 'Implementation' | 'Test-source') =>
    (section.bindings ?? [])
      .filter((b) => b.kind === kind)
      .map((b) => projectPath(b.file) ?? b.file)
      .sort();
  return {
    text: section.text,
    implementation: paths('Implementation'),
    tests: paths('Test-source'),
  };
}

/** Read project-relative evidence file declarations from one OpenSpec requirement body. */
export function evidencePaths(source: string | OpenSpecRequirement): {
  implementation: string[];
  tests: string[];
} {
  const section =
    typeof source === 'string'
      ? scanSpecMarkdown('### Requirement: Evidence\n' + source, 'evidence', 'spec.md')
          .requirements[0]
      : source;
  const { implementation, tests } = requirementText(section);
  return {
    implementation: implementation.filter((file) => projectPath(file) !== undefined),
    tests: tests.filter((file) => projectPath(file) !== undefined),
  };
}

function collect(scan: OpenSpecScan, destination: Map<string, Requirement>) {
  for (const section of scan.requirements) {
    const file = section.source.file;
    const matches = (item: { requirementId: string }): boolean =>
      item.requirementId === section.requirementId;
    const formal = scan.references.filter((item) => matches(item));
    const verify = scan.verifies.filter((item) => matches(item));
    const content = requirementText(section);
    const evidence = (section.bindings ?? []).filter(
      (b) =>
        b.kind === 'Decision' ||
        b.kind === 'Caller' ||
        b.kind === 'Dependency' ||
        b.kind === 'Evidence',
    );
    const evidenceFiles = evidence.flatMap((b) =>
      b.kind === 'Evidence' ? [b.file, b.report] : [b.file],
    );
    const paths = formal.flatMap(({ check }) => {
      if (!check) return [];
      const files = [check.file];
      if (check.tool === 'lean' && check.challenge) files.push(check.challenge);
      if (check.tool === 'verus' && check.mutation) files.push(check.mutation);
      return files.map((file) => ({
        file: projectPath(file),
        kind: 'formal-file-changed' as const,
        directory: check.tool === 'ael',
      }));
    });
    destination.set(section.requirementId, {
      file,
      ...content,
      formal: [
        ...formal.map(({ check, source }) => JSON.stringify(check ?? source.text)),
        ...scan.waivers
          .filter((item) => matches(item))
          .map(({ reason }) => JSON.stringify({ reason })),
      ].sort(),
      verify: verify.map(({ test, source }) => JSON.stringify(test ?? source.text)).sort(),
      evidence: evidence.map((b) => JSON.stringify(b)).sort(),
      invalidEvidence: !!section.bindingErrors?.length,
      invalidFormal: formal.some(({ error }) => !!error),
      invalidVerify: verify.some(({ error }) => !!error),
      links: [
        ...paths,
        ...evidenceFiles.map((file) => ({
          file: projectPath(file),
          kind: 'evidence-file-changed' as const,
        })),
        ...content.implementation.map((file) => ({
          file: projectPath(file),
          kind: 'implementation-file-changed' as const,
        })),
        ...content.tests.map((file) => ({
          file: projectPath(file),
          kind: 'test-file-changed' as const,
        })),
      ],
    });
  }
}

function compareRequirement(
  before: Requirement | undefined,
  after: Requirement | undefined,
  changed: Set<string>,
  root: string,
): ImpactChange[] {
  const changes: ImpactChange[] = [];
  const add = (
    kind: ImpactKind,
    path: string,
    severity: ImpactChange['severity'] = 'review',
  ): void => {
    if (!changes.some((change) => change.kind === kind && change.path === path))
      changes.push({ kind, severity, path });
  };
  if (!before && after) add('requirement-added', after.file);
  if (!after && before) add('requirement-removed', before.file);
  if (before && after) {
    if (JSON.stringify(before.evidence) !== JSON.stringify(after.evidence))
      add('evidence-link-changed', after.file);
    if (before.text !== after.text) add('requirement-text-changed', after.file);
    if (JSON.stringify(before.formal) !== JSON.stringify(after.formal))
      add('formal-changed', after.file);
    if (JSON.stringify(before.verify) !== JSON.stringify(after.verify))
      add('verify-changed', after.file);
    if (JSON.stringify(before.implementation) !== JSON.stringify(after.implementation))
      add('implementation-link-changed', after.file);
    if (JSON.stringify(before.tests) !== JSON.stringify(after.tests))
      add('test-file-link-changed', after.file);
  }
  if (after?.invalidEvidence) add('evidence-invalid', after.file, 'mismatch');
  if (after?.invalidFormal) add('formal-invalid', after.file, 'mismatch');
  if (after?.invalidVerify) add('verify-invalid', after.file, 'mismatch');
  if (after) {
    for (const link of after.links) {
      const status = linkedPath(root, link.file, link.directory ?? false);
      if (status !== 'present') add(`linked-path-${status}`, link.file ?? after.file, 'mismatch');
    }
  }
  for (const { file, kind, directory } of [...(before?.links ?? []), ...(after?.links ?? [])]) {
    if (!file) continue;
    if (changed.has(file)) add(kind, file);
    if (directory) {
      for (const candidate of changed) if (candidate.startsWith(file + '/')) add(kind, candidate);
    }
  }
  return changes;
}

/** Compare the current OpenSpec requirements and their declared evidence with a Git commit. */
export function impact(root: string, base = 'HEAD', change?: string): Impact {
  const unknown = (reason: string): Impact => ({
    status: 'unknown',
    base,
    reason,
    affectedIds: [],
    requirements: [],
    unmappedFiles: [],
  });
  if (advisoryGit(root, ['rev-parse', '--is-inside-work-tree'])?.trim() !== 'true')
    return unknown('The project is outside a Git working tree.');
  const commit = advisoryGit(root, [
    'rev-parse',
    '--verify',
    '--end-of-options',
    `${base}^{commit}`,
  ])?.trim();
  if (!commit) {
    if (base === 'HEAD') return unknown('Git HEAD does not resolve to a commit.');
    throw new Error(`Invalid Git base ref: ${JSON.stringify(base)}`);
  }
  const tracked = gitPathDiff(root, [commit], true);
  const untracked = advisoryGit(root, [
    'ls-files',
    '--others',
    '--exclude-standard',
    '-z',
    '--',
    '.',
  ]);
  const baseTree = advisoryGit(root, ['ls-tree', '-r', '-z', commit, '--', SPECS]);
  if (tracked === undefined || untracked === undefined || baseTree === undefined)
    return unknown('Git could not read the comparison.');

  const before = new Map<string, Requirement>();
  const after = new Map<string, Requirement>();
  const specStatus = linkedPath(root, SPECS, true);
  if (specStatus === 'invalid')
    return unknown('The OpenSpec specs path is not a project directory.');
  const current = specStatus === 'present' ? scanOpenSpec(root, change) : undefined;
  const baseFiles = gitPaths(baseTree).flatMap((record) => {
    const file = /^100[0-7]{3} blob [\da-f]+\t([\s\S]+)$/.exec(record)?.[1];
    return file && (file === `${SPECS}/spec.md` || file.endsWith('/spec.md')) ? [file] : [];
  });
  if (!baseFiles.length && !current?.requirementIds.length)
    return unknown('No OpenSpec main specs were found.');
  for (const file of baseFiles) {
    const text = advisoryGit(root, ['show', commit + ':./' + file]);
    if (text === undefined) return unknown('Git could not read the base OpenSpec specs.');
    const capability = path.posix.dirname(file.slice(SPECS.length + 1));
    collect(scanSpecMarkdown(text, capability, file), before);
  }
  if (current) collect(current, after);

  const changed = new Set([...gitPaths(tracked), ...gitPaths(untracked)]);
  const mapped = new Set<string>();
  const requirements: ImpactRequirement[] = [];
  for (const requirementId of [...new Set([...before.keys(), ...after.keys()])].sort()) {
    const previous = before.get(requirementId);
    const current = after.get(requirementId);
    const changes = compareRequirement(previous, current, changed, root);
    if (!changes.length) continue;
    for (const { path } of changes) mapped.add(path);
    requirements.push({ requirementId, changes });
  }
  return {
    status: 'compared',
    base,
    requirements,
    affectedIds: requirements.map(({ requirementId }) => requirementId),
    unmappedFiles: [...changed].filter((file) => !mapped.has(file)).sort(),
  };
}

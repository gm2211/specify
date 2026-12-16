import { allowCoverageGap } from './debt-policy.js';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileAtRef, workingFiles, revision } from './git.js';
import { sourcePaths, isProductionSource } from './inventory.js';
import {
  scanSpecMarkdown,
  scanOpenSpec,
  type OpenSpecScan,
  type OpenSpecRequirement,
} from './openspec.js';
import { evaluatePolicy, type PolicyFinding } from './policy.js';

export const BASELINE = 'formal/specify.baseline.json';
type Debt = { version: 1; sources: Record<string, string>; findings: Record<string, string> };

export function requirementContent(scan: OpenSpecScan, req: OpenSpecRequirement) {
  const own = (e: { requirementId: string }) => e.requirementId === req.requirementId;
  return {
    text: req.text,
    bindings: req.bindings ?? [],
    formal: scan.references.filter((item) => own(item)).map((r) => r.check ?? r.source.text),
    waivers: scan.waivers.filter((item) => own(item)).map((w) => w.reason),
    tests: scan.verifies.filter((item) => own(item)).map((t) => t.test ?? t.source.text),
  };
}

function sourceDigest(file: string, buffer: Buffer) {
  const hash = createHash('sha256');
  const fd = fs.openSync(file, fs.constants.O_RDONLY | fs.constants.O_NOFOLLOW);
  try {
    for (let n = fs.readSync(fd, buffer); n; n = fs.readSync(fd, buffer))
      hash.update(buffer.subarray(0, n));
    return hash.digest('hex');
  } finally {
    fs.closeSync(fd);
  }
}

function fingerprint(value: string) {
  return createHash('sha256').update(value).digest('hex');
}

function key(finding: PolicyFinding) {
  return JSON.stringify([finding.requirementId, finding.rule, finding.message]);
}

export function isLocalFile(root: string, file: string) {
  if (
    path.isAbsolute(file) ||
    file.includes('\\') ||
    file.split('/').some((p) => p === '..' || p.toLowerCase() === '.git')
  )
    return false;
  let current = root;
  for (const part of file.split('/')) {
    current = path.join(current, part);
    const stat = fs.lstatSync(current, { throwIfNoEntry: false });
    if (!stat || stat.isSymbolicLink()) return false;
  }
  return fs.statSync(current).isFile();
}

function unboundSources(root: string, scan: OpenSpecScan) {
  const bound = new Set(
    scan.requirements.flatMap(
      (r) => r.bindings?.filter((b) => b.kind === 'Implementation').map((b) => b.file) ?? [],
    ),
  );
  const files = workingFiles(root);
  const fallback = files ? undefined : sourcePaths(root);
  if (fallback?.truncated && fs.existsSync(path.join(root, BASELINE)))
    throw new Error('Incomplete file inventory. Initialize Git before baselining this project.');
  return (files ?? fallback?.files ?? [])
    .filter((f) => isProductionSource(f))
    .filter((f) => !bound.has(f) && isLocalFile(root, f));
}

function outstanding(root: string, scan: OpenSpecScan): Debt {
  const buffer = Buffer.alloc(64 * 1024);
  const files = new Map<string, string>();
  function digest(file: string) {
    let hash = files.get(file);
    if (!hash) {
      hash = isLocalFile(root, file) ? sourceDigest(path.join(root, file), buffer) : 'missing';
      files.set(file, hash);
    }
    return hash;
  }
  const findings = evaluatePolicy(scan);
  const gaps = new Set(findings.map((f) => f.requirementId));
  const ids = new Set<string>();
  const hashes = new Map<string, string>();
  for (const req of scan.requirements) {
    if (ids.has(req.requirementId)) throw new Error('Duplicate requirement: ' + req.requirementId);
    ids.add(req.requirementId);
    if (!gaps.has(req.requirementId)) continue;
    const content = requirementContent(scan, req);
    const inputs = content.bindings.map((b) => digest(b.file));
    hashes.set(req.requirementId, fingerprint(JSON.stringify({ content, inputs })));
  }
  return {
    version: 1,
    sources: Object.fromEntries(unboundSources(root, scan).map((file) => [file, digest(file)])),
    findings: Object.fromEntries(
      findings.map((f) => [key(f), hashes.get(f.requirementId) as string]),
    ),
  };
}

function parse(text: string): Debt {
  const data = JSON.parse(text);
  const valid = (field: unknown) =>
    field &&
    typeof field === 'object' &&
    !Array.isArray(field) &&
    Object.values(field).every((x) => typeof x === 'string' && /^[0-9a-f]{64}$/.test(x));
  if (data?.version !== 1 || !valid(data.sources) || !valid(data.findings))
    throw new Error('Invalid ' + BASELINE);
  return data;
}

function read(root: string): Debt | undefined {
  if (!isLocalFile(root, BASELINE)) return;
  return parse(fs.readFileSync(path.join(root, BASELINE), 'utf8'));
}

function expansion(allowed: Debt, current: Debt) {
  const errors: string[] = [];
  for (const [file, hash] of Object.entries(current.sources)) {
    if (!Object.is(allowed.sources[file], hash))
      errors.push(
        `${file}: new or changed unbound source. Add an Implementation: binding to an OpenSpec requirement`,
      );
  }
  for (const [id, hash] of Object.entries(current.findings)) {
    if (!Object.is(allowed.findings[id], hash)) errors.push('New or changed coverage gap: ' + id);
  }
  return errors;
}

export function writeBaseline(root: string, refresh: boolean) {
  const previous = read(root);
  if (refresh !== !!previous)
    throw new Error(
      previous
        ? 'Baseline exists. Use --refresh to retire resolved gaps.'
        : 'No existing baseline to refresh',
    );
  const current = outstanding(
    root,
    fs.existsSync(path.join(root, 'openspec/specs'))
      ? scanOpenSpec(root)
      : scanSpecMarkdown('', '.', ''),
  );
  const saved = revision(root) ? fileAtRef(root, 'HEAD', BASELINE) : undefined;
  const errors = [
    ...(previous ? expansion(previous, current) : []),
    ...(saved !== undefined ? expansion(parse(saved), current) : []),
  ];
  if (errors.length) throw new Error(errors.join('\n'));
  const dir = path.join(root, 'formal');
  if (fs.lstatSync(dir, { throwIfNoEntry: false })?.isSymbolicLink())
    throw new Error('Unsafe formal directory');
  fs.mkdirSync(dir, { recursive: true });
  const file = path.join(root, BASELINE);
  const text = JSON.stringify(current, null, 2) + '\n';
  if (!previous || fs.readFileSync(file, 'utf8') !== text) {
    const temp = file + '.' + process.pid + '.tmp';
    fs.writeFileSync(temp, text, { flag: 'wx' });
    fs.renameSync(temp, file);
  }
  return { file, ...current };
}

export function assessBaseline(
  root: string,
  scan: OpenSpecScan,
  base: string,
  incremental: boolean,
  proposals: OpenSpecRequirement[],
) {
  const previous = revision(root, base) ? fileAtRef(root, base, BASELINE) : undefined;
  const allowed = read(root);
  const errors: string[] = [];
  const warnings: string[] = [];
  const grandfathered = new Set<string>();
  if (!allowed) {
    if (incremental || previous !== undefined)
      errors.push(`Missing ${BASELINE}. Restore it or run specify baseline on initial adoption.`);
  } else {
    if (previous !== undefined) errors.push(...expansion(parse(previous), allowed));
    const current = outstanding(root, scan);
    // Draft bindings can cover work in progress, but cannot retire debt until archived.
    const proposed = new Set(
      proposals.flatMap(
        (r) => r.bindings?.filter((b) => b.kind === 'Implementation').map((b) => b.file) ?? [],
      ),
    );
    const uncovered = Object.fromEntries(
      Object.entries(current.sources).filter(([file]) => !proposed.has(file)),
    );
    // A clean overlay for this very requirement can carry the changed implementation
    // until archive. The original baseline entry must remain in place.
    const resolvedInDraft = new Set<string>();
    for (const finding of evaluatePolicy(scan)) {
      const id = key(finding);
      if (!incremental || !Object.hasOwn(allowed.findings, id)) continue;
      const req = scan.requirements.find((r) => r.requirementId === finding.requirementId);
      const bound = req?.bindings?.filter((b) => b.kind === 'Implementation') ?? [];
      if (
        bound.length &&
        proposals.some(
          (p) =>
            p.requirementId === finding.requirementId &&
            bound.every((b) =>
              p.bindings?.some((other) => other.kind === b.kind && other.file === b.file),
            ),
        )
      )
        resolvedInDraft.add(id);
    }
    const remaining = Object.fromEntries(
      Object.entries(current.findings).filter(([id]) => !resolvedInDraft.has(id)),
    );
    const gaps = expansion(allowed, { ...current, sources: uncovered, findings: remaining });
    errors.push(...gaps);
    if (
      (Object.keys(allowed.sources).some((f) => !Object.hasOwn(current.sources, f)) ||
        Object.keys(allowed.findings).some((f) => !Object.hasOwn(current.findings, f))) &&
      !gaps.length
    )
      errors.push(
        'Resolved baseline debt. Run specify baseline --refresh and commit the reduction.',
      );
    for (const id of Object.keys(current.findings)) {
      if (resolvedInDraft.has(id) || current.findings[id] === allowed.findings[id])
        grandfathered.add(id);
    }
    const count = Object.keys(current.sources).length;
    if (count)
      warnings.push(
        `${count} baseline source files have no implementation binding. Review specify status.`,
      );
  }
  return {
    errors,
    warnings,
    grandfathered: (finding: PolicyFinding) =>
      allowCoverageGap(incremental, grandfathered.has(key(finding)), !!finding.change),
  };
}

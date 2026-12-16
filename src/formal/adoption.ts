import fs from 'node:fs';
import path from 'node:path';
import { BASELINE, isLocalFile, requirementContent } from './baseline.js';
import { CONFIG_FILE, loadConfig } from './config.js';
import { changedFiles, fileAtRef, revision } from './git.js';
import { inventory } from './inventory.js';
import {
  listActiveChanges,
  scanOpenSpec,
  scanSpecMarkdown,
  type OpenSpecScan,
} from './openspec.js';
import { checkReceipt } from './receipt.js';
import { evaluatePolicy } from './policy.js';
import { checkVerifyLinks, loadTestReports } from './verify.js';

type Content = ReturnType<typeof requirementContent>;
type Delta = {
  id: string;
  file: string;
  kind: 'added' | 'removed' | 'modified';
  weakened: boolean;
  before?: Content;
};

export function requirementChanges(
  root: string,
  scan: OpenSpecScan,
  changed: Set<string> | undefined,
  base: string,
): Delta[] {
  const changes: Delta[] = [];
  for (const file of changed ?? []) {
    const capability = /^openspec\/specs\/(.+)\/spec\.md$/.exec(file)?.[1];
    if (!capability) continue;
    const old = scanSpecMarkdown(fileAtRef(root, base, file) ?? '', capability, file);
    const current = scan.requirements.filter((r) => r.source.file === file);
    for (const req of old.requirements) {
      const id = req.requirementId;
      const before = requirementContent(old, req);
      const next = current.find((r) => r.requirementId === id);
      if (!next) {
        changes.push({ id, file, kind: 'removed', weakened: true, before });
        continue;
      }
      const after = requirementContent(scan, next);
      if (JSON.stringify(after) === JSON.stringify(before)) continue;
      const weakened = (['tests', 'bindings', 'formal'] as const).some((k) =>
        before[k].some(
          (item) => !after[k].some((value) => JSON.stringify(value) === JSON.stringify(item)),
        ),
      );
      changes.push({ id, file, kind: 'modified', weakened, before });
    }
    for (const r of current)
      if (!old.requirementIds.includes(r.requirementId))
        changes.push({ id: r.requirementId, file, kind: 'added', weakened: false });
  }
  return changes;
}

function dependencies(content: Content) {
  const deps = content.bindings.flatMap((b) =>
    b.kind === 'Evidence' ? [b.file, b.report] : [b.file],
  );
  for (const check of content.formal) {
    if (typeof check === 'string') continue;
    deps.push(check.file);
    if (check.tool === 'verus' && check.mutation) deps.push(check.mutation);
    if (check.tool === 'lean' && check.challenge) deps.push(check.challenge);
  }
  return [...new Set(deps)];
}

function inferred(edges: { from: string; to: string }[], files: string[]) {
  const targets = new Set(files);
  const callers = new Set<string>();
  const imports = new Set<string>();
  for (const edge of edges) {
    if (targets.has(edge.to) && !targets.has(edge.from)) callers.add(edge.from);
    if (targets.has(edge.from) && !targets.has(edge.to)) imports.add(edge.to);
  }
  return { callers: [...callers], imports: [...imports] };
}

export interface InspectOptions {
  base?: string;
  change?: string;
  report?: string;
  file?: string;
  requirement?: string;
}

export function adoptionReport(root: string, opts: InspectOptions) {
  const inv = inventory(root);
  const base = opts.base ?? 'HEAD';
  const changed = changedFiles(root, opts.base);
  const edits = new Set(opts.file ? [opts.file] : changed);
  const config = loadConfig(root);
  const scan = fs.existsSync(path.join(root, 'openspec/specs'))
    ? scanOpenSpec(root, opts.change)
    : scanSpecMarkdown('', '.', '');
  const changes = requirementChanges(root, scan, opts.change ? undefined : changed, base).filter(
    (change) =>
      !opts.file ||
      change.file === opts.file ||
      (change.before && dependencies(change.before).includes(opts.file)),
  );
  const activeChanges = listActiveChanges(root);
  const proposals = fs.existsSync(path.join(root, 'openspec/specs'))
    ? activeChanges.flatMap((change) => {
        const overlay = scanOpenSpec(root, change);
        return overlay.requirements
          .filter(
            (r) =>
              r.source.file.startsWith('openspec/changes/') &&
              (!opts.requirement || r.requirementId === opts.requirement),
          )
          .map((r) => {
            const files = dependencies(requirementContent(overlay, r));
            return {
              change,
              id: r.requirementId,
              source: r.source,
              files,
              affected: [r.source.file, ...files].filter((f) => edits.has(f)),
            };
          });
      })
    : [];
  if (opts.report) config.testReports = [opts.report];
  const reports = config.testReports.filter(
    (f) => !path.isAbsolute(f) && !f.split(/[\\/]/).includes('..') && isLocalFile(root, f),
  );
  const tests = checkVerifyLinks(scan.verifies, loadTestReports(root, reports));
  const findings = evaluatePolicy(scan);
  const impacts = new Set(proposals.flatMap((p) => p.affected));
  const implementations = new Set<string>();
  const matches = (id: string) => !opts.requirement || id === opts.requirement;
  const modified = (f: string) =>
    edits.has(f) || (f === '.ael' && [...edits].some((e) => e.startsWith('.ael/')));
  const requirements = scan.requirements
    .map((req) => {
      const id = req.requirementId;
      const content = requirementContent(scan, req);
      const paths = dependencies(content);
      const delta = changes.find((c) => c.id === id);
      const previous = delta?.before ? dependencies(delta.before) : [];
      const links = inferred(inv.imports, paths);
      for (const b of content.bindings)
        if (b.kind === 'Implementation') implementations.add(b.file);
      const affected = [
        ...new Set([...paths, ...previous, ...links.callers, ...links.imports]),
      ].filter((f) => modified(f));
      if (opts.file === req.source.file || (!opts.file && delta)) affected.push(req.source.file);
      for (const f of affected) impacts.add(f);
      const missing = paths.filter((f) =>
        f === '.ael' ? !fs.existsSync(path.join(root, f)) : !isLocalFile(root, f),
      );
      const evidence = tests.filter((t) => t.requirementId === id);
      const gaps = findings.filter((f) => f.requirementId === id).map((f) => f.rule);
      const signals: string[] = [];
      if (delta)
        signals.push(delta.weakened ? 'removed or replaced evidence' : `requirement ${delta.kind}`);
      if (affected.some((f) => f !== req.source.file))
        signals.push('review changed implementation, decisions or evidence');
      if (missing.length) signals.push('missing linked files');
      if (evidence.some((e) => !e.ok)) signals.push('test evidence incomplete or failing');
      if (evidence.some((e) => e.matched > 1)) signals.push('multiple test names matched');
      const latest = Math.max(
        ...[req.source.file, ...paths]
          .filter((f) => isLocalFile(root, f))
          .map((f) => fs.statSync(path.join(root, f)).mtimeMs),
      );
      if (evidence.length && reports.some((f) => fs.statSync(path.join(root, f)).mtimeMs < latest))
        signals.push('report predates linked inputs');
      if (!content.bindings.some((b) => b.kind === 'Implementation'))
        signals.push('no explicit implementation');
      if (delta && !affected.some((f) => f !== req.source.file))
        signals.push('spec changed without linked file edits');
      if (!delta && affected.length && !opts.file)
        signals.push('linked file changed without a spec edit');
      const observed = evidence.some((e) => e.status === 'failed')
        ? 'contradicted'
        : evidence.some((e) => e.ok)
          ? 'observed'
          : 'unknown';
      return {
        id,
        source: req.source,
        intent: 'specified',
        observed,
        bindings: content.bindings,
        formal: content.formal,
        waivers: content.waivers,
        tests: evidence,
        inferred: links,
        affected,
        missing,
        gaps,
        signals,
      };
    })
    .filter((r) => matches(r.id));
  const deltas = changes
    .filter((c) => matches(c.id))
    .map((c) => ({
      id: c.id,
      kind: c.kind,
      file: c.file,
      weakened: c.weakened,
      previousFiles: c.before ? dependencies(c.before) : [],
    }));
  if (opts.requirement && !requirements.length && !deltas.length && !proposals.length)
    throw new Error('Unknown requirement: ' + opts.requirement);
  const unbound = inv.sources.filter((f) => !implementations.has(f));
  const backlog = [
    ...requirements
      .filter((r) => r.signals.length || r.gaps.length)
      .map((r) => ({
        target: r.id,
        priority: r.observed === 'contradicted' || r.missing.length ? 1 : 2,
        review: [...r.gaps, ...r.signals].join(', '),
      })),
    ...unbound.map((f) => ({
      target: f,
      priority: edits.has(f) ? 1 : 3,
      review: 'Review behavior and link implementation',
    })),
  ].sort((a, b) => a.priority - b.priority);
  return {
    initialized: fs.existsSync(path.join(root, CONFIG_FILE)),
    policy: config.policy,
    baseline: isLocalFile(root, BASELINE),
    revision: revision(root) ?? null,
    base: revision(root, base) ?? null,
    comparison: opts.file ? 'selected file' : changed ? 'git' : 'unavailable',
    maturity: inv.maturity,
    truncated: inv.truncated,
    formalExecution: 'not run',
    reportRevision: 'unverified',
    receipt: config.receipt
      ? { file: config.receipt, problem: checkReceipt(root, config.testReports) ?? null }
      : null,
    reports: config.testReports,
    activeChanges,
    proposals,
    affectedRequirements: [
      ...new Set([
        ...requirements.filter((r) => r.affected.length).map((r) => r.id),
        ...proposals.filter((p) => p.affected.length).map((p) => p.id),
        ...deltas.map((d) => d.id),
      ]),
    ],
    requirements,
    deltas,
    unbound,
    unmapped: [...edits].filter((f) => !impacts.has(f)).sort(),
    backlog,
    candidates: inv.candidates,
    limits:
      'Inferred imports and names are leads. Confirm intent, review callers and rerun native tests and the gate. Reports do not attest a commit.',
  };
}

export function formatAdoption(command: string, report: ReturnType<typeof adoptionReport>) {
  const lines = [
    `${report.maturity}, ${report.initialized ? report.policy : 'run specify init'}, ${report.comparison} comparison. Formal checks not run.`,
  ];
  for (const r of report.requirements) {
    if (command === 'impact' && !r.affected.length) continue;
    if (command === 'drift' && !r.signals.length && !r.gaps.length) continue;
    lines.push(`${r.id} (${r.observed}) ${[...r.gaps, ...r.signals, ...r.affected].join(', ')}`);
  }
  for (const p of report.proposals)
    if (command !== 'impact' || p.affected.length)
      lines.push(`Proposal ${p.change}: ${p.id} — ${p.affected.join(', ')}`);
  for (const d of report.deltas)
    if (d.kind === 'removed') lines.push(`Removed ${d.id} (${d.previousFiles.join(', ')})`);
  if (report.unmapped.length)
    lines.push('Unmapped changes: ' + report.unmapped.slice(0, 12).join(', '));
  if (report.truncated) lines.push('Partial inventory.');
  lines.push(
    `${report.unbound.length} unbound sources. ${report.candidates.length} inferred leads.`,
  );
  if (command === 'status')
    for (const item of report.backlog.slice(0, 10))
      lines.push(`${item.priority}. ${item.target} — ${item.review}`);
  return [...lines, report.limits].join('\n');
}

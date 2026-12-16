import fs from 'node:fs';
import path from 'node:path';
import { createHash } from 'node:crypto';
import { listActiveChanges, scanSpecMarkdown, type OpenSpecScan } from '../../formal/openspec.js';
import {
  reviewBehaviors,
  fencedBlock,
  outside,
  hasPlaceholder,
  type BehaviorReview,
} from '../../formal/design-review.js';
import { writeOutput } from '../output.js';
import type { CliContext } from '../types.js';

interface Options {
  root?: string;
  area?: string;
  change?: string;
  save: boolean;
  propose: boolean;
  accept?: string;
  decision?: string;
  history: boolean;
  details: boolean;
}
const digest = (value: string) => createHash('sha256').update(value).digest('hex');
function safe(root: string, ...parts: string[]) {
  let file = root;
  for (const part of parts) {
    file = path.join(file, part);
    if (fs.lstatSync(file, { throwIfNoEntry: false })?.isSymbolicLink())
      throw new Error('Symlink in design path: ' + file);
  }
  return file;
}
const read = (file: string) => (fs.existsSync(file) ? fs.readFileSync(file, 'utf8') : '');
function create(file: string, text: string) {
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, text, { flag: 'wx' });
}
function declarations(scan: OpenSpecScan) {
  const bindings = scan.requirements.flatMap((r) =>
    (r.bindingSources ?? []).map((source) => ({ requirementId: r.requirementId, source })),
  );
  return [...scan.references, ...scan.verifies, ...scan.waivers, ...bindings];
}
function links(scan: OpenSpecScan) {
  return declarations(scan)
    .sort((a, b) => a.source.line - b.source.line)
    .map(({ requirementId, source }) => ({ requirementId, line: source.text }));
}

// Evidence may evolve after acceptance. Preserve section membership, order and all other text.
function behaviorText(text: string, scan: OpenSpecScan) {
  const evidence = new Set(declarations(scan).map((l) => l.source.line));
  return text
    .split(/\r?\n/)
    .filter((line, i) => !evidence.has(i + 1) && line.trim())
    .join('\n');
}

function inspect(text: string, area: string, base: OpenSpecScan) {
  const draft = scanSpecMarkdown(text, area, 'draft.md');
  const behaviors = reviewBehaviors(base, draft);
  const concerns = behaviors.flatMap((b) => b.concerns.map((c) => b.requirementId + ' — ' + c));
  if (!behaviors.length) concerns.push('Add a requirement and scenario.');
  if (new Set(draft.requirementIds).size !== draft.requirementIds.length)
    concerns.push('Duplicate requirement.');
  if (links(draft).length)
    concerns.push('Keep Formal, Verify and binding links in the implementation delta.');
  const lines = text.split('\n');
  const start = (draft.requirements[0]?.source.line ?? lines.length + 1) - 1;
  const visible = outside(text).split('\n');
  for (const row of behaviors) {
    const blocks = row.current.match(fencedBlock) ?? [];
    if (
      JSON.stringify(blocks) !== JSON.stringify(row.previous?.match(fencedBlock) ?? []) ||
      /^\s*(?:```|~~~)/m.test(outside(row.current))
    )
      concerns.push('Preserve existing code blocks unchanged. Use native OpenSpec to change them.');
  }
  const context = lines.slice(0, start).join('\n').trim();
  if (/^##\s+(?:Open questions|Assumptions)\b/im.test(context))
    concerns.push('Resolve open questions and assumptions, then remove their headings.');
  if (
    /^## (?:ADDED|MODIFIED|REMOVED|RENAMED)\b/im.test(outside(text)) ||
    /^### /m.test(context) ||
    visible.some(
      (line) => /^###\s*requirement:/i.test(line.trim()) && !/^### Requirement: \S/.test(line),
    ) ||
    visible
      .slice(start)
      .some((line) => /^#{1,3}\s/.test(line) && !/^### Requirement: \S/.test(line))
  )
    concerns.push('Use only ### Requirement: headings after the design context.');
  if (hasPlaceholder(context)) concerns.push('Resolve placeholders.');
  return { context, behaviors, concerns };
}

function delta(rows: BehaviorReview[], base: OpenSpecScan) {
  const parts: string[] = [];
  for (const kind of ['added', 'modified']) {
    const group = rows.filter((r) => r.kind === kind);
    if (!group.length) continue;
    parts.push('## ' + kind.toUpperCase() + ' Requirements');
    for (const row of group) {
      const evidence = links(base)
        .filter((l) => l.requirementId === row.requirementId)
        .map((l) => l.line);
      parts.push(
        [
          '### Requirement: ' + row.requirementId.slice(row.requirementId.indexOf('/') + 1),
          row.current,
          evidence.join('\n'),
        ]
          .filter(Boolean)
          .join('\n\n'),
      );
    }
  }
  return parts.join('\n\n') + '\n';
}

function render(rows: BehaviorReview[]) {
  return rows
    .map((row) =>
      [
        '### ' + row.requirementId + ' (' + row.kind + ')',
        ...(row.kind === 'modified' ? ['Before', row.previous, 'After'] : []),
        row.current,
      ].join('\n\n'),
    )
    .join('\n\n');
}

export function design(o: Options, ctx: CliContext): number {
  const root = fs.realpathSync(o.root ?? '.');

  const { area, change } = o;
  const slug = /^[a-z0-9][a-z0-9_-]*$/;
  if (!area || !slug.test(area) || (change && (!slug.test(change) || change === 'archive')))
    throw new Error('Use --area and optional --change with lowercase slugs.');
  if ((o.save || o.propose || o.accept || o.decision) && !change)
    throw new Error('Writes require --change.');
  if (
    Boolean(o.accept) !== Boolean(o.decision) ||
    (o.accept && (o.save || o.propose || !o.decision?.trim() || /[\r\n]/.test(o.decision)))
  )
    throw new Error('Use --accept <revision> with --decision <single line> only.');
  if (!change || !(o.save || o.propose || o.accept)) return runDesign(o, ctx, root, area);
  // Serialize writers across changes so two agents cannot accept overlapping deltas.
  const input = o.save ? fs.readFileSync(0, 'utf8').replaceAll('\r\n', '\n').trim() : undefined;
  const lock = safe(root, 'openspec', '.specify-design.lock');
  try {
    create(lock, JSON.stringify({ pid: process.pid, started: new Date().toISOString() }));
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === 'EEXIST')
      throw new Error(
        'Design write locked. Check PID and time in ' +
          lock +
          ' and remove it only if the writer has stopped.',
      );
    throw error;
  }
  try {
    return runDesign(o, ctx, root, area, input);
  } finally {
    fs.unlinkSync(lock);
  }
}

function runDesign(
  o: Options,
  ctx: CliContext,
  root: string,
  area: string,
  input?: string,
): number {
  const { change } = o;
  const main = safe(root, 'openspec', 'specs', area, 'spec.md');
  const original = read(main);
  const base = scanSpecMarkdown(original, area, main);
  const baseline = digest(original);
  const dir = ['openspec', 'changes', change ?? ''];
  const output = safe(root, ...dir, 'specs', area, 'spec.md');
  const folder = safe(root, ...dir, 'iterations', area);
  const history: { stage: string; baseline: string; text: string }[] = [];
  if (change && fs.existsSync(folder)) {
    for (const name of fs
      .readdirSync(folder)
      .filter((n) => /^\d+\.md$/.test(n))
      .sort()) {
      const raw = read(safe(folder, name));
      const match = /^<!-- specify (exploring|proposed) ([a-f0-9]{64}) -->\n/.exec(raw);
      if (!match) throw new Error('Invalid design revision ' + name);
      history.push({ stage: match[1], baseline: match[2], text: raw.slice(match[0].length) });
    }
  }
  const last = history.at(-1);
  const record = safe(folder, 'accepted.json');
  let published = change ? read(output) : '';
  if (change && fs.existsSync(record) && !published)
    throw new Error('Missing accepted delta. Restore the change from version control.');
  if (change && fs.existsSync(output) && (o.save || o.propose))
    throw new Error('Change already has a delta. Edit evidence there or start a new change.');
  if (o.save || o.propose) {
    const text = o.save ? input : last?.text?.trim();
    if (!text) throw new Error('Provide Markdown on stdin with --save.');
    const stage = o.propose ? 'proposed' : 'exploring';
    const { concerns, behaviors } = inspect(text, area, base);
    if (o.propose && concerns.length) throw new Error(concerns.join('\n'));
    if (o.propose && behaviors.every((b) => b.kind === 'unchanged'))
      throw new Error('No behavior changes.');
    const file = safe(folder, String(history.length + 1).padStart(6, '0') + '.md');
    create(file, '<!-- specify ' + stage + ' ' + baseline + ' -->\n' + text + '\n');
    history.push({ stage, baseline, text: text + '\n' });
  }
  const current = history.at(-1);
  const revision = digest(JSON.stringify([area, change, history.length, current]));
  const changedBase = !!current && current.baseline !== baseline;
  const refresh = digest(JSON.stringify([revision, baseline]));
  const renewal = safe(folder, 'accepted-' + refresh + '.json');
  const previousDecision = change && fs.existsSync(record) ? JSON.parse(read(record)) : undefined;
  const renewed =
    published && changedBase && fs.existsSync(renewal) ? JSON.parse(read(renewal)) : undefined;
  const stale = changedBase && renewed?.revision !== refresh;
  const snapshot = inspect(current?.text ?? '', area, base);
  const expected = delta(snapshot.behaviors, base);
  const sameBehavior =
    !!published &&
    previousDecision?.revision === revision &&
    behaviorText(published, scanSpecMarkdown(published, area, output)) ===
      behaviorText(expected, scanSpecMarkdown(expected, area, output));
  const canRefresh = sameBehavior && stale;
  if (o.accept && o.decision) {
    if (published && !canRefresh)
      throw new Error('Change already has a delta. Edit evidence there or start a new change.');
    if (
      !current ||
      current.stage !== 'proposed' ||
      (canRefresh ? refresh !== o.accept : stale || revision !== o.accept) ||
      snapshot.concerns.length
    )
      throw new Error('Review and propose the latest behavior before accepting.');
    for (const other of listActiveChanges(root)) {
      if (other === change) continue;
      const file = safe(root, 'openspec', 'changes', other, 'specs', area, 'spec.md');
      // Native rename and removal entries can be list items rather than headings.
      const normalized = read(file)
        .split('\n')
        .map((line) =>
          line
            .trim()
            .replace(/^[-*+]\s+/, '')
            .replace(/^(?:FROM|TO):\s*/i, '')
            .replace(/^`(.*)`$/, '$1')
            .replace(/^###\s*requirement:/i, '### Requirement:'),
        )
        .join('\n');
      const active = scanSpecMarkdown(normalized, area, file);
      const ids = new Set([...active.requirementIds, ...active.removedIds]);
      if (snapshot.behaviors.some((b) => ids.has(b.requirementId)))
        throw new Error('Overlapping change: ' + other);
    }
    if (canRefresh) {
      if (read(main) !== original || read(output) !== published)
        throw new Error('Change moved during review.');
      create(
        renewal,
        JSON.stringify({ revision: refresh, decision: o.decision.trim() }, null, 2) + '\n',
      );
      return runDesign({ ...o, accept: undefined, decision: undefined }, ctx, root, area);
    }
    published = expected;
    if (read(main) !== original) throw new Error('Baseline changed during acceptance.');
    fs.mkdirSync(path.dirname(path.dirname(main)), { recursive: true });
    create(record, JSON.stringify({ revision, decision: o.decision.trim() }, null, 2) + '\n');
    try {
      create(output, published);
    } catch (error) {
      fs.unlinkSync(record);
      throw error;
    }
  }
  const view = published ? scanSpecMarkdown(published, area, output) : base;
  const accepted = change && fs.existsSync(record) ? JSON.parse(read(record)) : undefined;
  let stage = current?.stage ?? 'main';
  if (published) {
    const agrees = (sameBehavior || !!o.accept) && typeof accepted?.decision === 'string' && !stale;
    stage = agrees ? 'accepted' : 'active';
  }
  const draft = !!current && !published;
  const behaviors = draft ? snapshot.behaviors : reviewBehaviors(base, view);
  const concerns = draft ? snapshot.concerns : [];
  const context = draft || stage === 'accepted' ? snapshot.context : '';
  const decision = stage === 'accepted' ? (renewed ?? accepted).decision : undefined;
  const iterations = history.map((entry, index) => {
    const earlier = index ? scanSpecMarkdown(history[index - 1].text, area, 'previous.md') : base;
    const now = scanSpecMarkdown(entry.text, area, 'draft.md');
    return {
      omitted: index ? earlier.requirementIds.filter((id) => !now.requirementIds.includes(id)) : [],
      iteration: index + 1,
      stage: entry.stage,
      context: inspect(entry.text, area, base).context,
      behaviors: reviewBehaviors(earlier, now),
    };
  });
  const omitted = draft ? iterations.at(-1)?.omitted : undefined;
  const previous = iterations.length > 1 && draft ? iterations.at(-1)?.behaviors : undefined;
  const evidence = o.details ? links(view) : undefined;
  const report = {
    area,
    change,
    stage,
    decision,
    context,
    behaviors,
    concerns,
    revision: draft ? revision : canRefresh ? refresh : undefined,
    stale,
    previousDecision: stale ? previousDecision?.decision : undefined,
    previous,
    omitted,
    iterations: o.history ? iterations : undefined,
    evidence,
  };
  const human = [
    '# ' + area + ' — ' + stage,
    context,
    decision && 'Decision — ' + decision,
    render(behaviors),
    ...concerns,
    report.stale &&
      (draft
        ? 'Baseline changed. Re-propose before accepting.'
        : canRefresh
          ? 'Baseline changed. Review again before accepting this revision.'
          : 'Baseline and delta diverged. Reconcile in OpenSpec.'),
    report.previousDecision && 'Previous decision — ' + report.previousDecision,
    report.revision && 'Revision ' + report.revision,
    omitted?.length && 'Dropped from draft only — ' + omitted.join(', '),
    previous?.some((b) => b.kind !== 'unchanged') &&
      '## Since last iteration\n\n' + render(previous.filter((b) => b.kind !== 'unchanged')),
    o.history &&
      iterations
        .map(
          (i) =>
            '## Iteration ' +
            i.iteration +
            ' — ' +
            i.stage +
            '\n\n' +
            i.context +
            '\n\n' +
            render(i.behaviors),
        )
        .join('\n\n'),
    evidence &&
      '## Declared evidence (unchecked)\n\n' +
        evidence.map((e) => e.requirementId + ' ' + e.line).join('\n'),
  ]
    .filter(Boolean)
    .join('\n\n');
  writeOutput(!ctx.fields && ['text', 'markdown'].includes(ctx.outputFormat) ? human : report, ctx);
  return 0;
}

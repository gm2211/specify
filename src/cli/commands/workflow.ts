import fs from 'node:fs';
import path from 'node:path';
import { guideReport, renderWorkflow } from '../guidance.js';
import { adoptionReport, formatAdoption } from '../../formal/adoption.js';
import { inventory as projectInventory, formatInventory } from '../../formal/inventory.js';
import { capture, template } from '../../formal/capture.js';
import { discover, type Discovery } from '../../formal/discovery.js';
import { impact, type Impact } from '../../formal/drift.js';
import { investigate, status, steps } from '../../formal/investigation.js';
import { walkthrough } from '../../formal/walkthrough.js';
import { writeOutput } from '../output.js';
import type { CliContext } from '../types.js';

function inventoryText(data: Discovery) {
  return [
    'Candidate observations only. Confirm intent before treating them as requirements.',
    data.languages.map((l) => l.name + ' ' + l.files).join(', '),
    ...data.files.map((f) => f.kind + ' ' + f.path),
    ...data.deleted.map((file) => 'deleted ' + file),
    ...data.candidates.map((c) => `${c.path}:${c.line} ${c.evidence} — ${c.falsification}`),
    ...(data.truncated ? ['Partial inventory. Narrow --area or use --deep.'] : []),
  ].join('\n');
}

function driftText(data: Impact) {
  return [
    data.reason ?? 'Review against ' + data.base,
    ...data.requirements.flatMap((r) =>
      r.changes.map((c) => [c.severity, r.requirementId, c.kind, c.path].join(' ')),
    ),
    ...data.unmappedFiles.map((f) => 'unmapped ' + f),
  ].join('\n');
}

function statusText(state: ReturnType<typeof status>) {
  return [
    state.scope,
    'Active changes: ' + (state.changes.join(', ') || 'none'),
    ...state.requirements.flatMap((r) => [
      r.requirementId,
      ...r.tests.map((t) => '  ' + t.status + ' ' + (t.test ?? t.message)),
      ...r.links.map((l) => l.source.text),
      ...(r.waivers?.map((w) => w.source.text) ?? []),
      ...r.gaps,
    ]),
    ...(state.requirements.length
      ? []
      : ['No matching requirements. Start with a concrete example and a counterexample.']),
  ].join('\n');
}

export function workflow(name: string, options: Map<string, string>, ctx: CliContext) {
  const root = path.resolve(options.get('--root') ?? '.');
  const base = options.get('--base');
  const scope = {
    base,
    area: options.get('--area'),
    changed: options.has('--changed') || base !== undefined,
    deep: options.has('--deep'),
  };
  const focus = {
    requirement: options.get('--requirement'),
    report: options.get('--test-report'),
    change: options.get('--change'),
  };
  const show = (data: unknown, human: string) => {
    writeOutput(
      !ctx.fields && (ctx.outputFormat === 'text' || ctx.outputFormat === 'markdown')
        ? human
        : data,
      ctx,
    );
    return 0;
  };
  if (name === 'guide') {
    const guide = guideReport();
    const project = projectInventory(root);
    const observation = {
      maturity: project.maturity,
      languages: project.languages,
      existing: project.existing,
      partial: project.truncated,
    };
    return show(
      { ...guide, project: observation, steps: [...guide.steps, ...steps], template },
      renderWorkflow(guide) +
        '\n\nProject: ' +
        observation.maturity +
        '\n\n' +
        steps.join('\n\n') +
        '\n\nfinding.json\n' +
        JSON.stringify(template, null, 2),
    );
  }
  if (!fs.statSync(root).isDirectory()) throw new Error('Expected a project directory');
  if (name === 'capture') {
    const input = options.get('--input');
    if (!input) throw new Error('Specify --input finding.json');
    if (!fs.lstatSync(path.resolve(root, input)).isFile())
      throw new Error('Expected a regular JSON finding file');
    const result = capture(
      root,
      JSON.parse(fs.readFileSync(path.resolve(root, input), 'utf8')),
      options.has('--write'),
    );
    return show(
      result,
      [
        result.written ? 'Wrote ' + result.spec : 'Preview only',
        result.proposal,
        result.delta,
        result.review,
      ].join('\n'),
    );
  }
  if (name === 'discover') {
    const data = discover(root, scope);
    if (scope.area || scope.changed) return show(data, inventoryText(data));
    const inventory = projectInventory(root);
    return show(
      {
        ...data,
        inventory,
        maturity: inventory.maturity,
        subsystems: inventory.subsystems,
        truncated: inventory.truncated || data.truncated,
      },
      formatInventory(inventory) + '\n' + inventoryText(data),
    );
  }
  if (name === 'drift') {
    const data = impact(root, base);
    const adoption = adoptionReport(root, { base, requirement: focus.requirement });
    const requirements = data.requirements
      .filter((row) => !focus.requirement || row.requirementId === focus.requirement)
      .map((row) => ({ ...adoption.requirements.find((r) => r.id === row.requirementId), ...row }));
    const drift = { ...data, requirements, affectedIds: requirements.map((r) => r.requirementId) };
    return show(
      { ...adoption, ...drift, adoption },
      driftText(drift) + '\n' + formatAdoption(name, adoption),
    );
  }
  const state = status(root, focus);
  if (name === 'status') {
    const adoption = adoptionReport(root, { base, ...focus });
    const requirements = state.requirements.map((row) => ({
      ...adoption.requirements.find((r) => r.id === row.requirementId),
      ...row,
    }));
    return show(
      { ...adoption, ...state, requirements },
      statusText(state) + '\n' + formatAdoption(name, adoption),
    );
  }
  const inventory = discover(root, scope);
  const result = investigate(
    state,
    inventory,
    impact(root, inventory.scope.comparisonCommit, focus.change),
    focus,
  );
  if (options.has('--walkthrough')) {
    const brief = walkthrough(result);
    const { instructions, ...evidence } = brief;
    // Fence repository text as data even if a requirement contains Markdown fences.
    const data = JSON.stringify(evidence, null, 2).replaceAll('`', '\\u0060');
    return show(
      brief,
      [
        '# HTML walkthrough brief',
        ...instructions,
        '## Project evidence',
        '```json\n' + data + '\n```',
      ].join('\n\n'),
    );
  }
  return show(
    result,
    [
      ...result.requirements.map((r) => r.requirementId + ' — ' + r.action),
      statusText(result),
      driftText(result.drift),
      inventoryText(result.inventory),
      ...steps,
    ].join('\n'),
  );
}

import type { GateSummary } from './gate.js';
import type { FormalCheckResult, FormalCheckSummary } from './types.js';

function boundary(summary: FormalCheckSummary | GateSummary): string {
  const tools = new Set(summary.results.map(({ check }) => check?.tool));
  const limits: string[] = [];
  if (tools.has('quint') || tools.has('lean'))
    limits.push('Model results cover the linked properties only.');
  if (tools.has('lemmascript')) limits.push('LemmaScript covers checked TypeScript contracts.');
  if (tools.has('verus')) limits.push('Verus covers checked Rust contracts.');
  if (summary.results.some(({ outcome }) => outcome.sandboxed === false))
    limits.push('Local Lean comparison ran without sandboxing.');
  if (tools.has('ael')) limits.push('AEL checks declared architecture.');
  if (!limits.length) return 'No model, Rust or architecture check ran.';
  return [
    ...limits,
    'These results do not certify the whole application or its English requirements.',
  ].join(' ');
}

/** Render the requirement → result table shown for text and markdown output. */
export function formatReport(summary: FormalCheckSummary): string {
  const header = ['Requirement', 'Check', 'Expect', 'Result', ''];
  const rows = summary.results.map((result) => [
    result.requirementId,
    describeCheck(result),
    result.check?.expect ?? '-',
    result.outcome.status,
    result.ok ? '✓' : '✗',
  ]);
  const lines = [row(header), row(header.map(() => '---')), ...rows.map((cells) => row(cells))];

  lines.push(...problemLines(summary.results));
  if (summary.unlinkedRequirementIds.length) {
    lines.push(
      '',
      `Requirements without a Formal line (${summary.unlinkedRequirementIds.length}):`,
    );
    for (const id of summary.unlinkedRequirementIds) lines.push(`- ${id}`);
  }
  if (summary.waivers.length) {
    lines.push('', `Requirements waived with "Formal: none" (${summary.waivers.length}).`);
  }
  lines.push(
    '',
    summary.results.length
      ? `${summary.totals.ok}/${summary.totals.checks} checks as expected. ${boundary(summary)}`
      : 'No Formal lines found under any OpenSpec requirement.',
  );
  return lines.join('\n');
}

/** Failed checks with their source line and, when the tool printed one, the counterexample. */
function problemLines(results: FormalCheckResult[]): string[] {
  const problems = results.filter((result) => !result.ok);
  if (!problems.length) return [];
  const lines = ['', 'Not as expected:'];
  for (const result of problems) {
    const where = `${result.source.file}:${result.source.line}`;
    lines.push(`- ${result.requirementId} (${where}): ${explain(result)}`);
    if (result.outcome.trace && result.check?.expect === 'holds') {
      lines.push('', ...result.outcome.trace.split('\n').map((line) => `      ${line}`), '');
    }
  }
  return lines;
}

/** Render the gate verdict: one row per requirement, then every reason the gate is closed. */
export function formatGate(summary: GateSummary): string {
  const ts = summary.results.some(({ check }) => check?.tool === 'lemmascript');
  const mutation = summary.results.some(({ check }) => check?.tool === 'verus' && check.mutation);
  const rust = summary.results.some(({ check }) => check?.tool === 'verus');
  const ael = summary.results.some(({ check }) => check?.tool === 'ael');
  const header = [
    'Requirement',
    'Model',
    'Before model',
    ...(ts ? ['LemmaScript (TypeScript)'] : []),
    ...(mutation ? ['Verus mutant'] : []),
    ...(rust ? ['Verus (Rust)'] : []),
    ...(ael ? ['AEL (architecture)'] : []),
    'Test',
  ];
  const lines = [
    row(header),
    row(header.map(() => '---')),
    ...summary.matrix.map((entry) =>
      row([
        entry.requirementId,
        entry.model,
        entry.before,
        ...(ts ? [entry.typescript ?? '-'] : []),
        ...(mutation ? [entry.mutation ?? '-'] : []),
        ...(rust ? [entry.rust ?? '-'] : []),
        ...(ael ? [entry.architecture ?? '-'] : []),
        entry.test,
      ]),
    ),
  ];
  lines.push(...problemLines(summary.results));
  if (summary.evidence.length) lines.push('', 'Native evidence');
  for (const entry of summary.evidence) {
    lines.push(
      `- ${entry.requirementId} · ${entry.kind} (${entry.scope}) ${entry.valid ? '✓' : '✗'} ${entry.detail}`,
    );
  }
  const uncovered = summary.lock.weakenings.filter((weakening) => !weakening.covered);
  const covered = summary.lock.weakenings.length - uncovered.length;
  if (covered) {
    lines.push('', `${covered} property changes are covered by an OpenSpec change proposal.`);
  }
  if (summary.failures.length) {
    lines.push('', `Gate closed (${summary.failures.length}):`);
    for (const failure of summary.failures) lines.push(`- ${failure}`);
  }
  if (summary.warnings.length) {
    lines.push('', `Warnings (${summary.warnings.length}, policy ${summary.policy}):`);
    for (const warning of summary.warnings) lines.push(`- ${warning}`);
  }
  const count = summary.totals.checks
    ? `${summary.totals.ok}/${summary.totals.checks} checks as expected`
    : 'no checks selected';
  const skipped = summary.skippedChecks
    ? `, ${summary.skippedChecks} unchanged checks skipped`
    : '';
  const cached = summary.cachedChecks ? `, ${summary.cachedChecks} reused from the cache` : '';
  lines.push(
    '',
    `${summary.valid ? 'Gate open' : 'Gate closed'}: ${count}${skipped}${cached}, ${summary.waivers.length} waived, policy ${summary.policy}. ${boundary(summary)}`,
  );
  return lines.join('\n');
}

function describeCheck(result: FormalCheckResult): string {
  const check = result.check;
  if (!check) return 'invalid Formal line';
  if (check.tool === 'verus' && check.mutation)
    return 'verus ' + check.file + ' mutant ' + check.mutation;
  if (check.tool === 'lean' && check.challenge)
    return 'lean comparator ' + check.property + (check.witness ? ' + ' + check.witness : '');
  if (check.tool === 'lean') return `lean ${check.property}`;
  if (check.tool !== 'quint') return `${check.tool} ${check.file}`;
  const backend = check.mode === 'simulate' ? 'simulate' : check.backend;
  const main = check.main ? ` in ${check.main}` : '';
  return `quint ${check.property}${main} (${check.kind}, ${backend})`;
}

function explain(result: FormalCheckResult): string {
  const { outcome, check } = result;
  if (check && (outcome.status === 'holds' || outcome.status === 'fails')) {
    if (check.tool === 'verus' && check.mutation) return 'Verus accepted the mutant';
    return check.expect === 'fails'
      ? 'expected a counterexample, but the property holds; the "before" model no longer shows the bug'
      : (outcome.message ?? 'property does not hold');
  }
  return outcome.message ?? outcome.status;
}

function row(cells: string[]): string {
  return `| ${cells.map((cell) => cell.replaceAll('|', '\\|')).join(' | ')} |`;
}

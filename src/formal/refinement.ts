import { createHash } from 'node:crypto';
import { readFileSync, realpathSync } from 'node:fs';
import { boundFile } from './bindings.js';
import { listActiveChanges, scanOpenSpec } from './openspec.js';

interface Case {
  requirement: string;
  input: unknown;
  output: unknown;
}

export interface RefinementResult {
  scope: 'finite-cases-only';
  valid: boolean;
  matched: number;
  total: number;
  witnesses: Case[];
  counterexamples: Array<{
    requirement: string;
    input: unknown;
    expected: unknown;
    actual?: unknown;
  }>;
  failures: string[];
}

function readInput(root: string, file: string): Buffer {
  return readFileSync(boundFile(root, file));
}

function digest(bytes: Buffer): string {
  return createHash('sha256').update(bytes).digest('hex');
}

function record(value: unknown, label: string): Record<string, unknown> {
  if (!value || typeof value !== 'object' || Array.isArray(value)) {
    throw new Error('Expected a JSON object for ' + label);
  }
  return value as Record<string, unknown>;
}

function paths(value: unknown, label: string): string[] {
  if (
    !Array.isArray(value) ||
    !value.length ||
    value.some((v) => typeof v !== 'string' || !v.trim())
  ) {
    throw new Error('Expected a nonempty list of ' + label);
  }
  return value as string[];
}

// JSON object key order is immaterial. Preserve array order and reject imprecise large integers.
function key(value: unknown): string {
  if (
    typeof value === 'number' &&
    (!Number.isFinite(value) || (Number.isInteger(value) && !Number.isSafeInteger(value)))
  ) {
    throw new TypeError('Use strings for numbers outside the safe JSON range');
  }
  if (Array.isArray(value)) return '[' + value.map((v) => key(v)).join(',') + ']';
  if (value && typeof value === 'object') {
    const fields = Object.entries(value).sort(([a], [b]) => (a < b ? -1 : a === b ? 0 : 1));
    return '{' + fields.map(([k, v]) => JSON.stringify(k) + ':' + key(v)).join(',') + '}';
  }
  return JSON.stringify(value);
}

function indexCases(
  rows: unknown,
  field: 'expected' | 'actual',
  known: Set<string>,
  selected?: string,
): Map<string, Case> {
  if (!Array.isArray(rows)) throw new Error('Expected a list of ' + field + ' cases');
  const index = new Map<string, Case>();
  for (const row of rows) {
    const entry = record(row, field);
    const { requirement, input } = entry;
    if (typeof requirement !== 'string' || !known.has(requirement))
      throw new Error('Unknown OpenSpec requirement: ' + String(requirement));
    if (
      !Object.hasOwn(entry, 'input') ||
      !Object.hasOwn(entry, field) ||
      Object.keys(entry).length !== 3
    ) {
      throw new Error('Expected exactly requirement, input and ' + field + ' for ' + requirement);
    }
    const id = key([requirement, input]);
    if (index.has(id)) throw new Error('Duplicate ' + field + ' input: ' + id);
    index.set(id, { requirement, input, output: entry[field] });
  }
  if (selected === undefined) return index;
  return new Map([...index].filter(([, row]) => row.requirement === selected));
}

function validateFiles(root: string, contract: Record<string, unknown>, reported: unknown): void {
  const files = record(reported, 'files');
  const expected = [
    ...paths(contract.sources, 'sources'),
    ...paths(contract.artifacts, 'artifacts'),
  ];
  if (new Set(expected).size !== expected.length || Object.keys(files).length !== expected.length) {
    throw new Error('Source and artifact inventories must be complete and unique');
  }
  for (const file of expected) {
    if (files[file] !== digest(readInput(root, file)))
      throw new Error('Missing or stale SHA-256 for ' + file);
  }
}

function compare(
  result: RefinementResult,
  expected: Map<string, Case>,
  actual: Map<string, Case>,
): void {
  const seen = new Set<string>();
  result.total = expected.size;
  for (const [id, item] of expected) {
    const observation = actual.get(id);
    if (observation && key(item.output) === key(observation.output)) {
      result.matched++;
      if (!seen.has(item.requirement)) result.witnesses.push(observation);
      seen.add(item.requirement);
      continue;
    }
    result.counterexamples.push({
      requirement: item.requirement,
      input: item.input,
      expected: item.output,
      ...(observation ? { actual: observation.output } : {}),
    });
    const observed = observation ? 'observed ' + key(observation.output) : 'missing observation';
    result.failures.push(id + ' expected ' + key(item.output) + ', ' + observed);
  }
  for (const id of actual.keys())
    if (!expected.has(id)) result.failures.push('Undeclared input: ' + id);
}

/** Compare externally collected, content-bound observations. Never execute the report producer. */
export function checkRefinement(
  root: string,
  report = 'reports/refinement.json',
  contract = 'formal/refinement.json',
  requirement?: string,
): RefinementResult {
  const result: RefinementResult = {
    scope: 'finite-cases-only',
    valid: false,
    matched: 0,
    total: 0,
    witnesses: [],
    counterexamples: [],
    failures: [],
  };
  try {
    const base = realpathSync(root);
    const bytes = readInput(base, contract);
    const spec = record(JSON.parse(bytes.toString('utf8')), contract);
    const observed = record(JSON.parse(readInput(base, report).toString('utf8')), report);
    if (spec.version !== 1 || observed.version !== 1)
      throw new Error('Expected refinement format version 1');
    if (observed.contractSha256 !== digest(bytes))
      throw new Error('Missing or stale contract SHA-256');
    validateFiles(base, spec, observed.files);
    const known = new Set([
      ...scanOpenSpec(base).requirementIds,
      ...listActiveChanges(base).flatMap((change) => scanOpenSpec(base, change).requirementIds),
    ]);
    const expected = indexCases(spec.cases, 'expected', known, requirement);
    if (!expected.size)
      throw new Error('No approved cases for ' + (requirement ?? 'this contract'));
    compare(result, expected, indexCases(observed.observations, 'actual', known, requirement));
    result.valid = !result.failures.length;
  } catch (error) {
    result.failures.push(error instanceof Error ? error.message : String(error));
  }
  return result;
}

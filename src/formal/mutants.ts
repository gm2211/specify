import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { boundFile } from './bindings.js';
import { isDeepStrictEqual } from 'node:util';

type Fields = Record<string, unknown>;
interface Mutation {
  id: string;
  requirement: string;
  case: string;
  expected: Fields;
  violation: Fields;
}

interface MutationResult {
  id: string;
  requirement: string;
  case: string;
  status: 'killed' | 'survived' | 'inconclusive';
  message?: string;
}

export interface MutationReport {
  scope: 'mutation-evidence';
  valid: boolean;
  results: MutationResult[];
  message?: string;
}

function fields(data: unknown, context: string): Fields {
  if (data === null || typeof data !== 'object' || Array.isArray(data) || !Object.keys(data).length)
    throw new Error(context + ' must be a nonempty JSON object');
  return data as Fields;
}

function name(value: unknown, context: string): string {
  if (typeof value !== 'string' || !value.trim() || value !== value.trim())
    throw new Error(context + ' must be a nonempty, trimmed string');
  return value;
}

function bytes(root: string, file: string): Buffer {
  return readFileSync(boundFile(root, file));
}

function sha256(data: Buffer): string {
  return createHash('sha256').update(data).digest('hex');
}

function parse(data: Buffer, key: 'mutants' | 'results') {
  // Keep malformed report contents out of logs.
  let parsed: unknown;
  try {
    parsed = JSON.parse(data.toString('utf8'));
  } catch {
    throw new Error('Invalid JSON for ' + key);
  }
  const record = fields(parsed, key);
  const rows = record[key];
  if (record.version !== 1 || !Array.isArray(rows) || !rows.length)
    throw new Error('Expected version 1 and nonempty ' + key);
  const entries = new Map<string, Fields>();
  for (const row of rows) {
    const entry = fields(row, key);
    const id = name(entry.id, 'Mutation id');
    if (entries.has(id)) throw new Error('Duplicate ' + key + ' id: ' + id);
    entries.set(id, entry);
  }
  return { record, entries };
}

function inventory(root: string, file: string) {
  const data = bytes(root, file);
  const { record, entries } = parse(data, 'mutants');
  if (!Array.isArray(record.inputs) || !record.inputs.length)
    throw new Error('Mutation plan needs at least one input');
  const paths = record.inputs.map((item) => name(item, 'Mutation input'));
  if (new Set(paths).size !== paths.length) throw new Error('Duplicate mutation input');
  const inputs = Object.fromEntries(paths.map((input) => [input, sha256(bytes(root, input))]));
  const mutants = Array.from(entries, ([id, row]): Mutation => {
    const requirement = name(row.requirement, 'Mutation requirement');
    const witness = name(row.case, 'Mutation case');
    const expected = fields(row.expected, 'Expected observation');
    const violation = fields(row.violation, 'Violation');
    if (isDeepStrictEqual(expected, violation))
      throw new Error('Expected and forbidden observations coincide for ' + id);
    return { id, requirement, case: witness, expected, violation };
  });
  return { inputs, planSha256: sha256(data), mutants };
}

/** Only a completed observation can be compared to a reviewed expectation. */
function value(observation: unknown): unknown {
  if (!observation || typeof observation !== 'object' || Array.isArray(observation)) return;
  const row = observation as Fields;
  return row.status === 'completed' && Object.keys(row).length === 2 ? row.value : undefined;
}

function judge(plan: Mutation, row?: Fields): MutationResult {
  const { id, requirement, case: witness } = plan;
  const identity = { id, requirement, case: witness };
  const inconclusive = (message: string): MutationResult => ({
    ...identity,
    status: 'inconclusive',
    message,
  });
  if (!row || row.case !== witness) return inconclusive('Missing result for the required case');
  if (!isDeepStrictEqual(value(row.baseline), plan.expected))
    return inconclusive('Baseline failed or differed from the expected observation');
  const actual = value(row.mutant);
  if (isDeepStrictEqual(actual, plan.expected))
    return {
      ...identity,
      status: 'survived',
      message: 'Mutation preserved the tested observation',
    };
  if (!isDeepStrictEqual(actual, plan.violation))
    return inconclusive('Mutant did not exhibit the predicted violation');
  return { ...identity, status: 'killed' };
}

/** Classify a native harness's observations. Never run a command from a plan or report. */
export function checkMutations(
  root: string,
  report: string,
  plan: string,
  requirement?: string,
): MutationReport {
  const scope = 'mutation-evidence';
  try {
    const { inputs, planSha256, mutants } = inventory(root, plan);
    const { record, entries } = parse(bytes(root, report), 'results');
    if (record.planSha256 !== planSha256 || !isDeepStrictEqual(record.inputs, inputs))
      throw new Error('Stale mutation evidence: plan or input digest mismatch');
    const ids = new Set(mutants.map((m) => m.id));
    for (const id of entries.keys()) if (!ids.has(id)) throw new Error('Unplanned mutation: ' + id);
    const selected = mutants.filter(
      (m) => requirement === undefined || m.requirement === requirement,
    );
    if (!selected.length) throw new Error('No planned mutations for ' + requirement);
    const results = selected.map((m) => judge(m, entries.get(m.id)));
    const failed = results.filter((item) => item.status !== 'killed');
    return {
      scope,
      valid: !failed.length,
      results,
      ...(failed.length ? { message: failed.map((m) => m.id + ' ' + m.status).join(', ') } : {}),
    };
  } catch (error) {
    return {
      scope,
      valid: false,
      results: [],
      message: error instanceof Error ? error.message : 'Invalid mutation evidence',
    };
  }
}

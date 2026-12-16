import { readFileSync } from 'node:fs';
import { boundFile } from './bindings.js';

type Scalar = string | number | boolean | null;
type Fields = Record<string, Scalar>;
interface Subject {
  requirement: string;
  operation: string;
}
interface Event extends Subject {
  line: number;
  trace?: string;
  given: Fields;
  observed: Fields;
}
interface Rule extends Subject {
  when: Fields;
  expect: Fields;
  forbid: Fields;
  same: Record<string, string>;
}
interface Failure {
  line?: number;
  rule?: number;
  message: string;
}
interface Candidate extends Subject {
  when?: Fields;
  expect?: Fields;
  same?: Record<string, string>;
  support: number;
  total: number;
}

function read(root: string, file: string): string {
  return readFileSync(boundFile(root, file), 'utf8');
}

function parse(text: string, at: string): unknown {
  try {
    return JSON.parse(text);
  } catch {
    throw new Error('Invalid JSON at ' + at);
  }
}

function record(value: unknown, at: string): Record<string, unknown> {
  if (typeof value !== 'object' || !value || Array.isArray(value))
    throw new Error('Expected an object at ' + at);
  return value as Record<string, unknown>;
}

function label(value: unknown, at: string): string {
  if (typeof value !== 'string' || !value.trim())
    throw new Error('Expected nonempty text at ' + at);
  return value;
}

function subject(data: Record<string, unknown>, keys: string[], at: string): Subject {
  const extra = Object.keys(data).find((k) => !['requirement', 'operation', ...keys].includes(k));
  if (extra !== undefined) throw new Error('Unexpected key ' + extra + ' at ' + at);
  return {
    requirement: label(data.requirement, at + '.requirement'),
    operation: label(data.operation, at + '.operation'),
  };
}

const field = /^[a-zA-Z_][\w-]*$/u;
const given = /^(?:input|before)\.[a-zA-Z_][\w-]*$/u;
const observed = /^(?:output|after)\.[a-zA-Z_][\w-]*$/u;

function fields(value: unknown, at: string, names: RegExp, prefix = ''): Fields {
  const pairs = Object.entries(record(value, at));
  for (const [key, v] of pairs) {
    if (!names.test(key)) throw new Error('Invalid field ' + key + ' at ' + at);
    if (
      !(v === null || typeof v === 'string' || typeof v === 'boolean' || Number.isSafeInteger(v))
    ) {
      throw new Error('Expected string, safe integer, boolean or null at ' + at + '.' + key);
    }
  }
  return Object.fromEntries(pairs.map(([k, v]) => [prefix + k, v])) as Fields;
}

function events(root: string, file: string, requirement?: string): Event[] {
  const rows: Event[] = [];
  for (const [index, text] of read(root, file).split(/\r?\n/u).entries()) {
    if (!text.trim()) continue;
    const line = index + 1;
    const at = file + ':' + line;
    const data = record(parse(text, at), at);
    const id = subject(data, ['trace', 'input', 'output', 'before', 'after'], at);
    const trace = data.trace === undefined ? undefined : label(data.trace, at + '.trace');
    const input = fields(data.input, at, field, 'input.');
    const output = fields(data.output, at, field, 'output.');
    const hasState = trace !== undefined || data.before !== undefined || data.after !== undefined;
    const before = hasState ? fields(data.before, at + '.before', field, 'before.') : {};
    const after = hasState ? fields(data.after, at + '.after', field, 'after.') : {};
    if (hasState && (!Object.keys(before).length || !Object.keys(after).length))
      throw new Error('Expected nonempty before and after at ' + at);
    if (!hasState && !Object.keys(output).length)
      throw new Error('Expected an observation at ' + at);
    if (requirement === undefined || requirement === id.requirement)
      rows.push({
        ...id,
        line,
        trace,
        given: { ...input, ...before },
        observed: { ...output, ...after },
      });
  }
  return rows;
}

function parseRule(value: unknown, at: string): Rule {
  const data = record(value, at);
  const id = subject(data, ['when', 'expect', 'forbid', 'same'], at);
  const part = (key: string, names: RegExp) =>
    fields(data[key] === undefined ? {} : data[key], at + '.' + key, names);
  const when = part('when', given);
  const expect = part('expect', observed);
  const forbid = part('forbid', observed);
  const same = part('same', observed);
  if (!Object.keys({ ...expect, ...forbid, ...same }).length)
    throw new Error('Expected at least one assertion at ' + at);
  if (Object.values(same).some((v) => typeof v !== 'string' || !given.test(v)))
    throw new Error('Expected input or before references at ' + at + '.same');
  return { ...id, when, expect, forbid, same: same as Record<string, string> };
}

function inspect(event: Event, rule: Rule): string[] {
  const failures: string[] = [];
  for (const [name, value] of Object.entries(rule.expect)) {
    if (event.observed[name] !== value)
      failures.push(
        name +
          ' expected ' +
          JSON.stringify(value) +
          ', got ' +
          JSON.stringify(event.observed[name]),
      );
  }
  for (const [name, value] of Object.entries(rule.forbid)) {
    if (!Object.hasOwn(event.observed, name)) failures.push('Missing ' + name);
    else if (event.observed[name] === value)
      failures.push(name + ' has forbidden value ' + JSON.stringify(value));
  }
  for (const [name, reference] of Object.entries(rule.same)) {
    if (!Object.hasOwn(event.given, reference) || event.observed[name] !== event.given[reference])
      failures.push(name + ' must equal ' + reference);
  }
  return failures;
}

function continuity(rows: Event[]): Failure[] {
  const previous = new Map<string, Event>();
  const failures: Failure[] = [];
  for (const row of rows) {
    if (!row.trace) continue;
    const key = JSON.stringify([row.requirement, row.trace]);
    const prior = previous.get(key);
    previous.set(key, row);
    if (!prior) continue;
    const after = Object.keys(prior.observed).filter((k) => k.startsWith('after.'));
    const before = Object.keys(row.given).filter((k) => k.startsWith('before.'));
    if (
      after.length !== before.length ||
      after.some((k) => prior.observed[k] !== row.given['before.' + k.slice(6)])
    ) {
      failures.push({
        line: row.line,
        message: 'State differs from trace predecessor on line ' + prior.line,
      });
    }
  }
  return failures;
}

/** Require both observations for every rule and an applicable rule for every observation. */
export function checkConformance(
  root: string,
  observations: string,
  rules: string,
  requirement?: string,
) {
  const rows = events(root, observations, requirement);
  const source = parse(read(root, rules), rules);
  if (!Array.isArray(source))
    throw new TypeError('Expected an array of conformance rules in ' + rules);
  const claims = source.map((entry, i) => parseRule(entry, rules + ' rule ' + (i + 1)));
  const failures = continuity(rows);
  const witnesses = claims.map(() => 0);
  const covered = new Set<number>();
  const requirements = new Set(rows.map((row) => row.requirement));
  if (!rows.length) failures.push({ message: 'No observations selected' });
  for (const [index, claim] of claims.entries()) {
    if (requirement !== undefined && claim.requirement !== requirement) continue;
    const rule = index + 1;
    requirements.add(claim.requirement);
    const premise = Object.entries(claim.when);
    for (const row of rows) {
      if (claim.requirement !== row.requirement || claim.operation !== row.operation) continue;
      const missing = premise.find(([key]) => !Object.hasOwn(row.given, key));
      if (missing) {
        failures.push({ line: row.line, rule, message: 'Missing premise field ' + missing[0] });
        continue;
      }
      if (!premise.every(([k, v]) => row.given[k] === v)) continue;
      covered.add(row.line);
      witnesses[index]++;
      for (const message of inspect(row, claim)) failures.push({ line: row.line, rule, message });
    }
    if (!witnesses[index])
      failures.push({
        rule,
        message: 'No witness for ' + claim.requirement + ' / ' + claim.operation,
      });
  }
  for (const row of rows) {
    if (!covered.has(row.line))
      failures.push({
        line: row.line,
        message: 'No applicable rule for ' + row.requirement + ' / ' + row.operation,
      });
  }
  return {
    scope: 'observed-traces-only' as const,
    valid: failures.length === 0,
    checked: rows.length,
    requirements: [...requirements],
    witnesses,
    failures,
  };
}

// Only infer implications with repeated support, a distinct observed input
// context and at least one contrasting outcome. Never infer from missing data.
function infer(group: Event[]): Candidate[] {
  const { requirement, operation } = group[0];
  const base = { requirement, operation, total: group.length };
  const candidates: Candidate[] = [];
  for (const input of Object.keys(group[0].given).sort()) {
    const buckets = new Map<Scalar, Event[]>();
    for (const row of group) {
      const v = row.given[input];
      const bucket = buckets.get(v);
      if (bucket) bucket.push(row);
      else buckets.set(v, [row]);
    }
    if (buckets.size < 2 || group.some((row) => !Object.hasOwn(row.given, input))) continue;
    for (const output of Object.keys(group[0].observed).sort()) {
      if (group.some((row) => !Object.hasOwn(row.observed, output))) continue;
      if (group.every((row) => row.observed[output] === row.given[input])) {
        candidates.push({ ...base, same: { [output]: input }, support: group.length });
        continue;
      }
      if (group.every((row) => row.observed[output] === group[0].observed[output])) continue;
      for (const [value, rows] of buckets) {
        if (rows.length < 2) continue;
        const result = rows[0].observed[output];
        if (!rows.every((row) => row.observed[output] === result)) continue;
        const contexts = new Set(
          rows.map((row) =>
            JSON.stringify(Object.entries(row.given).sort(([a], [b]) => a.localeCompare(b))),
          ),
        );
        if (contexts.size < 2) continue;
        candidates.push({
          ...base,
          when: { [input]: value },
          expect: { [output]: result },
          support: rows.length,
        });
      }
    }
  }
  return candidates;
}

/** Mine finite samples. These candidates never become active rules automatically. */
export function discoverProperties(root: string, observations: string, requirement?: string) {
  const rows = events(root, observations, requirement);
  if (!rows.length) throw new Error('No observations selected');
  const groups = new Map<string, Event[]>();
  for (const row of rows) {
    const key = JSON.stringify([row.requirement, row.operation]);
    const group = groups.get(key);
    if (group) group.push(row);
    else groups.set(key, [row]);
  }
  const candidates = [...groups.values()].flatMap((group) => infer(group));
  return {
    scope: 'advisory' as const,
    checked: rows.length,
    candidates,
    discontinuities: continuity(rows),
  };
}

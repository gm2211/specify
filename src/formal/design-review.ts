import type { OpenSpecScan } from './openspec.js';

export const fencedBlock = /^[ \t]*(```|~~~)[^\n]*\n[\s\S]*?^[ \t]*\1[ \t]*$/gm;
export const outside = (value: string) =>
  value.replace(fencedBlock, (block) => block.replace(/[^\n]/g, ' '));
export function hasPlaceholder(value: string) {
  return /\b(?:TBD|TODO)\b/.test(value) || /\bto be determined\b/i.test(value);
}

export interface BehaviorExample {
  name: string;
  given?: string;
  when: string;
  then: string;
}

export interface BehaviorReview {
  requirementId: string;
  kind: 'added' | 'modified' | 'unchanged';
  previous?: string;
  current: string;
  examples: BehaviorExample[];
  concerns: string[];
}

const normalize = (text: string): string =>
  text
    .replace(/^\s*[-*+]\s+/gm, '')
    .replace(/\s+/g, ' ')
    .trim();

function examplesFrom(text: string): BehaviorExample[] {
  const lines = text.split(/\r?\n/);
  const examples: BehaviorExample[] = [];
  let active: BehaviorExample | undefined;
  let fence: string | undefined;
  let lastStep: 'when' | 'given' | 'then' | undefined;
  const add = (key: 'given' | 'when' | 'then', value: string): void => {
    if (!active) return;
    if (key === 'given') active.given = [active.given, value].filter(Boolean).join('; ');
    else active[key] = [active[key], value].filter(Boolean).join('; ');
  };
  const flush = (): void => {
    if (active) examples.push(active);
    active = undefined;
    lastStep = undefined;
  };
  for (const line of lines) {
    const f = /^\s*(```|~~~)/.exec(line);
    if (f) {
      if (!fence) fence = f[1];
      else if (fence === f[1]) fence = undefined;
      continue;
    }
    if (fence) continue;
    const scenario = /^#### Scenario:(.*)$/.exec(line);
    if (scenario) {
      flush();
      active = {
        name: scenario[1].trim(),
        when: '',
        then: '',
      };
      continue;
    }
    const step = /^(Given|When|Then|And|But)\s+(.+)$/i.exec(
      line
        .trim()
        .replace(/^[-*+]\s+/, '')
        .replaceAll('**', ''),
    );
    if (!step) {
      if (active && lastStep && /^\s+\S/.test(line))
        active[lastStep] = [active[lastStep], line.trim()].join(' ');
      continue;
    }
    const key = step[1].toLowerCase();
    if (key === 'when' || key === 'then' || key === 'given') lastStep = key;
    if (lastStep) add(lastStep, step[2].trim());
  }
  flush();
  return examples;
}

function concernsFor(text: string, examples: BehaviorExample[]): string[] {
  const concerns: string[] = [];
  if (!/\b(?:SHALL|MUST)\b/.test(text.split(/^#### /m)[0]))
    concerns.push('Missing normative rule (SHALL or MUST).');
  if (examples.some((e) => !e.name)) concerns.push('Missing scenario name.');
  if (!examples.length) concerns.push('No scenarios or examples.');
  if (examples.some((e) => !e.when)) concerns.push('Scenario missing WHEN.');
  if (examples.some((e) => !e.then)) concerns.push('Scenario missing THEN.');
  const names = examples.map((e) => e.name.toLowerCase());
  if (new Set(names).size !== names.length) concerns.push('Duplicate scenario names.');
  const outcomes = new Map<string, string>();
  for (const e of examples) {
    const key = `${normalize(e.given ?? '')}|${normalize(e.when)}`;
    const outcome = normalize(e.then);
    if (outcomes.has(key) && outcomes.get(key) !== outcome)
      concerns.push('Conflicting outcomes for the same GIVEN and WHEN.');
    outcomes.set(key, outcome);
  }
  if (hasPlaceholder(text)) concerns.push('Ambiguous placeholder text.');
  return [...new Set(concerns)];
}

export function reviewBehaviors(before: OpenSpecScan, after: OpenSpecScan): BehaviorReview[] {
  const previous = new Map(before.requirements.map((r) => [r.requirementId, r.text]));
  return after.requirements.map((requirement) => {
    const prior = previous.get(requirement.requirementId);
    const prose = outside(requirement.text);
    const examples = examplesFrom(prose);
    return {
      requirementId: requirement.requirementId,
      kind: prior === undefined ? 'added' : prior === requirement.text ? 'unchanged' : 'modified',
      ...(prior === undefined ? {} : { previous: prior }),
      current: requirement.text,
      examples,
      concerns: concernsFor(prose, examples),
    };
  });
}

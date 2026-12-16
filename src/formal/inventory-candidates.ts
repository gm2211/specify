import { execFileSync } from 'node:child_process';

const reviews = {
  fix: 'Check the historical diff and reproduce the regression before proposing a prevention rule.',
  contract:
    'Check the precondition, postcondition or invariant against the production caller and its result.',
  assertion:
    'Identify the state this assertion excludes and try a counterexample through a public entry point.',
  guard: 'Compare both sides of the branch with the intended boundary and test the rejection path.',
  test: 'Check which behavior this test observes and whether a mutation of the production path breaks it.',
};

type Kind = keyof typeof reviews;

export interface Candidate {
  status: 'inferred';
  kind: Kind;
  file: string;
  line?: number;
  commit?: string;
  priority: number;
  hypothesis: string;
  review: string;
}

// Describe the observable boundary without emitting identifiers, test data or literals.
function hypothesis(kind: Kind, line: string): string {
  switch (kind) {
    case 'fix':
      return 'Should this fix be preserved as a regression property?';
    case 'assertion':
      return 'Must this assertion hold for every reachable state?';
    case 'test':
      return 'Should the tested example generalize to all inputs satisfying its assumptions?';
    case 'contract':
      return 'Is this contract required at the application boundary?';
    case 'guard':
      if (/\b(?:null|nil|none|undefined)\b/i.test(line)) {
        return 'Must missing inputs take a distinct path?';
      }
      if (/\b(?:len|length|size|count|empty)\b/i.test(line)) {
        return 'Does the size check define a required limit?';
      }
      if (/[<>]=?/.test(line)) {
        return 'Which side of this threshold should include the boundary value?';
      }
      return 'Must the two outcomes of this condition stay distinct?';
  }
}

function candidate(kind: Kind, file: string, line = ''): Candidate {
  return {
    status: 'inferred',
    kind,
    file,
    priority: { fix: 5, contract: 4, assertion: 3, guard: 2, test: 1 }[kind],
    hypothesis: hypothesis(kind, line),
    review: reviews[kind],
  };
}

function signal(line: string, test: boolean): Kind | undefined {
  const annotation = line.replace(/^(?:\/\/@|#@)\s*/, '');
  if (
    /^(?:requires|ensures|invariant|precondition|postcondition)\s/i.test(annotation) ||
    (annotation !== line && /^contract\s/i.test(annotation))
  ) {
    return 'contract';
  }
  if (/^(?:assert\w*|debug_assert\w*|expect|check)\b/.test(line)) {
    return 'assertion';
  }
  if (/^(?:if|unless|guard)\b/.test(line)) {
    return 'guard';
  }
  if (test && /^(?:test|it|scenario|@Test|def test\w*|func Test\w*|fn test\w*)\b/i.test(line)) {
    return 'test';
  }
}

// Keep coordinates only. A test title, string literal or commit message can contain sensitive data.
export function sourceCandidates(file: string, text: string, test: boolean): Candidate[] {
  const found = new Map<Kind, Candidate>();
  let line = 0;
  for (const raw of text.split('\n')) {
    line++;
    if (!raw) {
      continue;
    }
    const kind = signal(raw.trimStart(), test);
    if (kind && !found.has(kind)) {
      found.set(kind, { ...candidate(kind, file, raw), line });
    }
  }
  return [...found.values()];
}

export function historyCandidates(root: string, eligible: Set<string>): Candidate[] {
  if (eligible.size === 0) {
    return [];
  }
  let history: string;
  try {
    history = execFileSync(
      'git',
      [
        '-c',
        'core.fsmonitor=false',
        '-c',
        'log.showSignature=false',
        'log',
        '-40',
        '--relative',
        '--no-renames',
        '--no-ext-diff',
        '--no-textconv',
        '--format=%x00%H%x00%s',
        '--name-only',
        '-z',
        '--',
        '.',
      ],
      {
        cwd: root,
        encoding: 'utf8',
        stdio: ['ignore', 'pipe', 'ignore'],
        timeout: 2000,
        maxBuffer: 1024 * 1024,
        env: {
          ...process.env,
          GIT_NO_LAZY_FETCH: '1',
          GIT_OPTIONAL_LOCKS: '0',
          GIT_TERMINAL_PROMPT: '0',
        },
      },
    );
  } catch {
    // Git, history and even HEAD are optional.
    return [];
  }
  return parseFixes(history, eligible);
}

export function parseFixes(history: string, eligible: Set<string>): Candidate[] {
  const found = new Map<string, Candidate>();
  for (const record of history.split('\0\0')) {
    const [commit, title, ...paths] = record.replace(/^\0/, '').split('\0');
    if (
      !/^[a-f0-9]{40,64}$/.test(commit) ||
      !/\b(?:fix(?:es|ed)?|bugfix|regression|revert)\b/i.test(title)
    ) {
      continue;
    }
    for (const path of paths) {
      const file = path.replace(/^\n/, '');
      if (eligible.has(file) && !found.has(file)) {
        found.set(file, { ...candidate('fix', file), commit });
        if (found.size === 10) {
          return [...found.values()];
        }
      }
    }
  }
  return [...found.values()];
}

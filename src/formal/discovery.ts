/* eslint-disable security/detect-unsafe-regex -- Match only short path components and bounded evidence lines. */
import fs from 'node:fs';
import path from 'node:path';
import { advisoryGit, gitPathDiff } from './git.js';

export interface DiscoveryOptions {
  area?: string;
  changed?: boolean;
  base?: string;
  deep?: boolean;
}

export interface DiscoveryFile {
  path: string;
  kind: 'source' | 'test' | 'doc' | 'spec' | 'ci' | 'formal' | 'manifest';
  language?: string;
}

export interface DiscoveryCandidate {
  path: string;
  line: number;
  kind: 'assertion' | 'test' | 'requirement' | 'formal';
  evidence: string;
  falsification: string;
  status: 'unconfirmed';
}

export interface Discovery {
  root: string;
  scope: {
    area?: string;
    changed: boolean;
    base?: string;
    comparisonCommit?: string;
    deep: boolean;
  };
  files: DiscoveryFile[];
  languages: { name: string; files: number }[];
  deleted: string[];
  candidates: DiscoveryCandidate[];
  truncated: boolean;
}

const SKIP_DIRECTORIES = new Set([
  '.aider',
  '.aws',
  '.cache',
  '.git',
  '.hg',
  '.lake',
  '.next',
  '.nomad',
  '.pytest_cache',
  '.specify',
  '.ssh',
  '.svn',
  '.terraform',
  '.venv',
  '.worktrees',
  '__pycache__',
  'bower_components',
  'build',
  'coverage',
  'dist',
  'node_modules',
  'out',
  'target',
  'third-party',
  'third_party',
  'vendor',
  'venv',
]);
const PRIVATE_FILENAME =
  /^(?:\.env(?:\..*)?|\.netrc|\.npmrc|\.pypirc|\.git-credentials|id_(?:rsa|dsa|ed25519|ecdsa)|credentials(?:\.(?:ini|jsonc?|toml|txt|xml|ya?ml))?|.*\.(?:key|pem|pfx|p12|jks|keystore))$/i;
const LANGUAGE: Record<string, string> = {
  ada: 'Ada',
  adb: 'Ada',
  ads: 'Ada',
  asm: 'Assembly',
  bash: 'Shell',
  c: 'C',
  cc: 'C++',
  cjs: 'JavaScript',
  clj: 'Clojure',
  cljs: 'Clojure',
  cmake: 'CMake',
  cob: 'COBOL',
  cpp: 'C++',
  cr: 'Crystal',
  cs: 'C#',
  cxx: 'C++',
  d: 'D',
  dart: 'Dart',
  el: 'Emacs Lisp',
  elm: 'Elm',
  erl: 'Erlang',
  ex: 'Elixir',
  exs: 'Elixir',
  f: 'Fortran',
  f90: 'Fortran',
  fish: 'Shell',
  fs: 'F#',
  fsx: 'F#',
  go: 'Go',
  groovy: 'Groovy',
  h: 'C',
  hpp: 'C++',
  hs: 'Haskell',
  java: 'Java',
  jl: 'Julia',
  js: 'JavaScript',
  jsx: 'JavaScript',
  kt: 'Kotlin',
  kts: 'Kotlin',
  lua: 'Lua',
  m: 'Objective-C',
  mjs: 'JavaScript',
  ml: 'OCaml',
  mli: 'OCaml',
  mm: 'Objective-C++',
  nim: 'Nim',
  nix: 'Nix',
  pas: 'Pascal',
  php: 'PHP',
  pl: 'Perl',
  pm: 'Perl',
  proto: 'Protocol Buffers',
  ps1: 'PowerShell',
  py: 'Python',
  pyi: 'Python',
  r: 'R',
  rb: 'Ruby',
  rs: 'Rust',
  scala: 'Scala',
  sh: 'Shell',
  sol: 'Solidity',
  sql: 'SQL',
  sv: 'SystemVerilog',
  svelte: 'Svelte',
  swift: 'Swift',
  ts: 'TypeScript',
  tsx: 'TypeScript',
  v: 'Verilog',
  vb: 'Visual Basic',
  vhd: 'VHDL',
  vhdl: 'VHDL',
  vue: 'Vue',
  wgsl: 'WGSL',
  zig: 'Zig',
  zsh: 'Shell',
};
const PROOF_LANGUAGE: Record<string, string> = {
  agda: 'Agda',
  ael: 'AEL',
  als: 'Alloy',
  bpl: 'Boogie',
  dfy: 'Dafny',
  fst: 'F*',
  lean: 'Lean',
  pml: 'Promela',
  ql: 'CodeQL',
  qll: 'CodeQL',
  qnt: 'Quint',
  smt2: 'SMT-LIB',
  thy: 'Isabelle',
  tla: 'TLA+',
  why: 'Why3',
};
const MANIFESTS = new Set([
  'build.gradle',
  'build.gradle.kts',
  'build.sbt',
  'cargo.lock',
  'cargo.toml',
  'cmakelists.txt',
  'composer.json',
  'deno.json',
  'deno.jsonc',
  'docker-compose.yml',
  'dockerfile',
  'flake.nix',
  'gemfile',
  'go.mod',
  'go.sum',
  'go.work',
  'justfile',
  'lakefile.toml',
  'lean-toolchain',
  'makefile',
  'mix.exs',
  'package-lock.json',
  'package.json',
  'pipfile',
  'pnpm-lock.yaml',
  'pom.xml',
  'pyproject.toml',
  'requirements.txt',
  'setup.cfg',
  'setup.py',
  'tsconfig.json',
  'uv.lock',
  'yarn.lock',
]);
const MAX_PATH = 512;

function changedPaths(root: string, base: string | undefined) {
  if (advisoryGit(root, ['rev-parse', '--is-inside-work-tree'])?.trim() !== 'true') {
    throw new Error('Changed discovery requires a Git worktree.');
  }
  const head = advisoryGit(root, ['rev-parse', '--verify', 'HEAD'])?.trim();
  let comparisonCommit = head;
  if (base !== undefined) {
    const commit = advisoryGit(root, [
      'rev-parse',
      '--verify',
      '--end-of-options',
      `${base}^{commit}`,
    ])?.trim();
    if (!commit) throw new Error('Discovery base must resolve to a Git commit.');
    const mergeBase = head && advisoryGit(root, ['merge-base', commit, head])?.trim();
    if (!mergeBase) throw new Error('Discovery base and HEAD must have a common ancestor.');
    comparisonCommit = mergeBase;
  }
  const listing = [
    comparisonCommit
      ? gitPathDiff(root, [comparisonCommit], true)
      : gitPathDiff(root, ['--cached'], false),
    advisoryGit(root, ['ls-files', '-z', '--others', '--exclude-standard']),
  ];
  if (!head) listing.push(gitPathDiff(root, [], true));
  const changed = new Set<string>();
  for (const output of listing) {
    if (output === undefined)
      throw new Error('Git could not enumerate changed paths for discovery.');
    for (const filename of output.split('\0')) {
      if (filename) changed.add(filename);
    }
  }
  return { paths: [...changed].sort(), comparisonCommit };
}

function isExcluded(segments: string[]): boolean {
  return segments.some(
    (segment) =>
      SKIP_DIRECTORIES.has(segment.toLowerCase()) ||
      PRIVATE_FILENAME.test(segment) ||
      /\p{C}/u.test(segment),
  );
}

function relativeArea(root: string, input: string | undefined): string {
  if (input === undefined) return '';
  const relative = path.relative(root, path.resolve(root, input));
  const segments = relative.split(path.sep);
  if (
    relative.length > MAX_PATH ||
    path.isAbsolute(relative) ||
    segments[0] === '..' ||
    isExcluded(segments)
  ) {
    throw new Error(
      'Discovery area must be a file or directory within the eligible repository paths.',
    );
  }
  return segments.join('/');
}

function entryType(root: string, relative: string): 'file' | 'directory' | 'missing' | 'excluded' {
  if (!relative) return 'directory';
  let absolute = root;
  try {
    for (const segment of relative.split('/')) {
      absolute = path.join(absolute, segment);
      const entry = fs.lstatSync(absolute);
      if (entry.isSymbolicLink()) return 'excluded';
      if (entry.isFile()) return absolute === path.join(root, relative) ? 'file' : 'excluded';
      if (!entry.isDirectory()) return 'excluded';
    }
    return 'directory';
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === 'ENOENT') return 'missing';
    throw error;
  }
}

function fileKind(relative: string): Omit<DiscoveryFile, 'path'> | undefined {
  const segments = relative.toLowerCase().split('/');
  const name = segments.at(-1) ?? '';
  const extension = path.extname(name).slice(1);
  const language = Object.hasOwn(LANGUAGE, extension) ? LANGUAGE[extension] : undefined;
  const proofLanguage = Object.hasOwn(PROOF_LANGUAGE, extension)
    ? PROOF_LANGUAGE[extension]
    : undefined;
  if (
    relative.toLowerCase().includes('.github/workflows/') ||
    segments.includes('.circleci') ||
    /^(?:\.gitlab-ci\.ya?ml|azure-pipelines\.ya?ml|jenkinsfile|\.travis\.ya?ml)$/.test(name)
  ) {
    return { kind: 'ci' };
  }
  if (MANIFESTS.has(name) || /\.(?:csproj|fsproj|vbproj|sln)$/.test(name))
    return { kind: 'manifest' };
  if (proofLanguage) return { kind: 'formal', language: proofLanguage };
  if (
    name === '.ael' ||
    segments.includes('.ael') ||
    segments.includes('formal') ||
    segments.includes('proofs') ||
    name.endsWith('.itf.json')
  )
    return { kind: 'formal', language };
  const namedSpec = ['spec', 'specification', 'requirements'].includes(
    path.basename(name, path.extname(name)),
  );
  const specDirectory = segments
    .slice(0, -1)
    .some(
      (segment) =>
        ['openspec', 'spec', 'specs', 'specifications'].includes(segment) ||
        segment.endsWith('.spec'),
    );
  if (
    !language &&
    (namedSpec ||
      (specDirectory && /^(?:md|rst|adoc|txt|ya?ml|json|toml|feature)$/.test(extension)))
  ) {
    return { kind: 'spec' };
  }
  if (
    /^(?:md|mdx|rst|adoc|org|txt)$/.test(extension) ||
    /^(?:readme|license|changelog)$/.test(name)
  ) {
    return { kind: 'doc' };
  }
  const testDirectory = segments
    .slice(0, -1)
    .some((segment) => ['test', 'tests', '__tests__', 'testing'].includes(segment));
  const baseName = path.basename(relative, path.extname(relative));
  if (
    extension === 'feature' ||
    (language &&
      (testDirectory ||
        ['test', 'tests', 'spec'].includes(baseName.toLowerCase()) ||
        /^(?:test_|[Tt]est[A-Z])|(?:[_.-](?:tests?|spec)|[A-Z][a-z0-9]*(?:Tests?|Spec))$/.test(
          baseName,
        )))
  ) {
    return { kind: 'test', language };
  }
  if (language) return { kind: 'source', language };
  return undefined;
}

/** Only bounded prefixes of regular, still-in-scope files are examined. */
function readEvidence(
  root: string,
  file: string,
  maxBytes: number,
): { lines: string[]; partial: boolean } {
  const absolute = path.join(root, file);
  let descriptor: number | undefined;
  try {
    if (fs.realpathSync(absolute) !== absolute) return { lines: [], partial: false };
    descriptor = fs.openSync(
      absolute,
      fs.constants.O_RDONLY | fs.constants.O_NOFOLLOW | fs.constants.O_NONBLOCK,
    );
    const stat = fs.fstatSync(descriptor);
    if (!stat.isFile()) return { lines: [], partial: false };
    const buffer = Buffer.allocUnsafe(maxBytes);
    const bytesRead = fs.readSync(descriptor, buffer, 0, maxBytes, 0);
    const bytes = buffer.subarray(0, bytesRead);
    if (bytes.includes(0)) return { lines: [], partial: false };
    const lines = bytes.toString('utf8').split('\n');
    const partial = stat.size > bytesRead;
    if (partial) lines.pop();
    return { lines, partial };
  } catch {
    return { lines: [], partial: true };
  } finally {
    if (descriptor !== undefined) fs.closeSync(descriptor);
  }
}

const PROBES: Record<DiscoveryCandidate['kind'], string> = {
  assertion:
    'Drive the public operation with boundary inputs and check whether this asserted condition can become false.',
  test: 'Replay the named scenario through the public operation with one changed boundary input or event order.',
  requirement:
    'State the expected result as an observable condition and try an edge case or operation order that would contradict it.',
  formal:
    'Trace the property to an executable operation and look for a production state or event order the model or proof assumptions exclude.',
};

function safeLabel(label: string): boolean {
  return (
    /^[\p{L}\p{M}\p{N} ._,!?()'-]{1,100}$/u.test(label) &&
    !/(?:\b(?:bearer|password|passphrase|private[-_ ]key|api[-_ ]key)\b|(?:[a-z]{2,}_)?[a-z0-9]{28,}|\b(?:ghp_|github_pat_|sk_live_|AKIA)[a-z0-9_-]+)/i.test(
      label,
    )
  );
}

function evidence(
  file: DiscoveryFile,
  line: string,
  previous: string | undefined,
): Pick<DiscoveryCandidate, 'kind' | 'evidence'> | undefined {
  if (line.length > 400) return undefined;
  const text = line.trim();
  if (file.kind === 'spec' || file.kind === 'doc') {
    const match =
      /^(?:#{1,6}\s+(?:requirement|scenario):\s*|(?:[-*]\s+)?(?:behavior|invariant|rule|scenario):\s*)(.+)$/i.exec(
        text,
      ) ?? (file.kind === 'spec' ? /^-\s+id:\s*([\w.-]+)\s*$/.exec(text) : null);
    if (match && safeLabel(match[1])) return { kind: 'requirement', evidence: match[1] };
  }
  if (file.kind === 'formal') {
    const match =
      /^(?:(?:pub|private|protected)\s+)?(?:invariant|theorem|lemma|property|temporal)\s+([\w.]+)\b/i.exec(
        text,
      ) ??
      /^(?:pure\s+)?(?:val|def)\s+((?:always|eventually|invariant|never|safe|valid)\w*)\s*=/.exec(
        text,
      );
    if (match && safeLabel(match[1])) return { kind: 'formal', evidence: match[1] };
  }
  const testAnnotation =
    previous !== undefined && ['#[test]', '@Test', '@ParameterizedTest'].includes(previous.trim());
  if (file.kind === 'test' || testAnnotation) {
    const match =
      /^(?:(?:async\s+)?(?:def|fn|func|function)\s+(\w+)|(?:public\s+)?(?:void|fun)\s+(\w+))\s*\(/.exec(
        text,
      ) ?? /^(?:test|it|t\.Run|test\.it)\s*\(\s*['"`]([^'"`]+)['"`]/.exec(text);
    const name = match?.[1] ?? match?.[2];
    const namedFunction = /^(?:(?:async|public)\s+)?(?:def|fn|func|function|void|fun)\s/.test(text);
    if (name && (testAnnotation || !namedFunction || /(?:^[Tt]est|_test$)/.test(name))) {
      return { kind: 'test', evidence: safeLabel(name) ? name : '[redacted test name]' };
    }
  }
  if (file.kind === 'source' || file.kind === 'test' || file.kind === 'formal') {
    const assertion =
      /^(assert(?:_\w+|\.\w+)?|debug_assert(?:_\w+)?|expect|require\.\w+|t\.(?:Fatalf?|Errorf?)|ASSERT_\w+|CHECK(?:_\w+)?)\b(?:[!(\s])/.exec(
        text,
      );
    if (assertion && safeLabel(assertion[1])) return { kind: 'assertion', evidence: assertion[1] };
  }
  return undefined;
}

function candidatesFor(
  root: string,
  files: DiscoveryFile[],
  deep: boolean,
): Pick<Discovery, 'candidates' | 'truncated'> {
  const candidates: DiscoveryCandidate[] = [];
  const byteLimit = deep ? 64 * 1024 : 16 * 1024;
  const perFile = deep ? 24 : 3;
  let truncated = false;
  for (const [kind, budget, maxCandidates] of [
    ['spec', 24, 28],
    ['formal', 24, 22],
    ['test', 48, 35],
    ['source', 48, 25],
    ['doc', 12, 10],
  ] as const) {
    const eligible = files.filter((file) => file.kind === kind);
    const fileLimit = deep ? budget * 3 : budget;
    const candidateLimit = candidates.length + (deep ? maxCandidates * 3 : maxCandidates);
    truncated ||= eligible.length > fileLimit;
    for (const file of eligible.slice(0, fileLimit)) {
      if (candidates.length === candidateLimit) {
        truncated = true;
        break;
      }
      const { lines, partial } = readEvidence(root, file.path, byteLimit);
      truncated ||= partial;
      let matches = 0;
      const signals = lines.flatMap((line, index) => {
        const found = evidence(file, line, lines[index - 1]);
        return found ? [{ index, found }] : [];
      });
      // Repeated assertion calls should not crowd out named behaviors.
      signals.sort(
        (a, b) => Number(a.found.kind === 'assertion') - Number(b.found.kind === 'assertion'),
      );
      for (const { index, found } of signals) {
        if (matches === perFile || candidates.length === candidateLimit) {
          truncated = true;
          break;
        }
        candidates.push({
          ...found,
          path: file.path,
          line: index + 1,
          falsification: PROBES[found.kind],
          status: 'unconfirmed',
        });
        matches++;
      }
    }
  }
  return { candidates, truncated };
}

/** Read-only inventory and heuristic leads from an arbitrary project directory. */
export function discover(inputRoot: string, options: DiscoveryOptions = {}): Discovery {
  const root = fs.realpathSync(inputRoot);
  if (!fs.statSync(root).isDirectory()) throw new Error('Discovery root must be a directory.');
  const area = relativeArea(root, options.area);
  const changed = options.changed === true || options.base !== undefined;
  const comparison = changed ? changedPaths(root, options.base) : undefined;
  const paths = comparison?.paths;
  const inArea = (file: string) => !area || file === area || file.startsWith(`${area}/`);
  const areaType = entryType(root, area);
  if (areaType === 'excluded' || (areaType === 'missing' && !paths?.some((file) => inArea(file)))) {
    throw new Error('Discovery area must be an eligible file or directory in the selected scope.');
  }

  const deep = options.deep ?? false;
  const limit = deep ? 8000 : 2000;
  const files: DiscoveryFile[] = [];
  const deleted: string[] = [];
  let truncated = false;
  function add(relative: string, type: 'file' | 'missing'): void {
    const classified = fileKind(relative);
    if (!classified && type === 'file') return;
    if (files.length + deleted.length >= limit || relative.length > MAX_PATH) {
      truncated = true;
    } else if (type === 'missing') {
      deleted.push(relative);
    } else if (classified) {
      files.push({ path: relative, ...classified });
    }
  }

  let remainingEntries = deep ? 80_000 : 20_000;
  function walk(directory: string): void {
    if (remainingEntries <= 0 || files.length >= limit) {
      truncated = true;
      return;
    }
    let entries: fs.Dirent[];
    try {
      entries = fs.readdirSync(path.join(root, directory), { withFileTypes: true });
    } catch {
      truncated = true;
      return;
    }
    entries.sort((a, b) => (a.name < b.name ? -1 : Number(a.name > b.name)));
    for (const entry of entries) {
      if (remainingEntries-- <= 0) {
        truncated = true;
        return;
      }
      if (isExcluded([entry.name])) continue;
      const relative = directory ? `${directory}/${entry.name}` : entry.name;
      if (relative.length > MAX_PATH) {
        truncated = true;
        continue;
      }
      if (entry.isFile()) add(relative, 'file');
      if (entry.isDirectory()) walk(relative);
    }
  }

  if (paths) {
    for (const relative of paths) {
      if (!inArea(relative) || isExcluded(relative.split('/'))) continue;
      const type = entryType(root, relative);
      if (type === 'file' || type === 'missing') add(relative, type);
    }
  } else if (areaType === 'file') {
    add(area, 'file');
  } else {
    walk(area);
  }

  const counts = new Map<string, number>();
  for (const { language } of files) {
    if (language) counts.set(language, (counts.get(language) ?? 0) + 1);
  }
  const languages = [...counts.keys()]
    .sort()
    .map((name) => ({ name, files: counts.get(name) ?? 0 }));
  const result = candidatesFor(root, files, deep);
  return {
    root,
    scope: {
      area: area || undefined,
      base: options.base,
      comparisonCommit: comparison?.comparisonCommit,
      changed,
      deep,
    },
    files,
    languages,
    deleted,
    candidates: result.candidates,
    truncated: truncated || result.truncated,
  };
}

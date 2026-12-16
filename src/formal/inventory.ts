import { closeSync, constants, lstatSync, openSync, opendirSync, readSync } from 'node:fs';
import { join, posix } from 'node:path';
import { historyCandidates, sourceCandidates, type Candidate } from './inventory-candidates.js';

interface Scope {
  path: string;
  files: string[];
  sources: string[];
  tests: string[];
  proofs: string[];
  reports: string[];
  manifests: string[];
  ci: string[];
  docs: string[];
  decisions: string[];
  specs: string[];
  languages: string[];
  entryPoints: string[];
  gaps: string[];
  maturity: 'empty' | 'unverified' | 'tested' | 'formal' | 'mixed';
}

export interface Inventory extends Scope {
  existing: boolean;
  imports: { from: string; to: string }[];
  subsystems: Scope[];
  candidates: Candidate[];
  /** The path inventory can be complete even when content sampling is capped. */
  pathsTruncated: boolean;
  truncated: boolean;
}

const ignored = new Set([
  'node_modules',
  'vendor',
  'third_party',
  'third-party',
  'build',
  'dist',
  'target',
  'coverage',
  'out',
  'generated',
  '__pycache__',
  'venv',
  '_build',
  'deps',
  '_apalache-out',
  'captures',
  'agent-runs',
  'cli-report',
  'bower_components',
  'pods',
]);
const hidden = new Set(['.github', '.circleci', '.gitlab-ci.yml', '.travis.yml', '.ael']);
function skip(name: string) {
  return (
    (name.startsWith('.') && !hidden.has(name)) ||
    ignored.has(name.toLowerCase()) ||
    /[\x00-\x1f\x7f-\x9f\u202a-\u202e\u2066-\u2069]/.test(name) ||
    /(?:^|[-_.])(?:secrets?|credentials?|passwords?|tokens?|private[-_]?keys?|id_rsa|id_ed25519|env|generated|min)(?:[-_.]|$)/i.test(
      name,
    ) ||
    /\.(?:key|pem|pfx|p12|crt|tfvars|tfstate|log|db|sqlite|map|class|pyc|jar|wasm|o|so|exe|dll|dylib|zip|gz|tar|pdf|svg|png|jpe?g|gif|woff2?|mp[34])$/i.test(
      name,
    )
  );
}

interface Budget {
  entries: number;
  bytes: number;
  buffer: Buffer;
  truncated: boolean;
}

function walk(root: string, budget: Budget, coverage = false): string[] {
  const files: string[] = [];
  function visit(folder: string, depth: number) {
    if (depth > 30 || budget.entries <= 0) {
      budget.truncated = true;
      return;
    }
    try {
      const dir = opendirSync(join(root, folder));
      const dirs: string[] = [];
      const localFiles: string[] = [];
      try {
        for (let entry = dir.readSync(); entry; entry = dir.readSync()) {
          if (--budget.entries < 0) {
            budget.truncated = true;
            return;
          }
          if (coverage ? excludeFromCoverage(entry.name, folder === '.') : skip(entry.name)) {
            continue;
          }
          const file = posix.join(folder, entry.name);
          if (entry.isDirectory()) {
            dirs.push(file);
          } else if (entry.isFile()) {
            localFiles.push(file);
          }
        }
      } finally {
        dir.closeSync();
      }
      // Discard oversized directories as a unit. Directory iteration order varies by platform.
      files.push(...localFiles);
      for (const path of dirs.sort()) {
        visit(path, depth + 1);
      }
    } catch {
      budget.truncated = true;
    }
  }
  visit('.', 0);
  return files.sort();
}

function sample(path: string, budget: Budget): string {
  if (budget.bytes <= 0) {
    budget.truncated = true;
    return '';
  }
  try {
    const fd = openSync(path, constants.O_RDONLY | constants.O_NOFOLLOW | constants.O_NONBLOCK);
    try {
      const buffer = budget.buffer.subarray(0, budget.bytes + 1);
      const bytes = readSync(fd, buffer, 0, buffer.length, 0);
      budget.bytes -= bytes;
      if (bytes === buffer.length) {
        budget.truncated = true;
      }
      const content = buffer.subarray(0, bytes);
      return content.includes(0) ? '' : content.toString('utf8');
    } finally {
      closeSync(fd);
    }
  } catch {
    budget.truncated = true;
    return '';
  }
}

const languages = new Map(
  Object.entries({
    ts: 'TypeScript',
    tsx: 'TypeScript',
    js: 'JavaScript',
    jsx: 'JavaScript',
    mjs: 'JavaScript',
    cjs: 'JavaScript',
    py: 'Python',
    rs: 'Rust',
    go: 'Go',
    java: 'Java',
    kt: 'Kotlin',
    scala: 'Scala',
    cs: 'C#',
    swift: 'Swift',
    rb: 'Ruby',
    php: 'PHP',
    c: 'C',
    h: 'C',
    cpp: 'C++',
    cc: 'C++',
    hpp: 'C++',
    zig: 'Zig',
    ex: 'Elixir',
    exs: 'Elixir',
    sh: 'Shell',
    bash: 'Shell',
    sql: 'SQL',
    hs: 'Haskell',
    ml: 'OCaml',
    lua: 'Lua',
    dart: 'Dart',
    r: 'R',
    jl: 'Julia',
    lean: 'Lean',
    v: 'Coq/Verilog',
    qnt: 'Quint',
    tla: 'TLA+',
    dfy: 'Dafny',
    als: 'Alloy',
    smt2: 'SMT-LIB',
  }),
);
const manifest =
  /^(?:package\.json|cargo\.toml|go\.mod|pyproject\.toml|setup\.py|requirements\.txt|pom\.xml|build\.gradle(?:\.kts)?|gemfile|mix\.exs|package\.swift|composer\.json|makefile|cmakelists\.txt|build\.zig|pubspec\.yaml|.+\.(?:sln|csproj|fsproj|cabal))$/i;
const ci =
  /(?:^|\/)(?:\.github\/workflows\/|\.circleci\/|\.gitlab-ci\.yml$|\.travis\.yml$|Jenkinsfile$|azure-pipelines\.ya?ml$|bitbucket-pipelines\.yml$)/i;
const testPath =
  /(?:^|\/)(?:tests?|spec|__tests__|integration-tests|e2e|fixtures?|__fixtures__|__mocks__)\/|(?:^|[/._-])(?:tests?|spec|e2e)(?:[._-]|$)|(?:Tests?|Spec)\.[a-z]+$/;
const formalPath =
  /(?:^|\/)\.ael\/.+\.k$|\.(?:lean|qnt|tla|dfy|als|smt2|bpl|fst|ivy|v|thy|agda|idr|why|mlw|pml|prism)$/i;

function scope(path: string): Scope {
  return {
    path,
    files: [],
    sources: [],
    tests: [],
    proofs: [],
    reports: [],
    manifests: [],
    ci: [],
    docs: [],
    decisions: [],
    specs: [],
    languages: [],
    entryPoints: [],
    gaps: [],
    maturity: 'empty',
  };
}

function subsystem(file: string, roots: Set<string>) {
  for (let parent = posix.dirname(file); parent !== '.'; parent = posix.dirname(parent)) {
    if (roots.has(parent)) {
      return parent;
    }
  }
  const parts = file.split('/');
  if (parts.length >= 3 && /^(?:packages|apps|services|modules|src|lib|examples)$/.test(parts[0])) {
    return parts.slice(0, 2).join('/');
  }
  return roots.has('.') || parts.length === 1 ? '.' : parts[0];
}

type Category = Exclude<keyof Scope, 'path' | 'languages' | 'maturity' | 'gaps'>;

function classify(file: string): Category[] {
  const name = posix.basename(file);
  if (
    /\.(?:lockb|lockfile|resolved|webp|avif|heic|ico|bmp|tiff?|ttf|otf|eot|m4[av]|mov|webm|wav|ogg|flac)$/i.test(
      name,
    )
  )
    return [];
  if (ci.test(file)) {
    return ['ci'];
  } else if (manifest.test(name)) {
    return ['manifests'];
  } else if (/\.tap$|^(?:junit|test[-_.]|testresults).*\.xml$/i.test(name)) {
    return ['reports'];
  } else if (/^(?:readme|changelog)$|\.(?:mdx?|rst|adoc|txt|feature)$/i.test(name)) {
    const categories: Category[] = ['docs'];
    if (/(?:^|\/)(?:adrs?|decisions?|rfcs?|product-direction)(?:[-./_]|$)/i.test(file)) {
      categories.push('decisions');
    }
    if (/(?:^|\/)(?:specs?|requirements?|contracts?)(?:[-./_]|$)|\.feature$/i.test(file)) {
      categories.push('specs');
    }
    return categories;
  } else if (/^(?:openapi|swagger|asyncapi)\.(?:json|ya?ml)$|\.(?:graphql|proto)$/i.test(name)) {
    return ['specs'];
  } else if (formalPath.test(file)) {
    return ['proofs'];
  } else if (
    !/\.(?:json[5l]?|ya?ml|toml|lock|ini|cfg|csv|tsv|dat|bin|xml|html|css|properties|mod|sum|itf|kdl)$/i.test(
      name,
    ) &&
    (posix.extname(name) || /(?:^|\/)(?:bin|scripts)\//.test(file))
  ) {
    return testPath.test(file) ? ['tests'] : ['sources'];
  }
  return [];
}

// Discovery avoids sampling sensitive paths. The gate still fingerprints source files
// under auth, token, env, build, target and similar names, without printing contents.
function excludeFromCoverage(part: string, top = true) {
  return (
    !part ||
    part.startsWith('.') ||
    /^(node_modules|vendor|third_party|dist|venv|__pycache__|_apalache-out)$/i.test(part) ||
    (top && part === 'coverage') ||
    /\.(?:generated|min)\./i.test(part) ||
    /\.(?:key|pem|pfx|p12|crt|tfvars|tfstate|log|db|sqlite|map|class|pyc|jar|wasm|o|so|exe|dll|dylib|zip|gz|tar|pdf|svg|png|jpe?g|gif|woff2?|mp[34])$/i.test(
      part,
    )
  );
}

export function sourcePaths(root: string) {
  const budget: Budget = { entries: 20000, bytes: 0, buffer: Buffer.alloc(0), truncated: false };
  const files = walk(root, budget, true);
  return { files, truncated: budget.truncated };
}

// Also classify changed paths beyond the scan budget, including deleted files.
export function isProductionSource(file: string): boolean {
  if (file.split('/').some((part, i) => excludeFromCoverage(part, i === 0))) {
    return false;
  }
  const normalized = file.replace(/(^|\/)src\/spec\//g, '$1src/');
  return classify(normalized).includes('sources');
}

function finish(s: Scope) {
  const labels = [...s.sources, ...s.tests, ...s.proofs].map((file) => {
    const ext = posix.extname(file).slice(1).toLowerCase();
    return languages.get(ext) ?? (file.includes('.ael/') ? 'AEL' : ext || 'unknown');
  });
  s.languages = [...new Set(labels)].sort();
  const tests = s.tests.length > 0;
  const formal = s.proofs.length > 0;
  if (formal) {
    s.maturity = tests ? 'mixed' : 'formal';
  } else if (tests) {
    s.maturity = 'tested';
  } else if (
    s.sources.length ||
    s.manifests.length ||
    s.specs.length ||
    s.decisions.length ||
    s.reports.length
  ) {
    s.maturity = 'unverified';
  }
  if (s.sources.length && !tests) {
    s.gaps.push('No local test files found. Check shared suites.');
  }
  if (tests && !s.reports.length) {
    s.gaps.push('Locate JUnit or TAP evidence for the relevant tests.');
  }
  if (formal) {
    s.gaps.push('Trace each contract or model to the production path and check the integration.');
  }
  if (s.sources.length && !s.specs.length) {
    s.gaps.push('Identify intended behavior and find or write a requirement.');
  }
  if (s.maturity === 'empty') {
    s.gaps.push('Start with one intended behavior and a failing example.');
  }
}

// Only resolve local paths to files already accepted by the walker. These are
// static hints, deliberately independent of build systems and package loaders.
function localImports(from: string, text: string, known: Set<string>) {
  const targets = new Set<string>();
  const folder = posix.dirname(from);
  const literals =
    /(?:\bfrom|\bimport|\brequire|#include)\s{0,32}\(?\s{0,32}['"]([.]{1,2}\/[^\r\n'"]{1,256})['"]/g;
  for (const [, ref] of text.matchAll(literals)) {
    const path = posix.join(folder, ref);
    const options = [
      path,
      path.replace(/\.js$/, '.ts'),
      path + '.ts',
      path + '.js',
      path + '/index.ts',
      path + '/index.js',
    ];
    const matched = options.find((to) => known.has(to));
    if (matched && matched !== from) {
      targets.add(matched);
    }
  }
  return targets;
}

export function inventory(root: string): Inventory {
  if (!lstatSync(root).isDirectory()) {
    throw new Error('Discovery requires a project directory.');
  }
  const budget: Budget = {
    entries: 20000,
    bytes: 16 * 1024 * 1024,
    buffer: Buffer.alloc(128 * 1024 + 1),
    truncated: false,
  };
  const files = walk(root, budget);
  const pathsTruncated = budget.truncated;
  const roots = new Set(
    files.filter((file) => manifest.test(posix.basename(file))).map((file) => posix.dirname(file)),
  );
  const imports: Inventory['imports'] = [];
  const known = new Set(files);
  const scopes = new Map<string, Scope>();
  const all = scope('.');
  const signals: Candidate[] = [];
  for (const file of files) {
    const path = subsystem(file, roots);
    const s = scopes.get(path) ?? scope(path);
    scopes.set(path, s);
    function record(category: Category) {
      s[category].push(file);
      all[category].push(file);
    }
    record('files');
    const categories = classify(file);
    for (const category of categories) {
      record(category);
    }
    const test = categories.includes('tests');
    if (!test && !categories.includes('sources')) {
      continue;
    }
    const text = sample(join(root, file), budget);
    for (const to of localImports(file, text, known)) {
      if (imports.length === 20000) {
        budget.truncated = true;
        break;
      }
      imports.push({ from: file, to });
    }
    const found = sourceCandidates(file, text, test);
    signals.push(...found);
    if (
      !test &&
      (/^(?:main|index|cli|app|server|__main__)\./i.test(posix.basename(file)) ||
        text.startsWith('#!') ||
        /\b(?:func|fn|int|void)\s+main\s*\(|__name__\s*==\s*['"]__main__['"]/.test(text))
    ) {
      record('entryPoints');
    }
    if (
      (file.endsWith('.rs') && /^[ \t]*verus!\s*[{(]/m.test(text)) ||
      /^[ \t]*\/\/@[ \t]*(?:contract|requires|ensures)\b/m.test(text)
    ) {
      record('proofs');
    }
  }
  for (const s of [all, ...scopes.values()]) {
    finish(s);
  }
  const fixes = historyCandidates(root, new Set([...all.sources, ...all.tests]));
  // Keep some examples of each kind even when one signal is very common.
  const candidates = [...fixes, ...signals].sort((a, b) => b.priority - a.priority);
  const counts = new Map<string, number>();
  const ranked = candidates.filter((item) => {
    const count = counts.get(item.kind) ?? 0;
    counts.set(item.kind, count + 1);
    return count < 20;
  });
  return {
    ...all,
    existing: all.maturity !== 'empty',
    imports,
    subsystems: [...scopes.values()],
    candidates: ranked,
    pathsTruncated,
    truncated: budget.truncated,
  };
}

export function formatInventory(inv: Inventory): string {
  const lines = [
    'Repository discovery (' + inv.maturity + '). File presence is a hint. No checks were run.',
    'Languages: ' + (inv.languages.join(', ') || 'none detected'),
  ];
  if (inv.truncated) {
    lines.push('Partial scan. A read failed or a resource limit was reached.');
  }
  for (const key of [
    'entryPoints',
    'manifests',
    'ci',
    'tests',
    'reports',
    'proofs',
    'docs',
    'decisions',
    'specs',
  ] as const) {
    if (inv[key].length) {
      lines.push(
        key +
          ' (' +
          inv[key].length +
          '): ' +
          inv[key].slice(0, 6).join(', ') +
          (inv[key].length > 6 ? ' …' : ''),
      );
    }
  }
  lines.push(String(inv.imports.length) + ' inferred local imports');
  for (const s of inv.subsystems.slice(0, 30)) {
    lines.push(
      s.path +
        ' [' +
        s.maturity +
        '] ' +
        s.sources.length +
        ' sources, ' +
        s.tests.length +
        ' tests, ' +
        s.proofs.length +
        ' formal files',
    );
  }
  lines.push(
    ...inv.gaps,
    'Inferred leads only. Confirm intent against requirements or decisions before adoption.',
  );
  for (const c of inv.candidates.slice(0, 15)) {
    lines.push(
      '  ' +
        c.kind +
        ' ' +
        c.file +
        (c.commit ? '@' + c.commit : ':' + c.line) +
        ' — ' +
        c.hypothesis +
        ' ' +
        c.review,
    );
  }
  return lines.join('\n');
}

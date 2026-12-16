import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, readFileSync } from 'node:fs';
import test from 'node:test';
import { marked } from 'marked';
import { parse } from 'yaml';

const read = (file) => readFileSync(file, 'utf8');
const readme = read('README.md');
const pkg = JSON.parse(read('package.json'));
const workflow = parse(read('.github/workflows/formal.yml'));
const inputs = workflow.on.workflow_call.inputs;
const manifest = JSON.parse(
  execFileSync(process.execPath, ['--import', 'tsx', 'src/cli/index.ts']),
);
const spec = read('examples/snooze/openspec/specs/worker/spec.md');
const normalize = (text) => text.trim().replaceAll(/\s+/g, ' ');

function table(tokens) {
  const grid = tokens.find((t) => t.type === 'table');
  assert.ok(grid, 'Missing worker decision table');
  return [grid.header, ...grid.rows].map((row) => row.map((cell) => cell.text));
}

function checkExample(tokens) {
  const contract = marked.lexer(spec);
  const promise = contract.find((t) => t.type === 'paragraph' && t.text.includes('SHALL'));
  assert.equal(
    normalize(tokens.find((t) => t.type === 'blockquote')?.text ?? ''),
    normalize(promise.text),
    'Worker promise changed',
  );
  assert.deepEqual(table(tokens), table(contract), 'Worker decision table changed');
  const evidence = spec.split('\n').filter((line) => /^- (Formal|Verify):/.test(line));
  assert.deepEqual(
    tokens.find((t) => t.type === 'code' && t.lang === 'markdown')?.text.split('\n'),
    evidence,
    'Worker links changed',
  );
  const guard = read('examples/snooze/worker.mjs')
    .split('\n')
    .find((line) => line.includes('queued && !snoozed'));
  assert.ok(guard, 'Missing worker guard');
  assert.equal(
    tokens.find((t) => t.type === 'code' && t.lang === 'diff')?.text,
    '-' + guard + '\n+' + guard.replace(' && !snoozed', ''),
    'Worker diff changed',
  );
}

function checkCommands(tokens) {
  const seen = new Set();
  marked.walkTokens(tokens, (token) => {
    if (
      token.type !== 'codespan' &&
      !(token.type === 'code' && ['sh', 'bash'].includes(token.lang))
    )
      return;
    for (const line of token.text.split('\n')) {
      const command = line.trim().split(/\s+#/)[0].replace(/^\.\//, '');
      if (!command.startsWith('specify ')) continue;
      const args = command.slice('specify '.length);
      const entry = manifest.commands.find((c) => args === c.name || args.startsWith(c.name + ' '));
      assert.ok(entry, 'Unknown README command: ' + command);
      seen.add(entry.name);
      const options = new Set([...manifest.global_options, ...entry.parameters.map((p) => p.name)]);
      for (const arg of args.split(/\s+/)) {
        if (arg.startsWith('-'))
          assert.ok(options.has(arg), 'Unknown option in ' + command + ': ' + arg);
      }
    }
  });
  for (const { name } of manifest.commands) assert.ok(seen.has(name), 'Document specify ' + name);
}

function checkPins(tokens) {
  const tag = 'v' + pkg.version;
  const install =
    'https://github.com/gm2211/specify/releases/download/' +
    tag +
    '/specify-' +
    pkg.version +
    '.tgz';
  const shell = tokens
    .filter((t) => t.type === 'code' && ['sh', 'bash'].includes(t.lang))
    .flatMap((t) => t.text.split('\n'));
  assert.ok(shell.includes('npm install --global ' + install), 'Use release ' + install);
  assert.ok(
    shell.includes(
      'npm install --global @informalsystems/quint@' + inputs['quint-version'].default,
    ),
    'Use CI Quint version',
  );
  const gate = shell.find((line) => line.startsWith('specify gate '));
  assert.ok(gate, 'Show the full strict gate against the PR base');
  assert.deepEqual(
    gate.split(/\s+/).slice(2),
    ['--policy', 'strict', '--base', 'origin/main', '--format', 'text'],
    'Show the full strict gate against the PR base',
  );
  const job = parse(tokens.find((t) => t.type === 'code' && t.lang === 'yaml').text).jobs.formal;
  assert.equal(job.uses, 'gm2211/specify/.github/workflows/formal.yml@' + tag);
  assert.equal(job.needs, 'test');
  for (const command of ['node demo.mjs', 'node demo.mjs --bug']) {
    assert.ok(
      shell.some((line) => line.split(/\s+#/)[0] === command),
      'Missing README demo: ' + command,
    );
  }
  assert.equal(inputs['specify-ref'].default, tag);
  assert.equal(job.with.policy, 'strict');
  assert.ok(job.with['test-reports-artifact'], 'Provide fresh reports');
  for (const key of Object.keys(job.with))
    assert.ok(Object.hasOwn(inputs, key), 'Unknown workflow input ' + key);
}

function checkPage(tokens) {
  let depth = 0;
  const images = new Set();
  assert.equal(
    tokens.filter((t) => t.type === 'heading' && t.depth === 1).length,
    1,
    'Use one page title',
  );
  marked.walkTokens(tokens, (token) => {
    if (token.type === 'heading') {
      assert.ok(token.depth <= depth + 1, 'Skipped heading level at ' + token.text);
      depth = token.depth;
    }
    if (token.type === 'paragraph')
      assert.ok(
        normalize(token.text).split(' ').length <= 65,
        'Shorten paragraph: ' + token.text.slice(0, 60),
      );
    if (token.type === 'code')
      assert.ok(
        token.text.split('\n').length <= 12,
        'Shorten code block: ' + token.text.slice(0, 60),
      );
    if (token.type === 'image') {
      assert.ok(token.text.trim(), 'Missing alt text for ' + token.href);
      images.add(token.href);
    }
    if (!['link', 'image'].includes(token.type) || /^https?:/.test(token.href)) return;
    const [path, anchor] = token.href.split('#');
    assert.ok(existsSync(path || 'README.md'), 'Broken link: ' + token.href);
    if (anchor) {
      const headings = marked.lexer(read(path || 'README.md')).filter((t) => t.type === 'heading');
      assert.ok(
        headings.some(
          (h) =>
            h.text
              .toLowerCase()
              .replaceAll(/[^\p{L}\p{N} _-]/gu, '')
              .replaceAll(' ', '-') === anchor,
        ),
        'Broken anchor: ' + token.href,
      );
    }
  });
  const shots = JSON.parse(read('docs/images/snooze.json'));
  for (const name of ['closed', 'open']) {
    const file = 'docs/images/snooze-' + name + '.png';
    assert.ok(images.has(file), 'Missing screenshot: ' + file);
    assert.equal(
      createHash('sha256').update(readFileSync(file)).digest('hex'),
      shots[name].sha256,
      'Review new screenshot: ' + file,
    );
  }
}

test('product-direction/README stays current', () => {
  const tokens = marked.lexer(readme);
  checkExample(tokens);
  checkCommands(tokens);
  checkPins(tokens);
  checkPage(tokens);
});

test('README lint rejects stale examples, stale flags and hard-to-scan Markdown', () => {
  for (const [before, after, check, reason] of [
    [/(Snoozed\s*\|\s*Ready\s*\|\s*)0/, '$1X', checkExample, /decision table/],
    ['main=Before', 'main=Worker', checkExample, /Worker links/],
    [
      /!\[[^\]]+\]\(docs\/images\/snooze-closed.png\)/,
      '![](docs/images/snooze-closed.png)',
      checkPage,
      /alt text/,
    ],
    ['--policy strict', '--unknown strict', checkCommands, /Unknown option/],
    ['--policy strict', '--policy warn', checkPins, /full strict gate/],
    ['--format text', '--format bogus', checkPins, /full strict gate/],
    ['node demo.mjs --bug', 'node demo.mjs --wrong', checkPins, /Missing README demo/],
    ['docs/formal.md#ci', 'docs/formal.md#gone', checkPage, /Broken anchor/],
    ['# Specify', '# Specify\n\n' + 'word '.repeat(66), checkPage, /Shorten paragraph/],
    ['releases/download/v', 'releases/download/old-', checkPins, /Use release/],
  ]) {
    assert.throws(() => check(marked.lexer(readme.replace(before, after))), reason);
  }
});

function checkoutRef(job) {
  const checkout = job.steps.find((step) => step.uses?.startsWith('actions/checkout@'));
  assert.ok(checkout, 'Missing checkout');
  return checkout.with?.ref ?? '${{ github.sha }}';
}

function checkWiring(jobs) {
  const core = jobs.check;
  const ref = checkoutRef(workflow.jobs.formal);
  assert.equal(checkoutRef(core), ref, 'Tests and gate must use the same revision');
  assert.ok(core.steps.some((step) => step.run === 'npm run check:core'));
  assert.equal(pkg.scripts.check, 'npm run check:core && node scripts/check-gates.mjs');
  assert.ok(pkg.scripts.quality.includes('npm run lint:readme'));
  const self = jobs['gate-self'];
  const upload = core.steps.find((step) => step.uses?.startsWith('actions/upload-artifact@'));
  assert.equal(self.needs, 'check');
  assert.equal(self.with['test-reports-artifact'], upload.with.name, 'Use the same test artifact');
  assert.equal(
    self.with['test-reports-path'] ?? inputs['test-reports-path'].default,
    upload.with.path.replace(/\/$/, ''),
    'Use the same reports directory',
  );
  for (const job of [self, jobs['formal-example']]) {
    assert.equal(job.uses, './.github/workflows/formal.yml');
    assert.equal(job.with['specify-ref'], ref, 'Build the CLI from the tested revision');
  }
}

test('ci-workflow/Local and CI checks agree', () => {
  const { jobs } = parse(read('.github/workflows/ci.yml'));
  checkWiring(jobs);
  jobs['gate-self'].with['test-reports-artifact'] = 'missing';
  assert.throws(() => checkWiring(jobs), /same test artifact/);
});

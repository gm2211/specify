import { join, resolve } from 'node:path';
import { tmpdir } from 'node:os';
import { gates, timeout } from './check-gates.mjs';
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import test from 'node:test';
import { marked } from 'marked';
import { parse } from 'yaml';

const read = (file) => readFileSync(file, 'utf8');
const readme = read('README.md');
const pkg = JSON.parse(read('package.json'));
const workflow = parse(read('.github/workflows/formal.yml'));
const inputs = workflow.on.workflow_call.inputs;
const manifest = JSON.parse(execFileSync('./specify'));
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
  const hosted = Object.keys(jobs).filter(
    (name) => jobs[name].uses === './.github/workflows/formal.yml',
  );
  assert.deepEqual(hosted.sort(), Object.keys(gates).sort(), 'Gate targets differ');
  for (const [name, local] of Object.entries(gates)) {
    const job = jobs[name];
    for (const [key, value] of Object.entries({ ...local, 'timeout-ms': timeout })) {
      assert.equal(job.with[key] ?? inputs[key].default, value, name + ' differs on ' + key);
    }
    assert.equal(job.uses, './.github/workflows/formal.yml');
    assert.equal(job.with['specify-ref'], ref, 'Build the CLI from the tested revision');
  }
}

test('ci-workflow/Local and CI checks agree', () => {
  const { jobs } = parse(read('.github/workflows/ci.yml'));
  checkWiring(jobs);
  assert.throws(
    () => checkWiring({ ...jobs, extra: jobs['formal-example'] }),
    /Gate targets differ/,
  );
  jobs['gate-self'].with.policy = 'warn';
  assert.throws(() => checkWiring(jobs), /differs on policy/);
  jobs['gate-self'].with.policy = 'strict';
  jobs['gate-self'].with['test-reports-artifact'] = 'missing';
  assert.throws(() => checkWiring(jobs), /same test artifact/);
});

const formalSteps = workflow.jobs.formal.steps;
const formalStep = (name) => formalSteps.find((step) => step.name === name);
const gate = formalStep('specify gate');
const ci = parse(read('.github/workflows/ci.yml'));

function workflowSandbox(t) {
  const dir = mkdtempSync(join(tmpdir(), 'specify-workflow-'));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const file = (name) => join(dir, name);
  const put = (name, contents, mode) => writeFileSync(file(name), contents, { mode });
  const get = (name) => read(file(name));
  const run = (script, settings = {}, stubs = '') => {
    const result = spawnSync('bash', ['-c', stubs + '\n' + script], {
      cwd: dir,
      encoding: 'utf8',
      env: {
        PATH: process.env.PATH,
        RUNNER_TEMP: dir,
        GITHUB_OUTPUT: file('output'),
        GITHUB_STEP_SUMMARY: file('summary'),
        GITHUB_PATH: file('path'),
        TIMEOUT_MS: inputs['timeout-ms'].default,
        POLICY: '',
        BASE_REF: '',
        USE_CACHE: 'true',
        TOOL_FILTER: '',
        USE_LEAN: 'false',
        ...settings,
      },
    });
    assert.ifError(result.error);
    return result;
  };
  return { file, put, get, run };
}

const recordGate = 'specify() { printf "%s\\n" "$@"; }';

test('ci-workflow/Reusable workflow', (t) => {
  const sandbox = workflowSandbox(t);
  const install = formalStep('Install Specify');
  assert.equal(install.env.REF, '${{ inputs.specify-ref }}');
  assert.match(install.run, /git .* fetch .* "\$REF"/);
  assert.match(install.run, /cargo build .* --bin specify --example linked-tools/);
  const select = formalStep('Select formal tools');
  assert.equal(inputs.tools.default, 'auto');
  assert.equal(select['working-directory'], '${{ inputs.root }}');
  assert.equal(gate['working-directory'], '${{ inputs.root }}');
  assert.equal(gate.env.TOOL_FILTER, '${{ steps.tools.outputs.filter }}');
  assert.ok(!Object.values(gate.env).includes('${{ inputs.change }}'));

  const selector = 'specify-src/target/debug/examples/linked-tools';
  mkdirSync(sandbox.file('specify-src/target/debug/examples'), { recursive: true });
  sandbox.put(selector, '#!/usr/bin/env bash\nprintf "quint,verus\\n"\n', 0o700);
  for (const [tools, outputs, filter] of [
    ['auto', 'quint=true\nverus=true\n', ''],
    ['lean', 'lean=true\n', 'lean'],
    ['quint, lean', 'quint=true\nlean=true\n', ''],
  ]) {
    sandbox.put('output', '');
    const selection = sandbox.run(select.run, { TOOLS: tools });
    assert.equal(selection.status, 0, selection.stderr);
    assert.equal(sandbox.get('output'), outputs + 'filter=' + filter + '\n');
    const result = sandbox.run(
      gate.run,
      { TOOL_FILTER: filter, POLICY: 'strict', TIMEOUT_MS: '123' },
      recordGate,
    );
    assert.equal(result.status, 0, result.stderr);
    assert.deepEqual(result.stdout.trimEnd().split('\n'), [
      'gate',
      '--root',
      '.',
      '--format',
      'markdown',
      '--timeout-ms',
      '123',
      '--policy',
      'strict',
      ...(filter ? ['--tool', filter] : []),
    ]);
  }
  mkdirSync(sandbox.file('.ael'));
  sandbox.put('.ael/kcl.mod', '[package]\n');
  sandbox.put('output', '');
  assert.equal(sandbox.run(select.run, { TOOLS: 'lean' }).status, 0);
  assert.equal(sandbox.get('output'), 'lean=true\nael=true\nfilter=lean\n');
  assert.notEqual(sandbox.run(select.run, { TOOLS: 'unknown' }).status, 0);
});

test('ci-workflow/Base ref and test reports', (t) => {
  const sandbox = workflowSandbox(t);
  assert.equal(gate.env.BASE_REF, '${{ github.event.pull_request.base.sha }}');
  const pull = sandbox.run(gate.run, { BASE_REF: 'base-sha' }, recordGate);
  assert.equal(pull.status, 0, pull.stderr);
  assert.match(pull.stdout, /\n--base\nHEAD\^1\n/);
  const push = sandbox.run(gate.run, {}, recordGate);
  assert.equal(push.status, 0, push.stderr);
  assert.doesNotMatch(push.stdout, /\n--base\n/);
  mkdirSync(sandbox.file('formal'));
  sandbox.put('formal/specify.json', '{"changeReview":true}');
  const previous = 'a'.repeat(40);
  const reviewed = sandbox.run(gate.run, { PUSH_BASE: previous }, recordGate);
  assert.equal(reviewed.status, 0, reviewed.stderr);
  assert.ok(reviewed.stdout.includes(`\n--base\n${previous}\n`));
  assert.equal(
    formalSteps.find((step) => step.uses?.startsWith('actions/checkout@')).with['fetch-depth'],
    0,
  );
  const download = formalSteps.find((step) => step.uses?.startsWith('actions/download-artifact@'));
  assert.ok(formalSteps.indexOf(download) < formalSteps.indexOf(gate));
  assert.equal(download.if, "inputs.test-reports-artifact != ''");
  assert.deepEqual(download.with, {
    name: '${{ inputs.test-reports-artifact }}',
    path: '${{ inputs.root }}/${{ inputs.test-reports-path }}',
  });
  checkWiring(ci.jobs);
});

test('ci-workflow/Checksum-pinned tools', (t) => {
  const sandbox = workflowSandbox(t);
  const noInstall =
    'npm() { echo unexpected-install >&2; exit 80; }\n' +
    'tar() { echo unexpected-extract >&2; exit 81; }\n' +
    'unzip() { echo unexpected-extract >&2; exit 82; }\n';
  const fakeDownload = 'curl() { while [ "$#" -gt 2 ]; do shift; done; printf tampered > "$1"; }\n';
  const portability =
    'base64() { command base64 | tr -d "\\n"; }\n' +
    'sha256sum() { local expected archive; read -r expected archive; ' +
    'local actual; actual=$(openssl dgst -sha256 "$archive"); ' +
    'if [[ "${actual##* }" != "$expected" ]]; then echo checksum-mismatch >&2; return 1; fi; }\n';
  const installers = formalSteps.filter((step) => step.name?.includes('checksum-verified'));
  assert.equal(installers.length, 5);
  for (const installer of installers) {
    const env = Object.fromEntries(
      Object.entries(installer.env ?? {}).map(([key, expression]) => {
        const input = expression.match(/inputs\.([\w-]+)/)[1];
        return [key, inputs[input].default];
      }),
    );
    const lemmaScript = installer.if.includes('lemmascript');
    let script = lemmaScript ? read('scripts/install-lemmascript.sh') : installer.run;
    if (env.AEL_VERSION) {
      const core = ci.jobs.check.steps.find((step) => step.run === 'bash scripts/install-ael.sh');
      assert.deepEqual(core.env, env);
      assert.equal(installer.run, 'bash "$RUNNER_TEMP/specify-src/scripts/install-ael.sh"');
      script = read('scripts/install-ael.sh');
    }
    const checkTampered = (overrides = {}, stubs = '') => {
      const result = sandbox.run(
        script,
        { ...env, ...overrides },
        fakeDownload + portability + noInstall + stubs,
      );
      assert.equal(result.status, 1, installer.name + '\n' + result.stderr);
      assert.match(result.stderr, /checksum[ -]mismatch/);
      assert.doesNotMatch(result.stderr, /unexpected-/);
      return result.stderr;
    };
    checkTampered();
    if (env.QUINT_INTEGRITY || lemmaScript) {
      // Let the registry tarball pass so the next download reaches its independent check.
      const registryDigest = lemmaScript
        ? script.match(/^expected='([^']+)'$/m)[1]
        : env.QUINT_INTEGRITY.slice('sha512-'.length);
      const stderr = checkTampered(
        { REGISTRY_DIGEST: registryDigest },
        'base64() { cat >/dev/null; printf "%s" "$REGISTRY_DIGEST"; }\n' + 'npm() { return 0; }\n',
      );
      assert.equal(stderr.trim(), 'checksum-mismatch');
    }
  }
});

test('ci-workflow/Results in the job summary', (t) => {
  const sandbox = workflowSandbox(t);
  const table = '| Requirement | Status |\n| Example | FAIL |';
  const result = sandbox.run(
    gate.run,
    { TABLE: table },
    'specify() { printf "%s\\n" "$TABLE"; return 7; }',
  );
  assert.equal(result.status, 7, result.stderr);
  assert.equal(result.stdout, table + '\n');
  assert.equal(sandbox.get('summary'), '## Specify gate\n\n' + table + '\n');
});

test('ci-workflow/Gate result cache', (t) => {
  const sandbox = workflowSandbox(t);
  assert.equal(inputs.cache.default, true);
  assert.equal(gate.env.USE_CACHE, '${{ inputs.cache }}');
  const restore = formalStep('Restore gate cache');
  const save = formalStep('Save gate cache');
  assert.ok(restore.uses.startsWith('actions/cache/restore@'));
  assert.ok(save.uses.startsWith('actions/cache/save@'));
  assert.equal(restore.if, 'inputs.cache');
  assert.match(save.if, /steps\.gate-cache\.outputs\.cache-primary-key != ''/);
  assert.equal(restore.with.path, '${{ inputs.root }}/.specify/cache/gate');
  assert.equal(save.with.path, restore.with.path);
  assert.equal(save.with.key, '${{ steps.gate-cache.outputs.cache-primary-key }}');
  for (const value of ['specify-ref', 'quint-version', 'apalache-version', 'lean-version']) {
    assert.ok(restore.with.key.includes('inputs.' + value));
  }
  assert.match(restore.with.key, /hashFiles.*\*\.qnt.*\*\.lean/);
  for (const enabled of ['true', 'false']) {
    const result = sandbox.run(gate.run, { USE_CACHE: enabled }, recordGate);
    assert.equal(result.status, 0, result.stderr);
    assert.equal(result.stdout.includes('--no-cache'), enabled === 'false');
  }
});

test('ci-workflow/Gate run records', (t) => {
  const sandbox = workflowSandbox(t);
  const { records, formal } = workflow.jobs;
  assert.deepEqual(formal.permissions, { contents: 'read' });
  assert.equal(records.permissions, undefined, 'Use the permissions the caller grants');
  assert.ok(!records.steps.some((step) => step.uses?.startsWith('actions/checkout@')));
  assert.equal(inputs['push-records'].default, true);
  assert.equal(gate.env.SPECIFY_GATE_PUSH_RECORDS, '0');
  const [download, push] = records.steps;
  assert.equal(download.with.name, formalStep('Upload gate run records').with.name);
  assert.equal(push['continue-on-error'], true);
  const env = { TOKEN: 'none', REMOTE: sandbox.file('origin.git') };
  // Nothing recorded: nothing to do.
  assert.equal(sandbox.run(push.run, env).status, 0);
  const git = (...args) =>
    execFileSync('git', ['-C', sandbox.file('origin.git'), ...args], { encoding: 'utf8' });
  execFileSync('git', ['init', '-q', '--bare', sandbox.file('origin.git')]);
  mkdirSync(sandbox.file('records'));
  const commit = 'a'.repeat(40);
  for (const time of ['first', 'second']) {
    sandbox.put('records/specify-gate.jsonl', JSON.stringify({ time, commit }) + '\n');
    rmSync(sandbox.file('notes'), { recursive: true, force: true });
    const result = sandbox.run(push.run, env);
    assert.equal(result.status, 0, result.stderr);
    assert.equal(result.stdout, '');
  }
  const note = git('notes', '--ref=specify-gate', 'show', commit);
  assert.match(note, /first[\s\S]*second/);
  rmSync(sandbox.file('notes'), { recursive: true, force: true });
  const denied = sandbox.run(push.run, { ...env, REMOTE: sandbox.file('missing.git') });
  assert.equal(denied.status, 0, denied.stderr);
  assert.match(denied.stdout, /not pushed/);
});

test('ci-workflow/Opt-in pull request comment', (t) => {
  const sandbox = workflowSandbox(t);
  const comments = parse(read('.github/workflows/gate-comment.yml'));
  assert.equal(workflow.permissions, undefined);
  assert.deepEqual(workflow.jobs.formal.permissions, { contents: 'read' });
  assert.ok(!Object.keys(inputs).some((name) => name.includes('comment')));
  assert.deepEqual(comments.permissions, { 'pull-requests': 'write' });
  assert.equal(
    comments.on.workflow_call.inputs.artifact.default,
    inputs['gate-table-artifact'].default,
  );
  const [download, post] = comments.jobs.comment.steps;
  assert.equal(download.with.name, '${{ inputs.artifact }}');
  assert.equal(download.with.path, '${{ runner.temp }}/gate-table');
  assert.deepEqual(formalStep('Upload gate table').with.path.trim().split('\n'), [
    '${{ runner.temp }}/formal.md',
    '${{ runner.temp }}/pr-spec.md',
    '${{ runner.temp }}/waivers.md',
  ]);
  const { approvals, formal } = workflow.jobs;
  assert.equal(approvals.permissions, undefined, 'Use the permissions the caller grants');
  assert.ok(!approvals.steps.some((step) => step.uses), 'The reviews job runs no project code');
  assert.equal(formal.needs, 'approvals');
  assert.equal(gate.env.SPECIFY_PR_REVIEWS, '${{ needs.approvals.outputs.reviews }}');
  assert.equal(gate.env.SPECIFY_WAIVERS_SUMMARY, '${{ runner.temp }}/waivers.md');
  const fetched = sandbox.run(
    approvals.steps[0].run,
    { REPO: 'owner/repo', PR: '42' },
    'gh() { printf \'{"login":"owner","state":"APPROVED","commit":"abc"}\\n\'; }',
  );
  assert.equal(fetched.status, 0, fetched.stderr);
  assert.equal(
    sandbox.get('output').trim().split('\n').at(-1),
    'reviews=[{"login":"owner","state":"APPROVED","commit":"abc"}]',
  );
  const preview = formalStep('Summarize proposed requirements');
  assert.equal(preview['working-directory'], '${{ inputs.root }}');
  assert.equal(sandbox.run(preview.run, {}, recordGate).status, 0);
  assert.equal(sandbox.get('pr-spec.md'), 'pr-spec\n--base\nHEAD^1\n--format\nmarkdown\n');
  assert.equal(sandbox.get('summary'), sandbox.get('pr-spec.md'));
  assert.equal(formalStep('Upload gate table').with.name, '${{ inputs.gate-table-artifact }}');
  mkdirSync(sandbox.file('gate-table'));
  sandbox.put('gate-table/formal.md', '| Gate table |\n');
  sandbox.put('gate-table/pr-spec.md', '## Spec changes\n');
  sandbox.put('gate-table/waivers.md', '### Waivers (1)\n');
  const gh =
    'gh() { if [[ "$2" == --paginate ]]; then printf "%s" "$EXISTING"; ' +
    'elif [[ "$2" == */pulls/42 ]]; then printf abc1234; ' +
    'else printf "%s %s\\n" "$3" "$4" > "$RUNNER_TEMP/request"; fi; }';
  for (const [existing, expected] of [
    ['', 'POST repos/owner/repo/issues/42/comments'],
    ['19', 'PATCH repos/owner/repo/issues/comments/19'],
  ]) {
    const result = sandbox.run(
      post.run,
      {
        HEAD_SHA: 'abc1234',
        RUN_URL: 'https://example.org/run',
        EXISTING: existing,
        REPO: 'owner/repo',
        PR: '42',
      },
      gh,
    );
    assert.equal(result.status, 0, result.stderr);
    assert.equal(sandbox.get('request').trim(), expected);
    assert.match(
      sandbox.get('comment.md'),
      /^<!-- specify-gate -->[\s\S]*## Spec changes[\s\S]*<details>[\s\S]*\| Gate table \|/,
    );
  }
});

test('ci-workflow/Lean projects', (t) => {
  const sandbox = workflowSandbox(t);
  const build = formalStep('Build Lean project');
  assert.equal(build['working-directory'], '${{ inputs.root }}');
  assert.equal(build.run, 'lake build');
  assert.match(build.if, /steps\.tools\.outputs\.lean == 'true'.*lakefile\.lean.*lakefile\.toml/);
  assert.equal(gate.env.USE_LEAN, '${{ steps.tools.outputs.lean }}');
  const lake = 'lake() { printf "%s\\n" "$@"; }';
  const check = (expected) => {
    const result = sandbox.run(gate.run, { USE_LEAN: 'true' }, recordGate + '\n' + lake);
    assert.equal(result.status, 0, result.stderr);
    assert.ok(result.stdout.startsWith(expected), result.stdout);
  };
  check('gate\n');
  for (const lakefile of ['lakefile.toml', 'lakefile.lean']) {
    sandbox.put(lakefile, '');
    check('env\nspecify\ngate\n');
    rmSync(sandbox.file(lakefile));
  }
});

test('ci-workflow/Release tarballs', (t) => {
  const sandbox = workflowSandbox(t);
  const release = parse(read('.github/workflows/release.yml'));
  assert.deepEqual(release.on.push.branches, ['main']);
  const job = release.jobs.release;
  assert.equal(job.needs, 'native');
  const find = job.steps.find((step) => step.id === 'version');
  const publish = job.steps.find((step) => step.name === 'Publish the release');
  const pack = job.steps.find((step) => step.run?.includes('npm pack'));
  for (const step of [pack, publish]) {
    assert.equal(step.if, "steps.version.outputs.exists == 'false'");
  }
  sandbox.put('package.json', '{"version":"0.8.2"}');
  for (const status of [0, 1]) {
    sandbox.put('output', '');
    const result = sandbox.run(
      find.run,
      { VIEW_STATUS: String(status) },
      'gh() { return "$VIEW_STATUS"; }',
    );
    assert.equal(result.status, 0, result.stderr);
    assert.equal(sandbox.get('output'), 'tag=v0.8.2\nexists=' + (status === 0) + '\n');
  }
  const tarball = 'specify-0.8.2.tgz';
  sandbox.put(tarball, 'package bytes');
  const result = sandbox.run(
    publish.run,
    { TAG: 'v0.8.2', GITHUB_SHA: 'checked-out-revision' },
    'sha256sum() { shasum -a 256 "$@"; }\ngh() { printf "%s\\n" "$@"; }',
  );
  assert.equal(result.status, 0, result.stderr);
  assert.equal(
    sandbox.get('SHA256SUMS'),
    createHash('sha256').update('package bytes').digest('hex') + '  ' + tarball + '\n',
  );
  assert.deepEqual(result.stdout.trimEnd().split('\n').slice(0, 7), [
    'release',
    'create',
    'v0.8.2',
    tarball,
    'SHA256SUMS',
    '--target',
    'checked-out-revision',
  ]);
});

test('ci-workflow/Release retry', (t) => {
  const sandbox = workflowSandbox(t);
  const retryWorkflow = parse(read('.github/workflows/release-retry.yml'));
  assert.deepEqual(retryWorkflow.on.workflow_run, { workflows: ['Release'], types: ['completed'] });
  const retry = retryWorkflow.jobs.retry;
  assert.equal(
    retry.if,
    "github.event.workflow_run.conclusion == 'failure' && github.event.workflow_run.run_attempt < 3",
  );
  const rerun = retry.steps[0];
  const stub = 'gh() { if [ "$2" = "-X" ]; then echo "POST $4"; else echo "$CANCELLED"; fi; }';
  for (const [cancelled, expected] of [
    ['1', /POST repos\/acme\/specify\/actions\/runs\/42\/rerun-failed-jobs/],
    ['0', /not retrying/],
  ]) {
    const outcome = sandbox.run(
      rerun.run,
      { REPO: 'acme/specify', RUN_ID: '42', ATTEMPT: '1', CANCELLED: cancelled },
      stub,
    );
    assert.equal(outcome.status, 0, outcome.stderr);
    assert.match(outcome.stdout, expected);
    if (cancelled === '0') assert.doesNotMatch(outcome.stdout, /POST/);
  }
});

test('local gates keep both reports and fail without any workflow files', (t) => {
  const cwd = mkdtempSync(join(tmpdir(), 'local-gates-'));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  writeFileSync(join(cwd, 'specify'), '#!/bin/sh\necho "$@"\n[ "$3" != "." ]\n', { mode: 0o755 });
  const env = { PATH: process.env.PATH, HOME: cwd, SPECIFY_BASE: 'HEAD' };
  execFileSync('git', ['init', '-q'], { cwd, env });
  execFileSync(
    'git',
    [
      '-c',
      'user.name=Fixture',
      '-c',
      'user.email=test@example.org',
      'commit',
      '--allow-empty',
      '-qm',
      'base',
    ],
    { cwd, env },
  );
  const run = spawnSync(process.execPath, [resolve('scripts/check-gates.mjs')], {
    cwd,
    encoding: 'utf8',
    env,
  });
  assert.equal(run.status, 1, run.stderr);
  assert.match(
    read(join(cwd, 'reports/gate-self.md')),
    /--base HEAD --format markdown --no-cache .*--policy strict/,
  );
  assert.match(
    read(join(cwd, 'reports/formal-example.md')),
    /--root examples\/counter --base HEAD/,
  );
});

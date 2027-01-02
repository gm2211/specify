import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';

const native = join(process.env.CARGO_TARGET_DIR || 'target', 'debug', 'specify');
const fixture = (name) => JSON.parse(readFileSync(`examples/shadow/${name}.json`, 'utf8'));

test('shadow pilot replays frozen observations', (t) => {
  const root = mkdtempSync(join(tmpdir(), 'specify-shadow-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const save = (name, data) => writeFileSync(join(root, name), JSON.stringify(data));
  const args = [
    'shadow',
    '--policy-file',
    join(root, 'policy.json'),
    '--input',
    join(root, 'run.json'),
    '--json',
  ];
  function check(name, id, reason, edit) {
    const policy = fixture('policy');
    const run = fixture('run');
    const [core, caller] = run.observations;
    run.tree = core.tree = caller.tree = name;
    edit({ policy, run, core, caller });
    save('policy.json', policy);
    save('run.json', run);
    const expected =
      reason === 'satisfied'
        ? 'satisfied'
        : reason === 'counterexample'
          ? 'violated'
          : 'inconclusive';
    for (const exe of [native, 'bin/specify']) {
      for (let i = 1; i <= 3; i++) {
        const label = `${name} via ${exe}, trial ${i}`;
        const p = spawnSync(exe, args, {
          encoding: 'utf8',
          env: { ...process.env, CI: exe === native ? undefined : 'true' },
          timeout: 10000,
        });
        if (p.error) throw p.error;
        assert.equal(p.status, 0, `${label}: ${p.stderr}`);
        const result = JSON.parse(p.stdout);
        assert.equal(result.proofCredit, false, label);
        assert.equal(result.mode, 'shadow', label);
        assert.equal(result.trust, 'simulated', label);
        assert.equal(result.claims.length, policy.claims.length, label);
        const claim = result.claims.find((c) => c.id === id);
        assert.equal(claim?.reason, reason, label);
        assert.equal(claim.status, expected, label);
        assert.equal(result.status, expected, label);
      }
    }
  }
  // These are synthetic observations, including the refactors and defects. No evidence is
  // inferred from a fixture's name, and no verifier is executed by this replay.

  check('original', 'core', 'satisfied', () => {});
  for (const tree of ['guard-clause', 'checked-subtract', 'helper-extraction'])
    check(tree, 'caller', 'satisfied', () => {});
  for (const defect of ['overdraft', 'wrong-update', 'boundary'])
    check(defect, 'core', 'counterexample', ({ core }) => {
      core.status = 'counterexample';
    });
  for (const defect of ['missing-authorization', 'bypass'])
    check(defect, 'caller', 'counterexample', ({ caller }) => {
      caller.status = 'counterexample';
    });
  check('vacuous', 'core', 'domain', ({ core }) => {
    core.reachable = false;
  });
  check('assumption-restricts-inputs', 'core', 'domain', ({ core }) => {
    core.domainChecked = false;
  });
  check('weaker-contract', 'core', 'binding', ({ core }) => {
    core.claim.property = 'true';
  });
  check('timeout-as-negative', 'core', 'control', ({ core }) => {
    core.control.kind = 'timeout';
  });
  check('wrong-property', 'core', 'control', ({ core }) => {
    core.control.property = 'unrelated';
  });
  check('wrong-mutation', 'core', 'control', ({ core }) => {
    core.control.id = 'bypass';
  });
  check('multiple-changes', 'core', 'control', ({ core }) => {
    core.control.isolated = false;
  });
  check('timeout', 'core', 'incomplete', ({ core }) => {
    core.status = 'timeout';
  });
  check('unsupported', 'core', 'incomplete', ({ core }) => {
    core.status = 'unsupported';
  });
  check('bounded-only', 'core', 'incomplete', ({ core }) => {
    core.complete = false;
  });
  check('unwind-failed', 'core', 'unwind', ({ core }) => {
    core.unwinding = false;
  });
  check('stale-report', 'core', 'binding', ({ core }) => {
    core.subject = 'report';
    core.runId = 'old';
  });
  check('zero-match', 'caller', 'inventory', ({ run }) => {
    run.observations.pop();
  });
  check('forged-report', 'core', 'subject', ({ core }) => {
    core.subject = 'report';
  });
  check('translated-precision-loss', 'core', 'subject', ({ core }) => {
    core.subject = 'translated';
  });
  check('unrefined-model', 'core', 'subject', ({ core }) => {
    core.subject = 'model';
  });
  check('nonshipping-copy', 'core', 'binding', ({ core }) => {
    core.claim.target = 'copy::withdraw';
  });
  check('wrong-tree', 'caller', 'binding', ({ caller }) => {
    caller.tree = 'xyz';
  });
  check('new-caller', 'core', 'callers', ({ core }) => {
    core.inventoryChecked = false;
  });
  check('named-only', 'core', 'satisfied', ({ policy, core }) => {
    policy.claims[0].allCallers = core.claim.allCallers = false;
    core.inventoryChecked = false;
  });
  check('stub-mismatch', 'caller', 'premise', ({ policy, caller }) => {
    policy.claims[1].domain = caller.claim.domain = 'u16 x u16 x bool';
  });
  check('circular', 'caller', 'premise', ({ policy, core }) => {
    policy.claims[0].requires = core.claim.requires = ['caller'];
  });
  check('deleted-obligation', 'core', 'inventory', ({ run }) => {
    run.observations.shift();
  });
  check('duplicate', 'core', 'inventory', ({ run, core }) => {
    run.observations.push(core);
  });
  check('contradictory-witness', 'caller', 'contradiction', ({ caller }) => {
    caller.contradiction = true;
  });
  check('untrusted-run', 'core', 'integrity', ({ run }) => {
    run.isolated = false;
  });

  const malformed = fixture('run');
  const first = malformed.observations[0];
  first.control = Object.values(first.control);
  save('policy.json', fixture('policy'));
  save('run.json', malformed);
  assert.equal(spawnSync(native, args).status, 10);
  save('run.json', fixture('run'));

  for (const edit of [
    (claims) => {
      claims.length = 0;
    },
    (claims) => {
      claims[1].id = claims[0].id;
    },
    (claims) => {
      claims[0].method = 'search';
    },
    (claims) => {
      claims[0].tool = 'crosshair@1';
    },
  ]) {
    const policy = fixture('policy');
    edit(policy.claims);
    save('policy.json', policy);
    const p = spawnSync(native, args, { encoding: 'utf8', timeout: 10000 });
    assert.equal(p.status, 10, p.stdout + p.stderr);
  }
});

test('shadow admission names every missing live-proof requirement', (t) => {
  const root = mkdtempSync(join(tmpdir(), 'specify-admission-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const digests = { tree: 't1', dependencies: 'd1', toolchain: 'c1', inventory: 'i1' };
  const admit = (edit) => {
    const run = fixture('run');
    run.provenance = {
      outputIsolated: true,
      protected: true,
      assumptionsDischarged: true,
      ...digests,
      corpus: { lockedControl: true, mutation: true, repair: true },
    };
    for (const o of run.observations) o.binding = { ...digests };
    edit(run);
    writeFileSync(join(root, 'policy.json'), JSON.stringify(fixture('policy')));
    writeFileSync(join(root, 'run.json'), JSON.stringify(run));
    const p = spawnSync(
      native,
      [
        'shadow',
        '--policy-file',
        join(root, 'policy.json'),
        '--input',
        join(root, 'run.json'),
        '--json',
      ],
      { encoding: 'utf8', timeout: 10000 },
    );
    assert.equal(p.status, 0, p.stderr);
    const result = JSON.parse(p.stdout);
    assert.equal(result.proofCredit, false);
    assert.equal(result.admission.creditEnabled, false);
    return result;
  };
  // The sample tree is "abc", so bind the digests to it.
  digests.tree = 'abc';
  const ok = admit(() => {});
  assert.equal(ok.admission.eligible, true);
  const blockers = (edit) => admit(edit).claims[0].admission.blockers;
  assert.deepEqual(
    blockers((r) => delete r.provenance),
    ['provenance'],
  );
  assert.deepEqual(
    blockers((r) => (r.provenance.outputIsolated = false)),
    ['output'],
  );
  assert.deepEqual(
    blockers((r) => (r.provenance.protected = false)),
    ['protected'],
  );
  assert.deepEqual(
    blockers((r) => (r.provenance.assumptionsDischarged = false)),
    ['assumptions'],
  );
  assert.deepEqual(
    blockers((r) => (r.provenance.corpus.repair = false)),
    ['corpus'],
  );
  assert.deepEqual(
    blockers((r) => (r.observations[0].binding.toolchain = 'other')),
    ['binding'],
  );
  assert.deepEqual(
    blockers((r) => delete r.observations[0].binding),
    ['binding'],
  );
  assert.deepEqual(
    blockers((r) => (r.observations[0].status = 'timeout')),
    ['decision'],
  );
});

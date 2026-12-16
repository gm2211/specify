import fs from 'node:fs';
import path from 'node:path';
import { loadConfig } from './config.js';
import { evidencePaths, type Impact } from './drift.js';
import { listActiveChanges, scanOpenSpec } from './openspec.js';
import { evaluatePolicy } from './policy.js';
import { checkVerifyLinks, loadTestReports } from './verify.js';
import type { Discovery } from './discovery.js';

export const steps = [
  'For an HTML walkthrough, run specify investigate --walkthrough --deep. Use the brief to explain the design, trace a behavior, surface evidence gaps and write one offline HTML file for the reader.',
  'Run specify discover before setup. Inspect existing specs, CI and tests. For empty projects start with a decision and two contrasting examples. Preserve existing verification.',
  'Choose one observable behavior. Compare user intent, docs, history and tests against the production caller. Treat mined assertions as hypotheses. Record contradictions and ask about unresolved intent.',
  'Write the SHALL rule, assumptions, normal case, boundary and falsifier first. For stateful paths generate sequences including retries and failures. For pure decisions enumerate small domains or check a metamorphic relation.',
  'Minimize a violating input. Run a native test through the real caller on the original revision and a passing control. Record command, revision, expected and observed result. Separate code bugs, stale specs, weak checks and unresolved hypotheses.',
  'For a confirmed defect write a formal property independently of the fix. Check it against the old model or a meaningful mutation. Replay the counterexample in production code. Inspect input translation, return values and side effects.',
  'Use specify init --tools none where needed. Preview specify capture --input finding.json for a new invariant, then add --write for review. For existing requirements propose a MODIFIED delta retaining prior links.',
  'Validate with openspec validate <change> --strict. Rerun the native test after fixing, configure fresh TAP or JUnit in formal/specify.json, run specify status --change <change> and specify gate --policy strict. Report unrelated debt separately.',
  'Review the English rule, formal statement, production correspondence and bounds separately. Archive accepted changes with OpenSpec, refresh specify lock and run specify drift --base <ref> and the gate in CI. Never weaken a check just to pass.',
];

export interface Focus {
  change?: string;
  requirement?: string;
  report?: string;
}

export function status(root: string, focus: Focus) {
  const config = loadConfig(root);
  const reports = focus.report ? [focus.report] : config.testReports;
  const changes = listActiveChanges(root);
  if (focus.change !== undefined && !changes.includes(focus.change))
    throw new Error('Unknown active change: ' + focus.change);
  const initialized = fs.existsSync(path.join(root, 'openspec', 'specs'));
  const scan = initialized ? scanOpenSpec(root, focus.change) : undefined;
  const results = scan ? checkVerifyLinks(scan.verifies, loadTestReports(root, reports)) : [];
  const policy = scan ? evaluatePolicy(scan) : [];
  const requirements = (scan?.requirements ?? [])
    .filter((r) => !focus.requirement || r.requirementId === focus.requirement)
    .map((r) => {
      const id = r.requirementId;
      const paths = evidencePaths(r);
      const tests = results.filter((t) => t.requirementId === id);
      const links = scan?.references.filter((ref) => ref.requirementId === id) ?? [];
      const gaps = policy.filter((g) => g.requirementId === id).map((g) => g.message);
      if (!paths.implementation.length) gaps.push('Trace production caller');
      if (!paths.tests.length) gaps.push('Identify native test source');
      if (!tests.length) gaps.push('Add native regression');
      if (links.some((ref) => ref.error)) gaps.push('Repair invalid formal declaration');
      return {
        requirementId: id,
        source: r.source,
        text: r.text,
        implementation: paths.implementation,
        testSources: paths.tests,
        tests,
        links,
        waivers: scan?.waivers.filter((w) => w.requirementId === id),
        gaps,
      };
    });
  if (focus.requirement && !requirements.length)
    throw new Error('Unknown requirement: ' + focus.requirement);
  return {
    initialized,
    policy: config.policy,
    reports,
    changes,
    change: focus.change,
    requirements,
    scope:
      'Declarations and supplied test reports only. Report freshness unknown. Run specify gate for formal results.',
  };
}

export function investigate(
  state: ReturnType<typeof status>,
  inventory: Discovery,
  drift: Impact,
  focus: Focus,
) {
  const paths = new Set([...inventory.files.map((file) => file.path), ...inventory.deleted]);
  const { area, changed } = inventory.scope;
  const requirements = state.requirements
    .flatMap((row) => {
      const changes =
        drift.requirements.find((r) => r.requirementId === row.requirementId)?.changes ?? [];
      const related = [
        row.source.file,
        ...row.implementation,
        ...row.testSources,
        ...row.links.map((l) => l.check?.file),
        ...changes.map((c) => c.path),
      ];
      // Explicit bindings still apply to languages the inventory cannot classify.
      const inArea = (file: string) => !area || file === area || file.startsWith(area + '/');
      const relevant = related.some(
        (file) =>
          file &&
          inArea(file) &&
          (!changed || paths.has(file) || changes.some((change) => change.path === file)),
      );
      if (!focus.requirement && !relevant) return [];
      const failed = row.tests.some((t) => t.status === 'failed');
      const broken = changes.some((c) => c.severity === 'mismatch');
      const missing = row.tests.some((t) => !t.ok) || row.gaps.length > 0;
      const action = failed
        ? 'Reproduce reported failure and minimize the input'
        : broken
          ? 'Repair mismatched evidence'
          : changes.length
            ? 'Replay changed behavior against the rule'
            : missing
              ? 'Fill evidence gaps'
              : 'Try a boundary mutation through the caller';
      const priority = failed ? 1 : broken ? 2 : changes.length ? 3 : missing ? 4 : 5;
      return [{ ...row, changes, priority, action }];
    })
    .sort((a, b) => a.priority - b.priority);
  return { ...state, requirements, inventory, drift, steps };
}

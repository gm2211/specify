import { boundFile } from './bindings.js';
import { checkMutations } from './mutants.js';
import { checkConformance } from './observations.js';
import { checkRefinement } from './refinement.js';
import type { OpenSpecRequirement, Binding } from './openspec.js';

export interface BoundResult {
  requirementId: string;
  kind: string;
  scope: string;
  valid: boolean;
  detail: string;
}

function evaluate(
  root: string,
  requirementId: string,
  binding: Extract<Binding, { kind: 'Evidence' }>,
): BoundResult {
  const { tool: kind, report, file } = binding;
  boundFile(root, report);
  if (kind === 'mutate') {
    const { valid, scope, results, message } = checkMutations(root, report, file, requirementId);
    return { requirementId, kind, valid, scope, detail: message ?? `${results.length} killed` };
  }
  if (kind === 'refine') {
    const { valid, scope, matched, total, failures } = checkRefinement(
      root,
      report,
      file,
      requirementId,
    );
    return {
      requirementId,
      kind,
      valid,
      scope,
      detail: `${matched}/${total} cases ${failures.join(', ')}`.trim(),
    };
  }
  const { valid, scope, checked, failures } = checkConformance(root, report, file, requirementId);
  return {
    requirementId,
    kind,
    valid,
    scope,
    detail:
      `${checked} observations ${failures.map((f) => (f.line ? 'line ' + f.line + ': ' : '') + f.message).join(', ')}`.trim(),
  };
}

export function checkBindings(
  root: string,
  requirements: OpenSpecRequirement[],
  skip = false,
): BoundResult[] {
  const results: BoundResult[] = [];
  for (const { requirementId, bindings, bindingErrors } of requirements) {
    for (const detail of bindingErrors ?? [])
      results.push({ requirementId, kind: 'directive', scope: 'binding', valid: false, detail });
    for (const binding of bindings ?? []) {
      try {
        boundFile(root, binding.file);
        if (binding.kind === 'Evidence' && !skip)
          results.push(evaluate(root, requirementId, binding));
      } catch (error) {
        results.push({
          requirementId,
          kind: binding.kind === 'Evidence' ? binding.tool : binding.kind,
          scope: 'binding',
          valid: false,
          detail: String(error),
        });
      }
    }
  }
  return results;
}

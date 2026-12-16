//@ contract Only unchanged main-spec gaps recorded during incremental adoption may be downgraded to warnings.
//@ ensures \result ==> incremental && recorded && !proposal
//@ ensures incremental && recorded && !proposal ==> \result
export function allowCoverageGap(
  incremental: boolean,
  recorded: boolean,
  proposal: boolean,
): boolean {
  return incremental && recorded && !proposal;
}

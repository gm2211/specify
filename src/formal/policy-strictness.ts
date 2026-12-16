//@ contract Invalid Verify lines always close the gate. Other Verify failures close it in strict mode when test evidence is required.
//@ ensures invalid ==> \result
//@ ensures !invalid && (skipVerify || !strict) ==> !\result
//@ ensures !invalid && strict && !skipVerify ==> \result
export function verifyFailureBlocksGate(
  strict: boolean,
  invalid: boolean,
  skipVerify: boolean,
): boolean {
  return invalid || (strict && !skipVerify);
}

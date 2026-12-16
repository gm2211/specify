// Advisory ClaimCheck input for the acceptance clause of Report and exit status.
lemma RunAcceptance(total: nat, passed: nat)
  requires passed <= total
  ensures (total != 0 && total == passed) <==> (0 < total && passed == total)
{
}

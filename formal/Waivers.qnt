// Which `Formal: none` waivers may reach the target branch.
// Assumptions: one requirement and one listed reviewer. A waiver is abstracted to its reason, 0
// meaning no waiver. `approved` is the reason in the commit of the reviewer's standing approval, 0
// when no approval stands, and `consented` records every reason the reviewer ever approved.
module Waivers {
  pure val REASONS = 0.to(2)
  var target: int
  var proposed: int
  var approved: int
  var consented: Set[int]

  // The gate's rule: no waiver, one the target carries, or one in the approved commit.
  pure def accepts(proposed: int, target: int, approved: int): bool =
    proposed == 0 or proposed == target or proposed == approved

  action init = all { target' = 0, proposed' = 0, approved' = 0, consented' = Set() }
  action edit = {
    nondet reason = REASONS.oneOf()
    all { proposed' = reason, target' = target, approved' = approved, consented' = consented }
  }
  action approve = all {
    approved' = proposed,
    consented' = if (proposed == 0) consented else consented.union(Set(proposed)),
    target' = target,
    proposed' = proposed,
  }
  action revoke = all { approved' = 0, target' = target, proposed' = proposed, consented' = consented }
  action merge = all {
    accepts(proposed, target, approved),
    target' = proposed,
    proposed' = proposed,
    approved' = approved,
    consented' = consented,
  }
  action step = any { edit, approve, revoke, merge }

  val onlyApprovedWaivers = target == 0 or consented.contains(target)
}

// The bug the property must catch: any standing approval covers whatever the change now says, so
// a reason edited after the review is merged.
module WaiversBefore {
  pure val REASONS = 0.to(2)
  var target: int
  var proposed: int
  var approved: int
  var consented: Set[int]

  pure def accepts(proposed: int, target: int, approved: int): bool =
    proposed == 0 or proposed == target or approved != 0

  action init = all { target' = 0, proposed' = 0, approved' = 0, consented' = Set() }
  action edit = {
    nondet reason = REASONS.oneOf()
    all { proposed' = reason, target' = target, approved' = approved, consented' = consented }
  }
  action approve = all {
    approved' = proposed,
    consented' = if (proposed == 0) consented else consented.union(Set(proposed)),
    target' = target,
    proposed' = proposed,
  }
  action revoke = all { approved' = 0, target' = target, proposed' = proposed, consented' = consented }
  action merge = all {
    accepts(proposed, target, approved),
    target' = proposed,
    proposed' = proposed,
    approved' = approved,
    consented' = consented,
  }
  action step = any { edit, approve, revoke, merge }

  val onlyApprovedWaivers = target == 0 or consented.contains(target)
}

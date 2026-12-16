// Each state represents a single scheduler tick, with no history between ticks.
module Worker {
  var queued: bool
  var snoozed: bool
  var starts: int

  action init = all { queued' = false, snoozed' = false, starts' = 0 }
  action step = {
    nondet q = Set(false, true).oneOf()
    nondet s = Set(false, true).oneOf()
    all { queued' = q, snoozed' = s, starts' = if (q and not(s)) 1 else 0 }
  }
  val startRule = if (snoozed or not(queued)) starts == 0 else starts == 1
}

// The old scheduler checked only whether the queue had work.
module Before {
  var queued: bool
  var snoozed: bool
  var starts: int

  action init = all { queued' = false, snoozed' = false, starts' = 0 }
  action step = {
    nondet q = Set(false, true).oneOf()
    nondet s = Set(false, true).oneOf()
    all { queued' = q, snoozed' = s, starts' = if (q) 1 else 0 }
  }
  val startRule = if (snoozed or not(queued)) starts == 0 else starts == 1
}

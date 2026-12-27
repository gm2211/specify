// Gate run records that wait outside a read-only Git common directory.
// Assumptions: two runs. `waiting` is a fallback file and `noted` the note, kept as a list so that a
// record written twice shows. Collecting appends a record and empties the file in separate steps,
// and any step may be the last one before an interruption.
module GateRecords {
  pure val RUNS = 1.to(2)
  var ran: Set[int]
  var waiting: Set[int]
  var noted: List[int]

  def inNote(r: int): bool = noted.indices().exists(i => noted[i] == r)

  action init = all { ran' = Set(), waiting' = Set(), noted' = [] }
  // A r writes the note, or waits when the common directory is read-only.
  action writableRun = {
    nondet r = RUNS.oneOf()
    all { not(ran.contains(r)), ran' = ran.union(Set(r)), noted' = noted.append(r), waiting' = waiting }
  }
  action readOnlyRun = {
    nondet r = RUNS.oneOf()
    all { not(ran.contains(r)), ran' = ran.union(Set(r)), waiting' = waiting.union(Set(r)), noted' = noted }
  }
  action collect = {
    nondet r = RUNS.oneOf()
    all { waiting.contains(r), not(inNote(r)), noted' = noted.append(r), ran' = ran, waiting' = waiting }
  }
  action empty = all { waiting.forall(r => inNote(r)), waiting' = Set(), ran' = ran, noted' = noted }
  action step = any { writableRun, readOnlyRun, collect, empty }

  val noneLostOrDoubled = and {
    ran.forall(r => waiting.contains(r) or inNote(r)),
    noted.indices().forall(i => noted.indices().forall(j => noted[i] == noted[j] implies i == j)),
  }
}

// The bugs the property must catch: the file is emptied before its records are saved, and appending
// does not look for a record that is already there.
module GateRecordsBefore {
  pure val RUNS = 1.to(2)
  var ran: Set[int]
  var waiting: Set[int]
  var noted: List[int]

  def inNote(r: int): bool = noted.indices().exists(i => noted[i] == r)

  action init = all { ran' = Set(), waiting' = Set(), noted' = [] }
  action writableRun = {
    nondet r = RUNS.oneOf()
    all { not(ran.contains(r)), ran' = ran.union(Set(r)), noted' = noted.append(r), waiting' = waiting }
  }
  action readOnlyRun = {
    nondet r = RUNS.oneOf()
    all { not(ran.contains(r)), ran' = ran.union(Set(r)), waiting' = waiting.union(Set(r)), noted' = noted }
  }
  action collect = {
    nondet r = RUNS.oneOf()
    all { waiting.contains(r), noted.length() < 4, noted' = noted.append(r), ran' = ran, waiting' = waiting }
  }
  action empty = all { waiting' = Set(), ran' = ran, noted' = noted }
  action step = any { writableRun, readOnlyRun, collect, empty }

  val noneLostOrDoubled = and {
    ran.forall(r => waiting.contains(r) or inNote(r)),
    noted.indices().forall(i => noted.indices().forall(j => noted[i] == noted[j] implies i == j)),
  }
}

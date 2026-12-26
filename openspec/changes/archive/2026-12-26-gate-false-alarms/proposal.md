# Gate false alarms

A month of gate runs across projects found failures that were bookkeeping, not bugs. Three of them
come from Specify itself:

- Paying debt down failed the gate until someone ran `baseline --refresh`. Resolved debt now warns
  with the same instruction; new or changed gaps still fail.
- A branch behind its target failed for requirements the target changed after the branch forked,
  because the lock comparison read those changes as this branch undoing them. Only requirements
  whose lock entries differ from the lock at the fork point count now.
- Architecture inspection asked AEL about 128 files per run, and each run compiles the whole model,
  so a project with about 950 sources paid that compile eight times per gate. Batches are now bound
  by argument bytes and output size, which is one run for such a project.

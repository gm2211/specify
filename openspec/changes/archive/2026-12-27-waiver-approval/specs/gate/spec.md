## ADDED Requirements

### Requirement: Waivers need approval

A change that adds a `Formal: none` waiver, replaces a requirement's formal link with one or changes
a waiver's reason MUST NOT pass unless the waiver is approved. A waiver on the target branch is
approved. Otherwise a login in the target's `waivers.approvers` MUST have an approving pull request
review of a commit that carries the same waiver.

#### Scenario: New waiver

- **WHEN** the gate runs on a change that adds a waiver nobody approved
- **THEN** it fails under `strict` and `incremental`, warns under `warn` and in hooks, and names who
  must approve

#### Scenario: Approved, then edited

- **WHEN** a listed reviewer approves the pull request and the reason changes afterwards
- **THEN** the new reason needs approval

#### Scenario: Approver added by the change

- **WHEN** `waivers.approvers` is missing on the target branch
- **THEN** no review approves a new waiver

#### Scenario: Waiver list

- **WHEN** the gate or `converge` runs
- **THEN** the gate's Markdown list shows every waiver with its reason, whether it is new or changed
  and its approval, and `converge` reports unapproved ones as advisory

- Formal: quint formal/Waivers.qnt onlyApprovedWaivers main=Waivers
- Formal: quint formal/Waivers.qnt onlyApprovedWaivers main=WaiversBefore expect=fails
- Verify: test waivers_replay
- Verify: test waiver_approval_by_listed_reviewer
- Verify: test waiver_approval_target_branch
- Verify: test waiver_approvers_come_from_the_target
- Verify: test waiver_list_for_the_pull_request
- Implementation: src/checks/waivers.rs
- Implementation: src/checks.rs
- Implementation: src/common.rs
- Implementation: src/actions/converge.rs

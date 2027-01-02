# Key baseline gaps by identity, not message

0.16.0 reworded the `unlinked` coverage-gap message. Baselines keyed each recorded gap by
`[requirement, rule, message]`, so every gap recorded by 0.15 read as "New or changed coverage gap"
after upgrading, at every policy including `warn`. `baseline --refresh` rejected the new keys as
growth, and re-recording the baseline was flagged against the base branch, so a project with a
baseline could not upgrade.

- Baseline version 2 keys a gap by requirement, rule and, for `no-before`, the property. The hash
  over the requirement's content and bound inputs is unchanged. Messages are display text only.
- A version 1 baseline is read as the same gaps with the same hashes, including one hand-edited to
  the 0.16.0 wording. The gate warns that it should be migrated.
- `upgrade`, and so `converge`, rewrite a version 1 baseline in place. The gate accepts the rewrite
  against a version 1 base because identities and hashes match. `baseline --refresh` writes version
  2 as well.
- New and changed gaps still fail.

The Cargo.lock dependency binding changes with the version bump to 0.16.1.

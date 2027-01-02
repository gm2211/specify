# Argos runs the whole check before a merge

Hosted CI often does not run, so nothing stopped a broken merge. Argos ran only
`scripts/lint-all.sh` or nothing. Giulio asked on 2027-01-02 that the tests and formal checks run
outside GitHub for every merge, in every repository, for every agent that builds locally.

- `scripts/check.sh` installs pinned tools and runs `npm run check`. Argos runs it on each pull
  request, and agents run it before they push.
- `AGENTS.md` says how an agent asks Argos for a merge, and a Claude Code hook refuses direct
  merges.

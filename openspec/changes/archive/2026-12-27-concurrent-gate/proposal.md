# Concurrent gate by default

The gate ran one check at a time unless `--jobs` said otherwise, because concurrent Quint runs were
thought to interfere. On a 2026-12-27 run the full gate took 292 s with `--jobs 1` and 105 s with
`--jobs 8`, with identical results, and Giulio chose to raise the default.

Two real hazards remained for concurrent Quint runs and are now closed:

- With an empty Quint home, every concurrent `quint verify` started its own download of Apalache
  into the same directory. The first run that needs each download now finishes before the other runs
  that need it start; checks that download nothing run alongside it.
- Each run binds an ephemeral port, releases it and hands it to Quint, which reuses any server
  already listening there. Ports still held by a run in progress are no longer handed out again.

Apalache already writes each run to its own timestamped, randomly suffixed directory, so the shared
`_apalache-out` folder is not a conflict. Without `--jobs` the gate now runs one check per available
core, at most eight. `--jobs 1` keeps serial runs.

# Quint model imports in the lock

The lock hashed each linked Quint file, so a transition or helper in an imported file could change
with the lock byte-identical. It now hashes imported files too, and the gate says when a version 1
base lock leaves reviewed inputs uncompared (issue #197).

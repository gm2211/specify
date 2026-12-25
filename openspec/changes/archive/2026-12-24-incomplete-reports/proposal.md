# Incomplete test reports

A TAP stream that bailed out or stopped short still passed its `Verify:` links, and a JUnit testcase
written with single quotes was not read, so another passing match could hide its failure. Specify
now rejects reports from unfinished runs, reads either quote style and counts `ok` only as a whole
word (issue #199).

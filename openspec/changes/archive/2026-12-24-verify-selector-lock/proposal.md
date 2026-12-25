# Retargeted test selectors

The lock already records each requirement's `Verify:` selectors and the gate already treats removing
or changing one as a weakening. The spec did not say so and no test held it. This states the rule
and covers the case where a broader selector passes on unrelated evidence (issue #198).

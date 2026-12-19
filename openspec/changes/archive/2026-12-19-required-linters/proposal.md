# Required linters

Let a project require an enforced linter for every production language through `linters.required`,
with reviewed waivers that the base revision must already carry. Specify's own repository lints its
JavaScript with ESLint and its shell scripts with ShellCheck and turns the requirement on. Closes
#217 and #218.

`eslint.config.mjs` joins the maintenance component in `.ael/system.k`.

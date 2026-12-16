# Keep README checks separate from the CLI

## Why

README verification adds scripts which run the CLI as a contributor would.

## What changes

Give repository JavaScript checks an AEL component of their own. Preserve the existing ownership and
dependency rules for the CLI, verification core and setup code.

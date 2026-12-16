# Port Specify to Rust

## Why

The user requested “rewrite all of specify's typescript to rust while preserving its spec”.

## What changes

Keep the existing command manifest, OpenSpec grammar, gate rules and Verify selectors. Rebind the
requirements to the Rust CLI and tests. Compile the verified verdict natively. Verify both
production policy decisions with Verus and keep live positive and negative LemmaScript controls for
the TypeScript adapter. Preserve package installation through npm and include native Linux and macOS
binaries in the release archive.

## Impact

Source builds need Rust. Maintainer checks still use Node for the existing test reporter, Markdown
checks, packaged CLI fixtures and external tools. Existing launchers can invoke the compatibility
entry point. Model scope and the reviewed truth tables remain unchanged.

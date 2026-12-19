# Tool onboarding

Install verification tools during onboarding instead of leaving them to the user. An agent in an
adopting repository could not run `brew install` for AEL, made the architecture gate optional and
asked the user to install it later.

`init`, `upgrade` and `doctor` now report each tool that linked checks and `.ael/` need, whether it
is installed locally and whether CI installs it. Setup writes a managed `formal/install-tools.sh`
that installs the reusable workflow's pinned, checksum-verified tools into `.specify/tools`, which
the CLI puts on PATH. A first `init` in a GitHub repository adds the CI workflow, so a blocked local
install still leaves the checks enforced. Agent instructions say to keep requirements and policies
unchanged when a local install is blocked.

The release moves to 0.13.14, which changes the `Cargo.lock` dependency of the native implementation
requirement. Setup reads linked tools through the CLI, so `src/actions/install.rs` keeps no
dependency on the verification component.

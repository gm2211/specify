import ael
import ael.impl
import ael.ref

ael.Decision("cli_depends_on_core") {
    title = "The CLI depends on the core"
    statement = "Verification and project setup stay independent of the CLI."
    rationale = "The core can run without command registration, argument parsing, and terminal presentation."
    rejected_alternatives = {
        shared_cli_helpers = "Importing helpers through the CLI couples the core to an entry point."
    }
    governs = [ref.component("verification"), ref.component("setup")]
}

ael.Decision("verify_and_setup_are_independent") {
    title = "Verification and project setup are independent"
    statement = "Verification does not depend on project setup, and project setup does not invoke verification."
    rationale = "Checking a project and changing its hooks or agent instructions are separate lifecycles."
    rejected_alternatives = {
        joined_lifecycle = "A dependency would couple ordinary checking to hook and agent-instruction installation."
    }
    governs = [ref.component("verification"), ref.component("setup")]
}

ael.Component("cli") {
    title = "Command-line interface"
    statement = "Provides Specify's commands and serializes their results."
}

ael.Component("verification") {
    title = "Verification core"
    statement = "Reads OpenSpec requirement links, runs configured verifiers, and evaluates the gate."
    forbids = [
        ael.Forbid(ref.component("cli")) { per = [ref.decision("cli_depends_on_core")] },
        ael.Forbid(ref.component("setup")) { per = [ref.decision("verify_and_setup_are_independent")] },
    ]
}

ael.Component("setup") {
    title = "Project setup"
    statement = "Installs project hooks and managed agent instructions."
    forbids = [
        ael.Forbid(ref.component("cli")) { per = [ref.decision("cli_depends_on_core")] },
        ael.Forbid(ref.component("verification")) { per = [ref.decision("verify_and_setup_are_independent")] },
    ]
}

impl.Bind(ref.component("cli")) {
    owns = [impl.glob("src/main.rs"), impl.glob("src/guide.rs"), impl.glob("src/feedback.rs"), impl.glob("src/tests.rs"), impl.glob("src/workflow/reports.rs"), impl.glob("src/workflow/assessment.rs"), impl.glob("src/workflow/pr_spec.rs"), impl.glob("src/workflow/tests.rs"), impl.glob("src/actions/tests.rs"), impl.glob("src/actions/converge.rs")]
}
impl.Bind(ref.component("verification")) { owns = [impl.glob("src/formal/**"), impl.glob("src/workflow.rs"), impl.glob("src/workflow/debt.rs"), impl.glob("src/workflow/inventory.rs"), impl.glob("src/workflow/linters.rs"), impl.glob("src/workflow/finding.rs"), impl.glob("src/actions.rs"), impl.glob("src/review.rs"), impl.glob("src/review/**"), impl.glob("src/architecture.rs"), impl.glob("src/architecture/**"), impl.glob("src/checks.rs"), impl.glob("src/checks/**"), impl.glob("src/verdict.rs"), impl.glob("src/spec.rs"), impl.glob("src/actions/comparator.rs"), impl.glob("src/actions/observations.rs"), impl.glob("src/actions/evidence.rs"), impl.glob("src/actions/design.rs"), impl.glob("verification/quint-connect/**")] }
impl.Bind(ref.component("setup")) { owns = [impl.glob("src/actions/install.rs")] }

ael.Component("maintenance") {
    title = "Repository checks"
    statement = "Maintainer scripts run examples and gates through the public CLI."
}

impl.Bind(ref.component("maintenance")) { owns = [impl.glob("scripts/*.mjs"), impl.glob("bin/*.mjs"), impl.glob("eslint.config.mjs"), impl.glob("scripts/*.rs"), impl.glob("examples/*.rs"), impl.glob("tests/*.rs")] }

ael.Component("common") {
    title = "Shared configuration and file helpers"
    statement = "Shared helpers have no dependency on commands, setup or verification."
    forbids = [
        ael.Forbid(ref.component("cli")) { per = [ref.decision("cli_depends_on_core")] },
        ael.Forbid(ref.component("verification")) { per = [ref.decision("verify_and_setup_are_independent")] },
        ael.Forbid(ref.component("setup")) { per = [ref.decision("verify_and_setup_are_independent")] },
    ]
}
impl.Bind(ref.component("common")) { owns = [impl.glob("src/common.rs")] }

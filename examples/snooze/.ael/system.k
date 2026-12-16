import ael
import ael.impl
import ael.ref

ael.Decision("worker_independence") {
    title = "Keep scheduler behavior independent of the demo"
    statement = "The worker must not import the demonstration or test harness."
    rationale = "Calling tick should never run a test suite or launch a subprocess."
    rejected_alternatives = {
        shared_entry_point = "Importing the demo would run its top-level commands."
    }
    governs = [ref.component("worker")]
}

ael.Component("worker") {
    title = "Worker"
    statement = "Decide whether to start a queued job on a tick."
    forbids = [
        ael.Forbid(ref.component("demo")) { per = [ref.decision("worker_independence")] },
    ]
}

ael.Component("demo") {
    title = "Demonstration and tests"
    statement = "Exercise the worker and report the gate result."
}

impl.Bind(ref.component("worker")) { owns = [impl.glob("worker.mjs")] }
impl.Bind(ref.component("demo")) { owns = [impl.glob("demo.mjs"), impl.glob("worker.test.mjs")] }

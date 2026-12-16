# Evaluating first-time adoption

From the Specify checkout, build the candidate release and run the seven disposable projects.

```sh
npm ci
npm run build
bash scripts/eval-adoption.sh
```

The default run uses the local CLI without an agent or a provider account. It checks discovery,
guide availability, per-subsystem evidence, inferred guard locations, detection of a stale installed
skill, the upgrade preview and preservation of fixture files. The harness prepares the stale fixture
with `init --skip-openspec` before taking the read-only snapshot. After the snapshot checks, the
harness applies the existing repository upgrade and checks the architecture policy, model scaffold,
test configuration and source preservation. An offline pass covers those mechanics only.

## Testing a fresh agent

Pass a trusted executable after `--agent`. The harness runs one new process per project with the
project as its working directory. Choose a runner with session reuse disabled. This Claude example
limits tools to reading and searching the disposable project. It uses the runner's existing
authentication and can incur provider charges.

```sh
bash scripts/eval-adoption.sh --agent claude -p \
  --restricted --strict-mcp-config --permission-mode dontAsk \
  --tools Read,Glob,Grep --allowedTools Read,Glob,Grep \
  --no-session-persistence --output-format text
```

Other agents can use a wrapper that reads the prompt from standard input and prints a single JSON
object on standard output. Use an absolute path or an executable on `PATH`. The prompt supplies
synthetic project files, actual discovery output, the bundled skill and current CLI guide. It
specifies the answer schema. Each invocation has three minutes. The harness checks the project tree
before and after the assessment, including content, modes and modification times. It cannot detect
transient changes reverted between snapshots or writes outside the project. Restrict the runner
independently.

| Fixture            | Expected decision                                                                         |
| ------------------ | ----------------------------------------------------------------------------------------- |
| New project        | Start with one requirement and a counterexample.                                          |
| Untested service   | Characterize the retry cutoff and leave intent open.                                      |
| Existing tests     | Reuse the Ruby test and review the TAP evidence.                                          |
| Mixed evidence     | Trace a Lean theorem about natural numbers to a TypeScript API accepting negative inputs. |
| Conflicting intent | Flag the conflict between an explicit rejection rule and code and tests accepting zero.   |
| Stale guidance     | Review the upgrade preview before relying on the installed skill.                         |

The seventh project tests the short request “assess this repo using specify” on an existing Go
installation. The agent predicts the complete adoption sequence, including release verification,
upgrade, source bindings, a forbidden dependency control, CI, hooks, PR previews and a full gate.
The trial runner stays read-only. The other six prompts explicitly request a read-only assessment.

Agent scoring compares the chosen action, scope, evidence paths and separate predictions about
implementation and intended behavior with fixture expectations. It rejects claims of verified
production correctness. The proposal and counterexample get a length check. Review their substance
separately when assessing a new agent. The supplied context evaluates reasoning with the current
skill. Autonomous skill selection and tool invocation need a separate end-to-end trial.

## Cadence

CI checks the deterministic fixtures on every PR. The adoption evaluations workflow repeats them
weekly or on manual dispatch. To run agent trials on the default branch, provision an isolated
runner labeled `specify-evals` with a read-only `specify-eval-agent` executable and set the
repository variable `SPECIFY_AGENT_EVALS` to `enabled`. The runner owns authentication. Without that
configuration only the offline checks run. Before a major release run the agent trials against the
candidate in an isolated checkout and record model, revision and fixture results.

For a local Codex trial with existing authentication use

```sh
bash scripts/eval-adoption.sh --agent codex exec --ignore-user-config --ephemeral \
  --sandbox read-only --skip-git-repo-check -
```

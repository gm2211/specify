//! `specify converge`: bring a project to the current Specify guidance in one repeatable step.
//!
//! The command applies the mechanical steps itself (managed files, version pin, configuration
//! defaults) and lists the work that needs an agent's judgment as a checklist with stable IDs.
//! A project is converged when nothing is left to apply and the required checklist is empty, so a
//! second run changes nothing.
use crate::common::*;
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, path::Path};
type R<T> = Result<T, String>;
fn vals(v: &Value) -> Vec<&str> {
    arr(v).iter().map(s).collect()
}

const CONFIG: &str = "formal/specify.json";
const REVIEW: &str = "formal/review.json";
/// Where change review records go when a project has not chosen a folder.
pub(crate) const REVIEW_RECORDS: &str = "openspec/reviews";
/// Folders that hold several independent surfaces, such as `packages/web`.
const CONTAINERS: [&str; 8] = [
    "packages", "apps", "services", "crates", "libs", "modules", "plugins", "cmd",
];
const SKIP: [&str; 12] = [
    ".git",
    "node_modules",
    "target",
    "vendor",
    "dist",
    "build",
    ".specify",
    "Pods",
    "DerivedData",
    ".venv",
    ".build",
    "openspec",
];

fn item(id: &str, summary: impl Into<String>, next: impl Into<String>, guide: &str) -> Value {
    json!({"id":id,"status":"todo","summary":summary.into(),"next":next.into(),"guide":guide})
}

/// The production surface a source belongs to: its top folder, or two levels in a container.
fn surface(file: &str) -> String {
    let parts: Vec<_> = file.split('/').collect();
    match parts.as_slice() {
        [_] => ".".into(),
        [top, sub, _, ..] if CONTAINERS.contains(top) => format!("{top}/{sub}"),
        [top, ..] => (*top).into(),
        [] => ".".into(),
    }
}

/// Pre-0.8 contracts: `<name>.spec/` folders with YAML or JSON files, or a YAML `<name>.spec` file.
fn legacy_specs(root: &Path) -> Vec<String> {
    fn walk(root: &Path, dir: &Path, depth: usize, out: &mut Vec<String>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        let mut entries: Vec<_> = entries.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let rel = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .into_owned();
            if kind.is_dir() {
                if SKIP.contains(&name.as_str()) {
                    continue;
                }
                if name.ends_with(".spec") {
                    let contract = fs::read_dir(&path).is_ok_and(|files| {
                        files.flatten().any(|f| {
                            let n = f.file_name().to_string_lossy().to_lowercase();
                            [".yaml", ".yml", ".json"].iter().any(|e| n.ends_with(e))
                        })
                    });
                    if contract {
                        out.push(rel);
                        continue;
                    }
                }
                if depth < 3 {
                    walk(root, &path, depth + 1, out)
                }
            } else if kind.is_file()
                && name.ends_with(".spec")
                && fs::read_to_string(&path).is_ok_and(|text| {
                    text.lines().any(|l| {
                        ["areas:", "behaviors:", "behaviours:"]
                            .iter()
                            .any(|k| l.starts_with(k))
                    })
                })
            {
                out.push(rel)
            }
        }
    }
    let mut out = vec![];
    walk(root, root, 0, &mut out);
    out
}

/// Write `key` into formal/specify.json unless it is already set.
fn set_default(root: &Path, key: &str, value: Value, dry: bool) -> R<bool> {
    let path = crate::install::project_file(root, CONFIG)?;
    let mut cfg: Value =
        serde_json::from_str(&fs::read_to_string(&path).map_err(err)?).map_err(err)?;
    if cfg.get(key).is_some() {
        return Ok(false);
    }
    cfg[key] = value;
    if !dry {
        fs::write(&path, pretty(&cfg)).map_err(err)?
    }
    Ok(true)
}

struct Checklist {
    remaining: Vec<Value>,
    advisory: Vec<Value>,
    applied: Vec<Value>,
}

impl Checklist {
    fn require(&mut self, v: Value) {
        self.remaining.push(v)
    }
    fn suggest(&mut self, v: Value) {
        self.advisory.push(v)
    }
}

fn installation(root: &Path, o: &Value, dry: bool, list: &mut Checklist) -> R<String> {
    if !root.join(CONFIG).is_file() {
        let mut adopt = item(
            "adopt",
            "Specify is not installed. Adopt it with OpenSpec, the gate policy, agent instructions, hooks and CI.",
            "specify init",
            "specify guide --workflow adopt",
        );
        adopt["detail"] = json!(
            "Install the official release checked against SHA256SUMS. Then rerun converge with ./formal/specify."
        );
        list.require(adopt);
        return Ok("specify".into());
    }
    if let Err(problem) = crate::common::config(root) {
        let mut blocked = item(
            "config",
            problem,
            format!("Repair {CONFIG}, then rerun converge"),
            "specify guide improve",
        );
        blocked["status"] = json!("blocked");
        list.require(blocked);
        return Ok("./formal/specify".into());
    }
    if !root.join(REVIEW).exists()
        && set_default(root, "reviewRecords", json!(REVIEW_RECORDS), dry)?
    {
        list.applied
            .push(json!({"id":"config:reviewRecords","files":[CONFIG],"value":REVIEW_RECORDS}));
    }
    let upgrade = json!({"dry-run":dry,"allow-breaking":o["allow-breaking"]});
    let (report, _) = crate::install::run("upgrade", root, &upgrade, crate::setup_inputs(root)?)?;
    let cmd = report["command"]
        .as_str()
        .unwrap_or("./formal/specify")
        .to_owned();
    if report.get("to").is_none() {
        let problem = arr(&report["findings"])
            .first()
            .map(|v| s(v).to_owned())
            .unwrap_or_default();
        let next = if problem.contains("--allow-breaking") {
            format!(
                "Read docs/migration-0.8.md and the release notes, then run {cmd} converge --allow-breaking"
            )
        } else {
            format!("Resolve the conflict, then run {cmd} converge")
        };
        let mut blocked = item("upgrade", problem, next, "specify guide improve");
        blocked["status"] = json!("blocked");
        list.require(blocked);
        return Ok(cmd);
    }
    let changes = arr(&report["changes"]);
    if !changes.is_empty() {
        list.applied.push(
            json!({"id":"managed-files","files":changes,"from":report["from"],"to":report["to"]}),
        );
    }
    if !root.join("openspec").is_dir() {
        list.require(item(
            "openspec",
            "OpenSpec is not initialized.",
            format!("{cmd} init"),
            "specify guide --workflow adopt",
        ));
    }
    for finding in arr(&report["findings"]) {
        list.require(item(
            "ci-pins",
            s(finding),
            format!(
                "Pin the Specify workflow and specify-ref to v{}",
                report["to"].as_str().unwrap_or_default()
            ),
            "specify guide improve",
        ));
    }
    let tools = &report["toolchain"];
    if let Some(install) = tools["install"].as_str() {
        let mut v = item(
            "tools",
            format!(
                "Verification tools are missing locally: {}.",
                vals(&tools["missing"]).join(", ")
            ),
            install,
            "specify guide verify",
        );
        if tools["uncovered"].is_string() {
            v["detail"] = tools["uncovered"].clone();
            list.require(v)
        } else {
            v["detail"] =
                json!("CI installs them. Install locally to run the full gate before pushing.");
            list.suggest(v)
        }
    }
    if root.join(REVIEW).exists() && crate::common::config(root)?["reviewRecords"].is_null() {
        list.require(item(
            "review-records",
            format!("Change review records live in the single file {REVIEW}."),
            format!(
                "git mv {REVIEW} {REVIEW_RECORDS}/<date>-<change>.json, set \"reviewRecords\": \"{REVIEW_RECORDS}\" in {CONFIG} and pass --decisions {REVIEW_RECORDS} where scripts name the file"
            ),
            "specify guide implement",
        ));
    }
    Ok(cmd)
}

fn linters(assess: &Value, cfg: &Value, cmd: &str, list: &mut Checklist) {
    let rows = arr(&assess["linters"]);
    let waived = |lang: &Value| {
        arr(&cfg["linters"]["waivers"])
            .iter()
            .any(|w| w["language"] == *lang)
    };
    let mut open = 0;
    for row in rows {
        let lang = s(&row["language"]);
        let key = lang.to_lowercase().replace(' ', "-");
        if row["status"] != "enforced" && !waived(&row["language"]) {
            open += 1;
            let mut v = item(
                &format!("linter:{key}"),
                format!("{lang} has no enforced linter ({}).", s(&row["status"])),
                format!(
                    "{} Run it in CI and a hook, then read its output.",
                    s(&row["setup"])
                ),
                "specify guide implement",
            );
            v["detail"] = json!({"tool":row["tool"],"evidence":row["evidence"]});
            list.require(v)
        }
        if !s(&row["rules"]).is_empty() {
            list.suggest(item(
                &format!("project-rules:{key}"),
                format!(
                    "Encode {lang} structural properties from requirements as AST lint rules with {}.",
                    s(&row["rules"])
                ),
                "Give each rule a failing and a passing fixture, run it in CI and a hook, and record it as staticRule on change review rows.",
                "specify guide implement",
            ));
        }
    }
    if !rows.is_empty() && open == 0 && cfg["linters"]["required"] != true {
        list.suggest(item(
            "linters-required",
            "Every language has an enforced linter. The gate does not yet require them.",
            format!("Set \"linters\": {{\"required\": true}} in {CONFIG} and run {cmd} gate"),
            "specify guide verify",
        ));
    }
}

fn architecture(root: &Path, assess: &Value, cfg: &Value, cmd: &str, list: &mut Checklist) {
    let gaps = vals(&assess["architecture"]["gaps"]);
    if !gaps.is_empty() {
        let mut v = item(
            "architecture",
            gaps.join(" "),
            "Model components in .ael/, bind production files with impl.Bind, declare ael.Forbid restrictions and add a forbidden import in .ael/control.json. Record a reason and reviewer in architecture.waiver for unsupported languages.",
            "specify guide verify",
        );
        v["detail"] = json!({"uncovered":assess["architecture"]["uncovered"],"unsupported":assess["architecture"]["unsupported"]});
        list.require(v)
    }
    let exports = arr(&cfg["architecture"]["lintExports"]);
    if exports.is_empty() {
        if root.join(".ael/kcl.mod").is_file() {
            let langs: Vec<_> = arr(&assess["linters"])
                .iter()
                .map(|r| s(&r["language"]))
                .collect();
            let linter = if langs.iter().any(|l| l.contains("Script")) {
                Some(("eslint", ".ael/boundaries.eslint.json"))
            } else if langs.contains(&"Go") {
                Some(("depguard", ".golangci.yml"))
            } else if langs.contains(&"Python") {
                Some(("import-linter", ".importlinter"))
            } else {
                None
            };
            if let Some((linter, path)) = linter {
                list.suggest(item(
                    "boundaries-export",
                    "Architecture boundaries are not exported to the project's own linter.",
                    format!("{cmd} boundaries --linter {linter} --write {path}, then list it under architecture.lintExports"),
                    "specify guide verify",
                ));
            }
        }
        return;
    }
    for problem in crate::architecture::lint::stale(root, cfg, "ael", 30_000) {
        let v = item(
            "boundaries",
            problem.clone(),
            format!(
                "{cmd} boundaries --linter <linter> --write <path> for each architecture.lintExports entry"
            ),
            "specify guide verify",
        );
        if problem.contains("not checked") {
            list.suggest(v)
        } else {
            list.require(v)
        }
    }
}

fn coverage(root: &Path, assess: &Value, cmd: &str, list: &mut Checklist) {
    let inv = crate::workflow::inventory(root);
    let unbound: std::collections::HashSet<_> =
        vals(&assess["coverage"]["unbound"]).into_iter().collect();
    let mut surfaces = BTreeMap::<String, (usize, usize)>::new();
    for f in vals(&inv["sources"]) {
        let e = surfaces.entry(surface(f)).or_default();
        e.0 += 1;
        if unbound.contains(f) {
            e.1 += 1
        }
    }
    if arr(&assess["intended"]).is_empty() && !surfaces.is_empty() {
        list.require(item(
            "define-requirements",
            "The project has no OpenSpec requirements.",
            format!("{cmd} design --area <area> for one user-visible behavior, with a passing scenario and a counterexample"),
            "specify guide --workflow design",
        ));
    }
    let mut partial = 0;
    for (name, (total, open)) in &surfaces {
        if open == total {
            let mut v = item(
                &format!("bind-surface:{name}"),
                format!("No requirement binds any of the {total} production sources under {name}."),
                format!(
                    "{cmd} impact --file <path> for a consequential source under {name}, then add Implementation: lines under the requirement it implements, or a new requirement"
                ),
                "specify guide implement",
            );
            v["detail"] = json!({"surface":name,"sources":total});
            list.require(v)
        } else {
            partial += open;
        }
    }
    if partial > 0 {
        list.suggest(item(
            "coverage",
            format!("{partial} production sources in bound surfaces have no Implementation: link."),
            format!("{cmd} status"),
            "specify guide improve",
        ));
    }
    let leads = arr(&assess["inferred"]["repository"]);
    if !leads.is_empty() {
        let mut v = item(
            "invariants",
            format!(
                "{} inferred properties are candidates for reviewed invariants.",
                leads.len()
            ),
            format!(
                "{cmd} investigate --deep, confirm intent with the owner, then add the requirement and a Formal: or Verify: link"
            ),
            "specify guide --workflow investigate",
        );
        v["detail"] = json!(leads.iter().take(5).collect::<Vec<_>>());
        list.suggest(v)
    }
}

pub(crate) fn run(root: &Path, o: &Value) -> R<(Value, i32)> {
    if !root.is_dir() {
        return Err(format!(
            "Project root is not a directory: {}",
            root.display()
        ));
    }
    let dry = o["dry-run"] == true;
    let mut list = Checklist {
        remaining: vec![],
        advisory: vec![],
        applied: vec![],
    };
    let installed = root.join(CONFIG).is_file();
    let cmd = installation(root, o, dry, &mut list)?;
    for path in legacy_specs(root) {
        let mut v = item(
            &format!("legacy-spec:{path}"),
            format!("{path} is a pre-0.8 Specify contract."),
            format!(
                "{cmd} audit --spec {path}, move each behavior into an OpenSpec requirement with Formal: and Verify: lines, then delete {path}"
            ),
            "docs/migration-0.8.md",
        );
        v["detail"] = json!(
            "Keep the legacy checks running in CI until the OpenSpec requirements carry the same links."
        );
        list.require(v)
    }
    let cfg = crate::common::config(root).unwrap_or_default();
    let (assess, _) = crate::workflow::reports::run("assess", root, &json!({"format":"json"}))?;
    linters(&assess, &cfg, &cmd, &mut list);
    architecture(root, &assess, &cfg, &cmd, &mut list);
    coverage(root, &assess, &cmd, &mut list);
    let key = |v: &Value| s(&v["id"]).to_owned();
    list.remaining.sort_by_key(key);
    list.remaining.dedup_by_key(|v| key(v));
    list.advisory.sort_by_key(key);
    list.advisory.dedup_by_key(|v| key(v));
    let converged = list.remaining.is_empty() && (!dry || list.applied.is_empty());
    let next = if !dry || list.applied.is_empty() {
        list.remaining
            .first()
            .map(|v| v["next"].clone())
            .unwrap_or(Value::Null)
    } else {
        json!(format!("{cmd} converge"))
    };
    let mut v = json!({
        "root": root,
        "version": env!("CARGO_PKG_VERSION"),
        "installed": installed,
        "command": cmd,
        "converged": converged,
        "dryRun": dry,
        "remaining": list.remaining,
        "advisory": list.advisory,
        "next": next,
        "limits": "Checklist items come from read-only inventory and the upgrade plan. Converged means the installation and required adoption steps match this release, not that requirements are complete or correct. Run the gate for verification."
    });
    v[if dry { "planned" } else { "applied" }] = json!(list.applied);
    Ok((v, i32::from(!converged)))
}

pub(crate) fn render(v: &Value) -> String {
    let mut lines = vec![format!(
        "Specify {} · {} · {}",
        s(&v["version"]),
        if v["installed"] == true {
            "installed"
        } else {
            "not installed"
        },
        if v["converged"] == true {
            "converged"
        } else {
            "not converged"
        }
    )];
    let key = if v["dryRun"] == true {
        "planned"
    } else {
        "applied"
    };
    for a in arr(&v[key]) {
        lines.push(format!(
            "{} {}: {}",
            if key == "planned" {
                "Would apply"
            } else {
                "Applied"
            },
            s(&a["id"]),
            vals(&a["files"]).join(", ")
        ))
    }
    for (title, list) in [("Remaining", &v["remaining"]), ("Advisory", &v["advisory"])] {
        if arr(list).is_empty() {
            continue;
        }
        lines.push(format!("\n{title}:"));
        for i in arr(list) {
            lines.push(format!(
                "- [{}] {} — {}\n  next: {}",
                s(&i["id"]),
                s(&i["status"]),
                s(&i["summary"]),
                s(&i["next"])
            ))
        }
    }
    lines.push(String::new());
    lines.push(s(&v["limits"]).into());
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn write(root: &Path, file: &str, body: &str) {
        let p = root.join(file);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, body).unwrap();
    }
    /// Every file under the project with its bytes, to prove a run changed nothing.
    fn snapshot(root: &Path) -> BTreeMap<String, Vec<u8>> {
        fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
            for e in fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(root, &p, out)
                } else {
                    let rel = p.strip_prefix(root).unwrap().to_string_lossy().into_owned();
                    out.insert(rel, fs::read(&p).unwrap());
                }
            }
        }
        let mut out = BTreeMap::new();
        walk(root, root, &mut out);
        out
    }
    fn ids(v: &Value, key: &str) -> Vec<String> {
        arr(&v[key])
            .iter()
            .map(|i| s(&i["id"]).to_owned())
            .collect()
    }
    fn converge(root: &Path) -> (Value, i32) {
        run(root, &json!({"format":"json"})).unwrap()
    }
    const SPEC: &str = "# counter\n\n## Requirements\n\n### Requirement: Bounded\n\nThe counter SHALL stay bounded.\n\n- Formal: none (documentation)\n- Verify: test counter bounded\n\n#### Scenario: Step\n\n- **WHEN** it steps\n- **THEN** it stays bounded\n";

    #[test]
    fn converge_is_idempotent() {
        crate::install::SEARCH_PATH.with(|p| *p.borrow_mut() = Some("/nonexistent".into()));
        let dir = tempdir().unwrap();
        let root = dir.path();
        write(root, "openspec/specs/counter/spec.md", SPEC);
        let inputs = crate::setup_inputs(root).unwrap();
        let (v, code) = crate::install::run(
            "init",
            root,
            &json!({"skip-openspec":true,"no-ci":true}),
            inputs,
        )
        .unwrap();
        assert_eq!(code, 0, "{v}");
        // Simulate an older installation: a stale record, stale instructions and no review folder.
        let record = root.join("formal/specify.install.json");
        let mut meta: Value = serde_json::from_str(&fs::read_to_string(&record).unwrap()).unwrap();
        meta["cliVersion"] = json!("0.13.0");
        fs::write(&record, pretty(&meta)).unwrap();
        write(
            root,
            "AGENTS.md",
            "# Notes\n\n<!-- specify:begin:formal-workflow -->\nold\n<!-- specify:end:formal-workflow -->\n",
        );
        let config = root.join(CONFIG);
        let mut cfg: Value = serde_json::from_str(&fs::read_to_string(&config).unwrap()).unwrap();
        // New installations keep one review record per change.
        assert_eq!(cfg["reviewRecords"], REVIEW_RECORDS);
        cfg.as_object_mut().unwrap().remove("reviewRecords");
        fs::write(&config, pretty(&cfg)).unwrap();
        write(root, "specify.spec/behaviors.yaml", "behaviors: []\n");

        // A dry run reports what it would apply and writes nothing.
        let before = snapshot(root);
        let (v, code) = run(root, &json!({"dry-run":true})).unwrap();
        assert_eq!(code, 1, "{v}");
        assert_eq!(
            ids(&v, "planned"),
            ["config:reviewRecords", "managed-files"]
        );
        assert_eq!(snapshot(root), before);

        // The first run applies mechanical steps and lists the legacy contract for the agent.
        let (v, code) = converge(root);
        assert_eq!(code, 1, "{v}");
        assert_eq!(
            ids(&v, "applied"),
            ["config:reviewRecords", "managed-files"]
        );
        assert_eq!(ids(&v, "remaining"), ["legacy-spec:specify.spec"]);
        assert_eq!(v["remaining"][0]["guide"], "docs/migration-0.8.md");
        assert!(s(&v["next"]).contains("audit --spec specify.spec"), "{v}");
        let cfg: Value = serde_json::from_str(&fs::read_to_string(&config).unwrap()).unwrap();
        assert_eq!(cfg["reviewRecords"], REVIEW_RECORDS);

        // Once the agent migrates the contract the project converges, and a rerun is a no-op.
        fs::remove_dir_all(root.join("specify.spec")).unwrap();
        let (v, code) = converge(root);
        assert_eq!((code, v["converged"].clone()), (0, json!(true)), "{v}");
        assert!(ids(&v, "applied").is_empty() && ids(&v, "remaining").is_empty());
        let settled = snapshot(root);
        let (again, code) = converge(root);
        assert_eq!(code, 0);
        assert_eq!(again, v);
        assert_eq!(snapshot(root), settled);
    }

    #[test]
    fn converge_reports_adoption() {
        crate::install::SEARCH_PATH.with(|p| *p.borrow_mut() = Some("/nonexistent".into()));
        let dir = tempdir().unwrap();
        let root = dir.path();
        write(root, "src/main.rs", "fn main() {}\n");
        write(root, "ios/App/main.swift", "let x = 1\n");
        write(root, "app.spec/spec.yaml", "areas: []\n");
        let before = snapshot(root);
        let (v, code) = converge(root);
        assert_eq!(code, 1, "{v}");
        assert_eq!(v["installed"], false);
        let remaining = ids(&v, "remaining");
        for id in [
            "adopt",
            "architecture",
            "bind-surface:ios",
            "bind-surface:src",
            "define-requirements",
            "legacy-spec:app.spec",
            "linter:rust",
            "linter:swift",
        ] {
            assert!(
                remaining.iter().any(|r| r == id),
                "{id} missing from {remaining:?}"
            );
        }
        assert!(
            ids(&v, "advisory")
                .iter()
                .any(|r| r == "project-rules:rust")
        );
        for i in arr(&v["remaining"]) {
            assert!(
                !s(&i["next"]).is_empty() && !s(&i["guide"]).is_empty(),
                "{i}"
            );
        }
        // Adoption is the agent's call: nothing is written before init.
        assert_eq!(snapshot(root), before);
        assert_eq!(converge(root).0, v);
    }

    #[test]
    fn surfaces_group_sources() {
        assert_eq!(surface("ios/App/main.swift"), "ios");
        assert_eq!(surface("packages/web/src/a.ts"), "packages/web");
        assert_eq!(surface("main.go"), ".");
    }
}

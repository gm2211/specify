use super::reports::run;
use super::*;
use tempfile::TempDir;
const RULE: &str = "openspec/specs/queue/spec.md";
const LEGACY: &str = "### Requirement: Retry\n\nThe queue SHALL retry once.\n";
const LINKS: &str =
    "- Implementation: src/q.ts\n- Formal: none (native boundary)\n- Verify: test retry\n";
fn put(root: &Path, f: &str, text: &str) {
    let p = root.join(f);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap()
}
fn save(root: &Path) {
    git(root, &["init", "-q"]).unwrap();
    git(root, &["add", "--all"]).unwrap();
    git(
        root,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "commit.gpgSign=false",
            "commit",
            "-qm",
            "fix retry",
        ],
    )
    .unwrap();
}
fn result(root: &Path, cmd: &str, o: Value) -> Value {
    let (data, code) = run(cmd, root, &o).unwrap();
    assert_eq!(code, 0, "{data}");
    data
}
fn init(root: &Path) -> Value {
    result(root, "start", json!({"tools":"none","skip-openspec":true}))
}
#[test]
fn ranked_inventory() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    put(
        root,
        "services/store/app.rs",
        "fn main() {\nassert!(true);\n}\n",
    );
    put(
        root,
        "services/store/Limit.lean",
        "theorem limit : True := by trivial",
    );
    put(root, "services/api/index.ts", "if (n > 10) return false;");
    put(
        root,
        "services/api/index.test.ts",
        "test('hidden data', run);",
    );
    save(root);
    let inv = inventory(root);
    assert_eq!(inv["maturity"], "mixed");
    assert!(
        arr(&inv["subsystems"])
            .iter()
            .any(|x| x["path"] == "services/store" && x["maturity"] == "formal")
    );
    assert_eq!(inv["candidates"][0]["kind"], "fix");
    assert!(
        arr(&inv["candidates"])
            .iter()
            .all(|x| x["status"] == "inferred")
    );
    assert!(!inv.to_string().contains("hidden data"));
}
#[test]
fn incremental_coverage() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    put(root, RULE, &format!("{LEGACY}- Implementation: src/q.ts\n"));
    put(root, "src/q.ts", "export default 1");
    assert_eq!(init(root)["adoption"]["gaps"], 1);
    let main = spec::parse(root).unwrap();
    let assess =
        |extra: &[Value]| assess_baseline(root, &main, "HEAD", true, false, extra, &Value::Null);
    assert_eq!(assess(&[])["grandfathered"], json!(["queue/Retry"]));
    put(root, "src/q.ts", "export default 2");
    assert!(!arr(&assess(&[])["errors"]).is_empty());
    assert!(baseline(root, true).is_err());
    let proposal = spec::scan(&format!("{LEGACY}{LINKS}"), "queue", RULE);
    assert_eq!(assess(arr(&proposal["requirements"]))["errors"], json!([]));
    put(root, RULE, &format!("{LEGACY}{LINKS}"));
    assert_eq!(baseline(root, true).unwrap()["findings"], json!({}));
}
#[test]
fn source_budget() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    put(root, "src/env.ts", "original");
    put(root, "src/spec/parser.ts", "original");
    put(root, "src/target/password.rb", "original");
    let debt = baseline(root, false).unwrap();
    assert_eq!(debt["sources"].as_object().unwrap().len(), 3);
    save(root);
    put(root, "src/env.ts", "edited");
    assert!(baseline(root, true).unwrap_err().contains("src/env.ts"));
    let mut fake = debt;
    fake["sources"]["src/env.ts"] = json!(format!(
        "{:x}",
        <sha2::Sha256 as sha2::Digest>::digest("edited")
    ));
    put(root, BASELINE, &fake.to_string());
    assert!(baseline(root, true).is_err());
}
#[test]
fn resolved_debt_only_warns() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    put(root, "src/q.ts", "export default 1");
    put(root, "src/old.ts", "export default 2");
    baseline(root, false).unwrap();
    save(root);
    let assess = || {
        let scan = spec::parse(root).unwrap();
        assess_baseline(root, &scan, "HEAD", true, false, &[], &Value::Null)
    };
    assert_eq!(assess()["errors"], json!([]));
    // Binding a recorded source pays debt down; the stale entry is a reminder, not a failure.
    put(root, RULE, &format!("{LEGACY}{LINKS}"));
    let paid = assess();
    assert_eq!(paid["errors"], json!([]), "{paid}");
    assert!(
        paid["warnings"]
            .to_string()
            .contains("Resolved baseline debt"),
        "{paid}"
    );
    // Growth still fails, whether a new source or an edit to a recorded one.
    put(root, "src/new.ts", "export default 3");
    assert!(assess()["errors"].to_string().contains("src/new.ts"));
    fs::remove_file(root.join("src/new.ts")).unwrap();
    put(root, "src/old.ts", "export default 4");
    assert!(assess()["errors"].to_string().contains("src/old.ts"));
}
#[test]
fn greenfield() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    assert_eq!(result(root, "status", json!({}))["initialized"], false);
    assert_eq!(init(root)["adoption"]["maturity"], "empty");
    assert_eq!(checks::config(root).unwrap()["policy"], "strict");
    put(root, "src/q.ts", "export default true");
    assert!(baseline(root, true).is_err());
    assert_eq!(init(root)["adoption"]["preserved"], true);
    put(root, RULE, &format!("{LEGACY}{LINKS}"));
    assert_eq!(baseline(root, true).unwrap()["sources"], json!({}));
}
#[test]
fn adoption_impact() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    put(root, RULE, &format!("{LEGACY}{LINKS}"));
    put(root, "src/q.ts", "export function retry() {}");
    put(root, "src/main.ts", "import {retry} from './q.js';");
    put(
        root,
        "queue.tap",
        "TAP version 13\nnot ok 1 - retry\n1..1\n",
    );
    put(
        root,
        "formal/specify.json",
        r#"{"testReports":["queue.tap"]}"#,
    );
    let report = result(root, "impact", json!({"file":"src/main.ts"}));
    assert_eq!(report["affectedRequirements"], json!(["queue/Retry"]));
    assert_eq!(report["requirements"][0]["observed"], "contradicted");
    assert!(run("impact", root, &json!({"file":"../outside"})).is_err());
}
#[test]
fn impact_detects() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    put(root, RULE, &format!("{LEGACY}{LINKS}"));
    put(root, "src/q.ts", "original");
    init(root);
    save(root);
    put(root, "src/q.ts", "edited");
    put(root, "other.py", "unmapped");
    let report = result(root, "impact", json!({"base":"HEAD"}));
    assert_eq!(report["affected"][0]["tests"], json!(["retry"]));
    assert_eq!(
        report["affected"][0]["reasons"],
        json!(["Implementation src/q.ts"])
    );
    assert_eq!(report["unmapped"], json!(["other.py"]));
    put(
        root,
        RULE,
        &format!("{LEGACY}- Formal: lean ./formal/Proof.lean Retry.ok\n"),
    );
    put(
        root,
        "formal/Proof.lean",
        "theorem Retry.ok : True := trivial",
    );
    let impact = result(root, "impact", json!({"base":"HEAD"}));
    assert!(vals(&impact["affected"][0]["reasons"]).contains(&"lean formal/Proof.lean"));
}
#[test]
fn advisory_handoff() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    put(root, RULE, &format!("{LEGACY}{LINKS}"));
    let opts = json!({"file":"proof.dfy","lemma":"Retry","requirement":"queue/Retry","lane":"breeze","semantics":"wp"});
    put(root, "proof.dfy", "// lemma Retry()");
    assert!(run("audit", root, &opts).is_err());
    put(root, "proof.dfy", "lemma {:opaque} Retry() {}");
    let report = result(root, "audit", opts);
    assert_eq!(report["mode"], "advisory");
    assert_eq!(report["claimcheck"]["mapping"][0]["lemmaName"], "Retry");
    assert_eq!(report["codeProof"]["status"], "prepared");
    assert!(s(&report["codeProof"]["prompt"]).contains("SHA-256"));
    assert!(!root.join("claimcheck-mapping.json").exists());
}
#[test]
fn inspect_project() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    put(root, "runner.py", "assert n <= 3");
    let report = result(root, "investigate", json!({}));
    assert_eq!(report["requirements"], json!([]));
    assert_eq!(
        report["inventory"]["candidates"][0]["status"],
        "unconfirmed"
    );
    assert_eq!(report["drift"]["status"], "unknown");
    assert_eq!(fs::read_dir(root).unwrap().count(), 1);
}
#[test]
fn discovery_inventories() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    put(
        root,
        "tests/run.ts",
        "test('password hidden', fn)\nassert(x)",
    );
    put(root, ".aws/private.ts", "assert(x)");
    put(
        root,
        "formal/Rule.lean",
        "theorem Valid : True := by trivial",
    );
    put(root, ".env.ts", "assert(x)");
    let data = discover(root, &json!({"deep":true})).unwrap();
    assert_eq!(arr(&data["files"]).len(), 2);
    assert_eq!(data["candidates"][1]["evidence"], "[redacted test name]");
    assert!(discover(root, &json!({"area":"../"})).is_err());
    save(root);
    fs::remove_file(root.join("tests/run.ts")).unwrap();
    assert_eq!(
        discover(root, &json!({"changed":true})).unwrap()["deleted"],
        json!(["tests/run.ts"])
    );
}
fn delivery(root: &Path) -> Value {
    put(root, "delivery/send.go", "package delivery");
    put(root, "delivery/send_test.go", "package delivery");
    put(root, "openspec/specs/.gitkeep", "");
    let mut data = finding::prompts()["template"].clone();
    data["formal"] = json!(["none (native regression)"]);
    data
}
#[test]
fn capture_regression() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let data = delivery(root);
    put(root, "finding.json", &data.to_string());
    let preview = result(root, "capture", json!({"input":"finding.json"}));
    assert!(!root.join(s(&preview["spec"])).exists());
    let written = result(
        root,
        "capture",
        json!({"input":"finding.json","write":true}),
    );
    assert_eq!(preview["delta"], written["delta"]);
    put(
        root,
        "suite.tap",
        "TAP version 13\nok 1 - TestRetryLimit\n1..1\n",
    );
    let status = result(
        root,
        "status",
        json!({"change":data["change"],"test-report":"suite.tap"}),
    );
    assert_eq!(status["requirements"][0]["tests"][0]["ok"], true);
}
#[test]
fn capture_model() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    delivery(root);
    let mut data = finding::prompts()["template"].clone();
    put(root, "formal/Retry.qnt", "module Retry {}");
    put(root, "formal/Before.qnt", "module Before {}");
    put(root, "finding.json", &data.to_string());
    let o = json!({"input":"finding.json"});
    assert_eq!(
        result(root, "capture", o.clone())["requirementId"],
        "delivery/Retry limit"
    );
    data["formal"][1] = json!("quint formal/Retry.qnt limit expect=fails");
    put(root, "finding.json", &data.to_string());
    assert!(
        run("capture", root, &o)
            .unwrap_err()
            .contains("Opposite expectations")
    );
}
#[test]
fn capture_rejects_escapes() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let mut d = delivery(root);
    let o = json!({"input":"finding.json","write":true});
    d["implementation"] = json!(["../escape.go"]);
    put(root, "finding.json", &d.to_string());
    assert!(run("capture", root, &o).is_err());
    assert!(!root.join("openspec/changes").exists());
    d["implementation"] = json!(["delivery/send.go"]);
    put(root, "finding.json", &d.to_string());
    result(root, "capture", o.clone());
    assert!(
        run("capture", root, &o)
            .unwrap_err()
            .contains("already exists")
    );
}
#[test]
fn investigate_drift() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    put(root, RULE, &format!("{LEGACY}{LINKS}"));
    put(root, "src/q.ts", "source");
    save(root);
    fs::remove_file(root.join("src/q.ts")).unwrap();
    let report = result(root, "investigate", json!({"changed":true}));
    assert_eq!(report["requirements"][0]["priority"], 2);
    assert_eq!(report["drift"]["affectedIds"], json!(["queue/Retry"]));
    put(root, RULE, LEGACY);
    let drift = result(root, "drift", json!({}));
    assert_eq!(drift["deltas"][0]["weakened"], true);
}
#[test]
fn walkthrough_brief() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    put(root, RULE, &format!("{LEGACY}\n```\n```\n{LINKS}"));
    save(root);
    let report = result(root, "investigate", json!({"walkthrough":true}));
    assert_eq!(report["properties"][0]["id"], "queue/Retry");
    assert!(report["checkoutHead"].is_string());
    fs::remove_file(root.join(RULE)).unwrap();
    let report = result(root, "investigate", json!({"walkthrough":true}));
    assert_eq!(
        report["drift"]["projectRemovals"][0]["requirementId"],
        "queue/Retry"
    );
}

#[test]
fn architecture_debt() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    put(root, "src/old.go", "package old");
    baseline(root, false).unwrap();
    save(root);
    let scan = scan(root, None).unwrap();
    let inventory = json!({"restricted":true,"error":null,"uncovered":["src/old.go"]});
    let evaluate = |inventory: &Value| {
        assess_baseline(root, &scan, "HEAD", true, false, &[], inventory)["errors"].clone()
    };
    assert!(!arr(&evaluate(&inventory)).is_empty());
    let mut ledger: Value =
        serde_json::from_str(&fs::read_to_string(root.join(BASELINE)).unwrap()).unwrap();
    ledger["architecture"] = ledger["sources"].clone();
    put(root, BASELINE, &ledger.to_string());
    assert_eq!(evaluate(&inventory), json!([]));
    save(root);
    put(root, "src/new.go", "package new");
    ledger["architecture"]["src/new.go"] = json!(format!(
        "{:x}",
        <sha2::Sha256 as sha2::Digest>::digest("package new")
    ));
    put(root, BASELINE, &ledger.to_string());
    assert!(
        evaluate(&inventory)
            .to_string()
            .contains("without AEL ownership")
    );
    ledger.as_object_mut().unwrap().remove("architecture");
    put(root, BASELINE, &ledger.to_string());
    assert!(
        evaluate(&inventory)
            .to_string()
            .contains("Cannot drop architecture")
    );
}

#[test]
fn proactive_assessment() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let plain = json!({});
    let events = json!({"observations":"events"});
    let checked = json!({"observations":"events","rules":"rules"});
    assert_eq!(result(root, "assess", plain)["maturity"], "empty");
    put(root, "src/q.ts", "logger.info('do not echo');");
    put(
        root,
        "events",
        r#"{"operation":"retry","input":{},"output":{"attempts":3}}"#,
    );
    let no_spec = result(root, "assess", events.clone());
    assert_eq!(no_spec["observed"]["unlinked"], 1);
    assert_eq!(no_spec["assets"]["telemetryLeads"][0]["line"], 1);
    assert!(!no_spec.to_string().contains("do not echo"));
    assert!(!root.join("openspec").exists());
    assert!(run("assess", root, &json!({"rules":"rules"})).is_err());
    put(root, RULE, &format!("{LEGACY}{LINKS}"));
    put(
        root,
        "events",
        r#"{"requirement":"queue/Retry","operation":"retry","input":{},"output":{"attempts":3}}"#,
    );
    let linked = result(root, "assess", events);
    assert_eq!(linked["coverage"]["sampledIds"], json!(["queue/Retry"]));
    assert!(linked["verified"]["conformance"].is_null());
    put(
        root,
        "rules",
        r#"[{"requirement":"queue/Retry","operation":"retry","expect":{"output.attempts":2}}]"#,
    );
    let (failed, code) = run("assess", root, &checked).unwrap();
    assert_eq!(code, 1);
    assert_eq!(failed["opportunities"][0]["target"]["line"], 1);
    assert_eq!(failed["verified"]["conformance"]["valid"], false);
    assert!(!root.join("formal").exists());
}
fn lint_status(root: &Path) -> BTreeMap<String, String> {
    arr(&inventory(root)["linters"])
        .iter()
        .map(|r| (s(&r["language"]).to_owned(), s(&r["status"]).to_owned()))
        .collect()
}
#[test]
fn linter_setup_per_language() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    put(root, "src/app.py", "def f():\n    return 1\n");
    put(root, "web/index.ts", "export const x = 1;\n");
    put(root, "scripts/build.sh", "echo hi\n");
    put(root, "tests/test_app.py", "def test_f():\n    pass\n");
    let none = inventory(root);
    let status = lint_status(root);
    assert_eq!(
        status,
        BTreeMap::from([
            ("Python".into(), "missing".into()),
            ("Shell".into(), "missing".into()),
            ("TypeScript".into(), "missing".into()),
        ])
    );
    let gaps = vals(&none["gaps"]).join("\n");
    assert!(
        gaps.contains("No linter set up for Python (1 source files). Add Ruff"),
        "{gaps}"
    );
    assert!(gaps.contains("Run it in CI and a hook so agents read its output."));
    // Configuration alone is not enough: nothing runs it.
    put(
        root,
        "pyproject.toml",
        "[project]\nname='a'\n[tool.ruff]\nline-length = 100\n",
    );
    put(root, "eslint.config.mjs", "export default [];\n");
    let status = lint_status(root);
    assert_eq!(status["Python"], "configured");
    assert_eq!(status["TypeScript"], "configured");
    let gaps = vals(&inventory(root)["gaps"]).join("\n");
    assert!(
        gaps.contains(
            "Python has linter configuration (pyproject.toml) but no CI job or hook runs it"
        ),
        "{gaps}"
    );
    // CI runs a package script, which runs a project script, which runs the linters.
    put(
        root,
        "package.json",
        r#"{"scripts":{"check":"npm run lint","lint":"eslint . && bash scripts/lint.sh"}}"#,
    );
    put(root, "scripts/lint.sh", "ruff check .\n");
    put(
        root,
        ".github/workflows/ci.yml",
        "jobs:\n  t:\n    steps:\n      - run: npm run check\n",
    );
    put(
        root,
        ".githooks/pre-push",
        "#!/bin/sh\nshellcheck scripts/*.sh\n",
    );
    let status = lint_status(root);
    assert!(status.values().all(|v| v == "enforced"), "{status:?}");
    assert!(
        !vals(&inventory(root)["gaps"])
            .iter()
            .any(|g| g.contains("linter"))
    );
    // Languages without a dedicated rule fall back to Semgrep.
    put(root, "src/main.zig", "pub fn main() void {}\n");
    let rows = inventory(root)["linters"].clone();
    let zig = arr(&rows).iter().find(|r| r["language"] == "Zig").unwrap();
    assert_eq!(zig["status"], "missing");
    assert!(s(&zig["tool"]).starts_with("Semgrep"));
}
#[test]
fn assessment_ranks_missing_linters() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    put(root, "src/lib.rs", "pub fn f() -> u8 { 1 }\n");
    let v = result(root, "assess", json!({}));
    assert_eq!(v["opportunities"][0]["priority"], 1);
    assert_eq!(v["opportunities"][0]["target"], "Rust linter");
    assert!(s(&v["opportunities"][0]["action"]).contains("cargo clippy"));
    let text = result(root, "assess", json!({"format":"text"}));
    assert!(s(&text).contains("Linters: Rust missing."), "{text}");
    put(
        root,
        ".pre-commit-config.yaml",
        "repos:\n- hooks:\n  - id: clippy\n",
    );
    let v = result(root, "assess", json!({}));
    assert_eq!(v["linters"][0]["status"], "enforced");
    assert_ne!(v["opportunities"][0]["target"], "Rust linter");
}
#[test]
fn project_rules_per_language() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    put(root, "src/lib.rs", "pub fn f() -> u8 { 1 }\n");
    put(root, "src/app.go", "package main\nfunc main() {}\n");
    put(root, "src/gen.zig", "pub fn main() void {}\n");
    let rows = inventory(root)["linters"].clone();
    let rule = |lang: &str| {
        s(&arr(&rows).iter().find(|r| r["language"] == lang).unwrap()["rules"]).to_owned()
    };
    assert!(rule("Rust").contains("disallowed-methods"));
    assert!(rule("Rust").contains("Dylint"));
    assert!(rule("Go").contains("go/analysis"));
    assert!(rule("Zig").contains("ast-grep"));
    let text = result(root, "assess", json!({"format":"text"}));
    assert!(
        s(&text).contains("Project rules: encode structural properties as AST lint rules. Go with"),
        "{text}"
    );
    // Agents get the same guidance from the installed instructions, the skill and the guide.
    let agents = include_str!("../actions/agents.md.in");
    let skill = include_str!("../../skills/specify-sdd/SKILL.md");
    let guide = crate::guide::topic("implement").unwrap().to_string();
    for text in [agents, skill, guide.as_str()] {
        assert!(text.contains("AST"), "{text}");
        assert!(text.contains("boundaries"), "{text}");
    }
}
#[test]
fn warn_changed_gaps() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let spec = format!(
        "{LEGACY}- Implementation: src/q.ts\n\n### Requirement: Order\n\nThe queue SHALL keep order.\n- Formal: none (boundary)\n"
    );
    put(root, RULE, &spec);
    put(root, "src/q.ts", "export default 1");
    init(root);
    save(root);
    put(root, "src/q.ts", "export default 2");
    let gate = |policy: &str| {
        let opts = json!({"policy":policy,"skip-verify":true,"base":"HEAD"});
        crate::checks::run("gate", root, &opts).unwrap()
    };
    let (report, exit) = gate("warn");
    assert_eq!(exit, 0, "{report}");
    assert!(
        report["warnings"]
            .to_string()
            .contains("Changed coverage gap: "),
        "{report}"
    );
    for policy in ["incremental", "strict"] {
        let (report, exit) = gate(policy);
        assert_eq!(exit, 1, "{report}");
        assert!(
            report["failures"]
                .to_string()
                .contains("New or changed coverage gap: "),
            "{report}"
        );
    }
    // A gap the baseline does not record still fails under warn.
    let drop = "### Requirement: Drop\n\nThe queue SHALL drop.\n";
    put(root, RULE, &format!("{spec}\n{drop}"));
    let (report, exit) = gate("warn");
    assert_eq!(exit, 1, "{report}");
    assert!(
        report["failures"].to_string().contains("queue/Drop"),
        "{report}"
    );
}
#[test]
fn legacy_baseline_keys() {
    // 0.15 keyed gaps by message text; a later release reworded the message.
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let covered = "\n### Requirement: Order\n\nThe queue SHALL keep order.\n- Verify: test order\n";
    put(
        root,
        RULE,
        &format!("{LEGACY}- Implementation: src/q.ts\n{covered}"),
    );
    put(root, "src/q.ts", "export default 1");
    init(root);
    let current: Value =
        serde_json::from_str(&fs::read_to_string(root.join(BASELINE)).unwrap()).unwrap();
    assert_eq!(current["version"], 2);
    let hash = current["findings"][r#"["queue/Retry","unlinked"]"#].clone();
    assert!(hash.is_string(), "{current}");
    let old = r#"["queue/Retry","unlinked","no Formal link and no waiver; add a link or \"Formal: none (reason)\""]"#;
    let mut legacy = current.clone();
    legacy["version"] = json!(1);
    legacy["findings"] = json!({ old: hash });
    let legacy_text = format!("{legacy:#}\n");
    put(root, BASELINE, &legacy_text);
    save(root);
    let gate = |policy: &str| {
        let opts = json!({"policy":policy,"skip-verify":true,"base":"HEAD"});
        crate::checks::run("gate", root, &opts).unwrap()
    };
    let ledger = || {
        let scan = spec::parse(root).unwrap();
        assess_baseline(root, &scan, "HEAD", true, false, &[], &Value::Null)
    };
    // The unchanged 0.15 gap stays recorded: warn passes and the baseline raises no error.
    let (report, exit) = gate("warn");
    assert_eq!(exit, 0, "{report}");
    assert!(!report.to_string().contains("coverage gap"), "{report}");
    assert!(
        report["warnings"]
            .to_string()
            .contains("uses the version 1 format"),
        "{report}"
    );
    let (report, _) = gate("incremental");
    assert!(!report.to_string().contains("coverage gap"), "{report}");
    assert_eq!(ledger()["errors"], json!([]));
    assert_eq!(ledger()["grandfathered"], json!(["queue/Retry"]));
    // Upgrade rewrites the keys in place and keeps the hash.
    let (report, code) = crate::install::run(
        "upgrade",
        root,
        &json!({}),
        crate::setup_inputs(root).unwrap(),
    )
    .unwrap();
    assert_eq!(code, 0, "{report}");
    assert!(
        arr(&report["changes"]).contains(&json!(BASELINE)),
        "{report}"
    );
    let migrated: Value =
        serde_json::from_str(&fs::read_to_string(root.join(BASELINE)).unwrap()).unwrap();
    assert_eq!(migrated["version"], 2);
    assert_eq!(
        migrated["findings"],
        json!({r#"["queue/Retry","unlinked"]"#: hash})
    );
    assert_eq!(migrated["sources"], legacy["sources"]);
    // Against the 0.15 baseline on the base branch, the migration is neither growth nor a rewrite.
    let (report, exit) = gate("warn");
    assert_eq!(exit, 0, "{report}");
    assert!(!report.to_string().contains("coverage gap"), "{report}");
    assert!(!report.to_string().contains("version 1 format"), "{report}");
    assert_eq!(ledger()["errors"], json!([]));
    assert_eq!(ledger()["grandfathered"], json!(["queue/Retry"]));
    assert!(baseline(root, true).is_ok());
    // Real growth still fails, and the failure shows the current message.
    put(root, "src/q.ts", "export default 2");
    let (report, exit) = gate("incremental");
    assert_eq!(exit, 1, "{report}");
    assert!(!arr(&ledger()["errors"]).is_empty());
    assert!(
        report["failures"]
            .to_string()
            .contains("New or changed coverage gap: queue/Retry (unlinked): no Verify test"),
        "{report}"
    );
    assert!(baseline(root, true).is_err());
    // baseline --refresh also accepts a version 1 file and writes version 2.
    put(root, "src/q.ts", "export default 1");
    put(root, BASELINE, &legacy_text);
    assert_eq!(
        baseline(root, true).unwrap()["findings"],
        json!({r#"["queue/Retry","unlinked"]"#: hash})
    );
    // A version 1 entry that was hand-edited to the reworded message reads the same way, and a
    // per-property gap keeps its property.
    let h = "0".repeat(64);
    let edited = json!({"version":1,"sources":{},"findings":{
        r#"["a/B","unlinked","no Verify test, no Formal link and no waiver; add \"Verify: test <test name>\" or a Formal link"]"#: h,
        r#"["a/B","no-before","Safe has no expect=fails link, so nothing shows it can fail; link a before model or mutation"]"#: h,
    }});
    let (d, legacy) = read_baseline(&edited.to_string()).unwrap();
    assert!(legacy);
    assert_eq!(
        d["findings"],
        json!({r#"["a/B","no-before","Safe"]"#: h, r#"["a/B","unlinked"]"#: h})
    );
    // Entries that do not have the version 1 shape are rejected, not silently dropped.
    let bad = json!({"version":1,"sources":{},"findings":{r#"["a/B","unlinked"]"#: h}});
    assert!(read_baseline(&bad.to_string()).is_err());
    let bad = json!({"version":1,"sources":{},"findings":{r#"["a/B","no-before","reworded"]"#: h}});
    assert!(read_baseline(&bad.to_string()).is_err());
}
#[test]
fn project_rules_are_recognized() {
    let found = |root: &Path, lang: &str| {
        let rows = inventory(root)["linters"].clone();
        arr(&rows).iter().find(|r| r["language"] == lang).unwrap()["projectRules"].clone()
    };
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    put(root, "src/a.ts", "export const a = 1\n");
    put(root, "src/b.py", "b = 1\n");
    put(root, "package.json", r#"{"scripts":{"lint":"eslint ."}}"#);
    put(
        root,
        ".github/workflows/ci.yml",
        "jobs:\n  a:\n    steps:\n      - run: npm run lint\n",
    );
    // A linter without project rules, and generated AEL boundaries alone, keep the advice.
    let plain = "import b from './.ael/boundaries.eslint.json' with { type: 'json' };\nexport default [b];\n";
    put(root, "eslint.config.mjs", plain);
    let test =
        "import { ESLint } from 'eslint';\ntest('rule', () => new ESLint().lintText('x'));\n";
    put(root, "tests/lint.test.ts", test);
    assert_eq!(found(root, "TypeScript"), json!([]));
    // A restriction inside the generated boundaries region is not a project rule.
    put(
        root,
        "eslint.config.mjs",
        "export default [\n// specify:begin:boundaries\n{ rules: { 'no-restricted-imports': ['error', 'X'] } },\n// specify:end:boundaries\n];\n",
    );
    put(
        root,
        "tests/lint.test.ts",
        "test('no-restricted- eslint', () => new ESLint().lintText('x'));\n",
    );
    assert_eq!(found(root, "TypeScript"), json!([]));
    put(root, "eslint.config.mjs", plain);
    put(root, "tests/lint.test.ts", test);
    // Built-in selectors and a local plugin both count, once a test exercises them.
    for config in [
        "export default [{ rules: { 'no-restricted-syntax': ['error', 'X'] } }];\n",
        "import project from './lint/rules.mjs';\nexport default [project];\n",
    ] {
        put(root, "eslint.config.mjs", config);
        assert_eq!(found(root, "TypeScript"), json!(["eslint.config.mjs"]));
        put(root, "tests/lint.test.ts", "test('other', () => {});\n");
        assert_eq!(found(root, "TypeScript"), json!([]));
        put(root, "tests/lint.test.ts", test);
    }
    // Rules that neither CI nor a hook runs do not count.
    put(root, ".github/workflows/ci.yml", "jobs: {}\n");
    assert_eq!(found(root, "TypeScript"), json!([]));
    // Any language counts through a change review row that names an existing rule and a test.
    let record = |rule: &str| {
        let row = json!({"path":"src/b.py","test":"t","staticRule":{"rule":rule,"reason":"r"}});
        put(
            root,
            "formal/review.json",
            &json!({"rows":[row]}).to_string(),
        )
    };
    for rule in ["none", "lint/missing.yml"] {
        record(rule);
        assert_eq!(found(root, "Python"), json!([]));
    }
    put(root, "lint/clock.yml", "language: python\n");
    record("lint/clock.yml");
    assert_eq!(found(root, "Python"), json!(["lint/clock.yml"]));
    assert_eq!(found(root, "TypeScript"), json!([]));
}

use super::*;
use crate::install::{agents_content, project_file};
fn run(cmd: &str, root: &Path, o: &Value) -> R<(Value, i32)> {
    match cmd {
        "init" | "doctor" | "upgrade" => {
            crate::install::run(cmd, root, o, crate::setup_inputs(root)?)
        }
        _ => super::run(cmd, root, o),
    }
}
use std::{
    os::unix::fs::{PermissionsExt, symlink},
    process::Command,
};
use tempfile::tempdir;
fn write(root: &Path, file: &str, body: &str) {
    let p = root.join(file);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, body).unwrap();
}
fn executable(root: &Path, file: &str, body: &str) {
    write(root, file, body);
    fs::set_permissions(root.join(file), fs::Permissions::from_mode(0o755)).unwrap()
}
#[test]
fn approved_theorem_comparison() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(root, "solution.lean", "solution");
    write(root, "challenge.lean", "challenge");
    write(root, "lakefile.toml", "project config");
    let lake = root.join("lake");
    executable(
        root,
        "lake",
        r#"#!/bin/sh
set -eu
test "$1" = comparator
grep -q '"theorem_names":\["Foo","Bar"\]' comparator.json
grep -q challenge Challenge*.lean
grep -q solution Solution*.lean
! grep -q project lakefile.toml
echo 'Your solution is okay!'
"#,
    );
    let check = json!({"file":"solution.lean","property":"Foo","witness":"Bar"});
    let compare = |p| compare_lean(root, &check, p, lake.to_str().unwrap(), 5000);
    assert_eq!(compare("challenge.lean")["status"], "holds");
    assert_eq!(compare("solution.lean")["status"], "error");
    executable(root, "lake", "#!/bin/sh\necho 'No acceptance'\n");
    assert_eq!(compare("challenge.lean")["status"], "error");
}
#[test]
fn managed_agent_instructions() {
    let before = "custom\n<!-- specify:begin:intent-workflow -->old<!-- specify:end:intent-workflow -->\nmore";
    let updated = agents_content(before, "new").unwrap();
    assert_eq!(updated, agents_content(&updated, "new").unwrap());
    assert!(updated.starts_with("custom\n\nmore"));
    assert!(!updated.contains("old"));
    assert!(agents_content(&(updated.clone() + &updated), "new").is_err());
}
#[test]
fn portable_bootstrap() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(root, "specify", "project tool");
    write(root, "AGENTS.md", "custom");
    write(root, ".git/hooks/pre-push", "custom");
    write(
        root,
        ".claude/settings.json",
        r#"{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"custom"},{"type":"command","command":"specify gate --hook stop --changed --skip-verify"}]}]}}"#,
    );
    let o = json!({"skip-openspec":true});
    let (v, _) = run("init", root, &o).unwrap();
    assert_eq!(v["hooks"]["prePush"], "skipped-existing-hook");
    assert_eq!(
        fs::read_to_string(root.join("specify")).unwrap(),
        "project tool"
    );
    assert_eq!(
        fs::read_to_string(root.join(".git/hooks/pre-push")).unwrap(),
        "custom"
    );
    let hooks = || -> Value {
        serde_json::from_slice(&fs::read(root.join(".claude/settings.json")).unwrap()).unwrap()
    };
    let expected = json!({"hooks":{"Stop":[{"hooks":[
        {"type":"command","command":"custom"},
        {"type":"command","command":"./formal/specify gate --hook stop --changed --skip-verify"}
    ]}]}});
    assert_eq!(hooks(), expected);
    let readme = root.join("formal/README.md");
    assert!(fs::read_to_string(&readme).unwrap().contains("guide"));
    fs::write(&readme, "My formal guide").unwrap();
    assert_eq!(
        fs::read(root.join(".claude/skills/specify-sdd/SKILL.md")).unwrap(),
        fs::read(root.join(".agents/skills/specify-sdd/SKILL.md")).unwrap()
    );
    assert_eq!(run("init", root, &o).unwrap().0["changes"], json!([]));
    assert_eq!(hooks(), expected);
    assert_eq!(fs::read_to_string(readme).unwrap(), "My formal guide");
}
#[test]
fn architecture_migration() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let config = "formal/specify.json";
    let legacy = r#"{"policy":"incremental","testReports":["go.tap"]}"#;
    write(root, config, legacy);
    write(root, "internal/broker/main.go", "package broker");
    let (preview, code) = run("upgrade", root, &json!({"dry-run":true})).unwrap();
    assert_eq!(code, 0, "{preview}");
    assert!(arr(&preview["changes"]).contains(&json!(".ael/system.k")));
    assert_eq!(fs::read_to_string(root.join(config)).unwrap(), legacy);
    assert!(!root.join(".ael").exists());
    let (report, code) = run("upgrade", root, &json!({})).unwrap();
    assert_eq!(code, 0, "{report}");
    let migrated = crate::common::config(root).unwrap();
    assert_eq!(migrated["policy"], "incremental");
    assert_eq!(migrated["testReports"], json!(["go.tap"]));
    assert_eq!(migrated["architecture"]["required"], true);
    assert!(s(&report["architecture"]["next"]).contains("control.json"));
    assert!(root.join(".ael/kcl.mod").is_file());
    assert!(!root.join(".ael/control.json").exists());
    let model = "# Preserve my architecture";
    write(root, ".ael/system.k", model);
    let (result, code) = run("init", root, &json!({"skip-openspec":true})).unwrap();
    assert_eq!(code, 0, "{result}");
    assert_eq!(
        fs::read_to_string(root.join(".ael/system.k")).unwrap(),
        model
    );

    let fresh = tempdir().unwrap();
    write(fresh.path(), "src/lib.rs", "pub fn run() {}");
    let (result, code) = run("init", fresh.path(), &json!({"skip-openspec":true})).unwrap();
    assert_eq!(code, 0, "{result}");
    assert!(fresh.path().join(".ael/kcl.mod").is_file());
    assert_eq!(
        crate::common::config(fresh.path()).unwrap()["architecture"],
        migrated["architecture"]
    );
}
#[test]
fn installation_drift() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    run("init", root, &json!({"skip-openspec":true,"ci":true})).unwrap();
    let wrapper = root.join("formal/specify");
    fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o644)).unwrap();
    write(
        root,
        ".github/workflows/own.yml",
        "uses: gm2211/specify/.github/workflows/formal.yml@v0.0.1",
    );
    assert_eq!(run("doctor", root, &json!({})).unwrap().1, 1);
    let v = run("upgrade", root, &json!({"dry-run":true})).unwrap().0;
    assert_eq!(v["applied"], false);
    assert_eq!(v["changes"], json!(["formal/specify"]));
    assert_eq!(arr(&v["findings"]).len(), 1);
    assert_eq!(
        fs::metadata(&wrapper).unwrap().permissions().mode() & 0o100,
        0
    );
    run("upgrade", root, &json!({})).unwrap();
    assert_ne!(
        fs::metadata(wrapper).unwrap().permissions().mode() & 0o100,
        0
    );
}
#[test]
fn upgrade_safety() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let o = json!({"skip-openspec":true});
    assert!(project_file(root, "../AGENTS.md").is_err());
    symlink(root.join("absent"), root.join(".agents")).unwrap();
    assert!(run("init", root, &o).is_err());
    assert!(!root.join("formal").exists());
    assert!(!root.join("AGENTS.md").exists());
    fs::remove_file(root.join(".agents")).unwrap();
    run("init", root, &o).unwrap();
    write(root, "formal/specify", "custom");
    let (v, exit) = run("upgrade", root, &o).unwrap();
    assert_eq!(exit, 2);
    assert!(s(&v["findings"][0]).contains("customized"));
    assert_eq!(
        fs::read_to_string(root.join("formal/specify")).unwrap(),
        "custom"
    );
}
#[test]
fn release_integrity() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    run("init", root, &json!({"skip-openspec":true,"tools":"none"})).unwrap();
    let version = env!("CARGO_PKG_VERSION");
    executable(
        root,
        "curl",
        r#"#!/bin/sh
cp "${4##*/}" "$6"
"#,
    );
    executable(
        root,
        "package/bin/specify",
        &format!(
            "#!/bin/sh\nif [ \"$1\" = --version ]; then echo {version}; else echo \"$2\"; fi\n"
        ),
    );
    let archive = format!("specify-{version}.tgz");
    assert!(
        Command::new("tar")
            .current_dir(root)
            .args(["-czf", &archive, "package"])
            .status()
            .unwrap()
            .success()
    );
    let run = || {
        Command::new(root.join("formal/specify"))
            .current_dir(root)
            .env("XDG_CACHE_HOME", root.join("cache"))
            .env(
                "PATH",
                format!("{}:{}", root.display(), std::env::var("PATH").unwrap()),
            )
            .args(["discover", "two words"])
            .output()
            .unwrap()
    };
    write(root, "SHA256SUMS", &format!("bad  {archive}\n"));
    assert!(!run().status.success());
    write(
        root,
        "SHA256SUMS",
        &format!(
            "{}  {archive}\n",
            sha(fs::read(root.join(&archive)).unwrap())
        ),
    );
    assert_eq!(run().stdout, b"two words\n");
    executable(root, "curl", "#!/bin/sh\nexit 1\n");
    assert_eq!(run().stdout, b"two words\n");
}
#[test]
fn candidate_discovery() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let rows=(0..4).map(|i|json!({"requirement":"r","operation":"op","input":{"id":i,"x":i%2},"output":{"id":i,"ok":i%2==0}}).to_string()).collect::<Vec<_>>().join("\n");
    write(root, "events", &rows);
    let v = run("discover", root, &json!({"observations":"events"}))
        .unwrap()
        .0;
    assert_eq!(v["scope"], "advisory");
    assert_eq!(arr(&v["candidates"]).len(), 3);
    assert!(
        arr(&v["candidates"])
            .iter()
            .any(|c| c["same"]["output.id"] == "input.id")
    );
}
#[test]
fn telemetry_scope() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let event = |i| json!({"operation":"op","source":"logs","observedAt":i,"input":{"id":i},"output":{"id":i}});
    let linked = json!({"requirement":"r","operation":"op","input":{"id":0},"output":{"id":1}});
    let opts = json!({"observations":"events","rules":"rules"});
    write(
        root,
        "events",
        &format!("{}\n{}\n{}", event(9), linked, event(4)),
    );
    let v = run("discover", root, &opts).unwrap().0;
    assert_eq!(
        v["observed"]["groups"],
        json!([
            {"requirement":null,"operation":"op","count":2},
            {"requirement":"r","operation":"op","count":1}
        ])
    );
    assert_eq!(v["observed"]["unlinked"], 2);
    assert_eq!(v["observed"]["timestamped"], 2);
    assert_eq!(v["observed"]["windowStart"], 4);
    assert_eq!(v["observed"]["windowEnd"], 9);
    assert_eq!(v["observed"]["sources"], json!(["logs"]));
    assert_eq!(
        v["candidates"],
        json!([{"requirement":null,"operation":"op","same":{"output.id":"input.id"},"support":2,"total":2}])
    );
    let (assessment, code) =
        assess_sample(root, &json!({"observations":"events","format":"text"})).unwrap();
    assert_eq!(code, 0);
    assert_eq!(assessment["observed"], v["observed"]);
    assert_eq!(assessment["candidates"], v["candidates"]);
    assert!(assessment["conformance"].is_null());
    assert!(
        assess_sample(root, &opts)
            .unwrap_err()
            .contains("events:1.requirement")
    );
    let mut selected = opts;
    selected["requirement"] = json!("r");
    let scoped = run("discover", root, &selected).unwrap().0;
    assert_eq!(scoped["observed"]["count"], 1);
    assert_eq!(scoped["observed"]["sources"], json!([]));
    assert!(scoped["observed"]["windowStart"].is_null());
    write(
        root,
        "rules",
        r#"[{"requirement":"r","operation":"op","expect":{"output.id":1}}]"#,
    );
    assert!(
        run("conform", root, &selected)
            .unwrap_err()
            .contains("events:1.requirement")
    );
    let mut valid = linked;
    valid["observedAt"] = json!(4);
    write(root, "events", &valid.to_string());
    let (report, code) = run("conform", root, &selected).unwrap();
    assert_eq!(code, 0);
    assert_eq!(report["observed"]["windowEnd"], 4);
    let (assessment, code) = assess_sample(root, &selected).unwrap();
    assert_eq!(code, 0);
    assert_eq!(assessment["conformance"]["witnesses"], json!([1]));
    valid["output"]["id"] = json!(0);
    write(root, "events", &valid.to_string());
    let (assessment, code) = assess_sample(root, &selected).unwrap();
    assert_eq!(code, 1);
    assert_eq!(assessment["conformance"]["failures"][0]["line"], 1);
    for (key, val) in [
        ("observedAt", json!(-1)),
        ("source", json!(" ")),
        ("requirement", Value::Null),
    ] {
        let mut bad = valid.clone();
        bad[key] = val;
        write(root, "events", &bad.to_string());
        assert!(run("discover", root, &selected).unwrap_err().contains(key));
    }
}
#[test]
fn observed_conformance() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let event = |n| json!({"requirement":"r","operation":"op","trace":"a","before":{"n":n},"after":{"n":n+1},"input":{"id":n},"output":{"id":n,"ok":true}});
    let rule = json!({"requirement":"r","operation":"op","same":{"output.id":"input.id"},"forbid":{"output.ok":false}});
    let check = || {
        run(
            "conform",
            root,
            &json!({"observations":"events","rules":"rules"}),
        )
        .unwrap()
    };
    write(root, "rules", &json!([rule]).to_string());
    write(root, "events", &format!("{}\n{}", event(1), event(2)));
    assert_eq!(check().0["witnesses"], json!([2]));
    assert_eq!(check().1, 0);
    write(root, "events", &format!("{}\n{}", event(1), event(3)));
    assert_eq!(check().0["failures"][0]["line"], 2);
    write(root, "events", &event(1).to_string());
    let mut bad = rule;
    bad["forbid"] = json!({"output.missing":null});
    write(root, "rules", &json!([bad]).to_string());
    assert_eq!(check().1, 1);
}
fn refinement_fixture(root: &Path) {
    write(
        root,
        "openspec/specs/x/spec.md",
        "### Requirement: Test\nMUST work.",
    );
    write(root, "src", "x");
    write(root, "bin", "y");
    let spec=json!({"version":1,"sources":["src"],"artifacts":["bin"],"cases":[{"requirement":"x/Test","input":{"a":1,"b":2},"expected":true}]}).to_string();
    write(root, "formal/refinement.json", &spec);
    let report = json!({"version":1,"contractSha256":sha(spec),"files":{"src":sha("x"),"bin":sha("y")},"observations":[{"requirement":"x/Test","input":{"b":2,"a":1},"actual":true}]});
    write(root, "reports/refinement.json", &report.to_string());
}
#[test]
fn finite_case_coverage() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    refinement_fixture(root);
    let check = || run("refine", root, &json!({})).unwrap();
    assert_eq!(check().0["matched"], 1);
    assert_eq!(check().1, 0);
    let file = root.join("reports/refinement.json");
    let mut report: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    report["observations"][0]["actual"] = json!(false);
    fs::write(&file, report.to_string()).unwrap();
    assert_eq!(check().0["counterexamples"][0]["actual"], false);
    report["observations"] = json!([]);
    fs::write(&file, report.to_string()).unwrap();
    assert_eq!(check().1, 1);
}
#[test]
fn evidence_identity() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    for file in ["src", "bin", "formal/refinement.json"] {
        refinement_fixture(root);
        write(root, file, "{}");
        assert_eq!(run("refine", root, &json!({})).unwrap().1, 1);
    }
}
#[test]
fn caller_mutation_evidence() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(root, "src", "source");
    let plan=json!({"version":1,"inputs":["src"],"mutants":[{"id":"m","requirement":"r","case":"control","expected":{"ok":true},"violation":{"ok":false}}]}).to_string();
    write(root, "formal/mutations.json", &plan);
    let completed = |ok| json!({"status":"completed","value":{"ok":ok}});
    let check = |baseline: Value, mutant: Value| {
        write(root,"reports/mutations.json",&json!({"version":1,"inputs":{"src":sha("source")},"planSha256":sha(&plan),"results":[{"id":"m","case":"control","baseline":baseline,"mutant":mutant}]}).to_string());
        run("mutate", root, &json!({})).unwrap().0
    };
    assert_eq!(check(completed(true), completed(false))["valid"], true);
    assert_eq!(
        check(completed(true), completed(true))["results"][0]["status"],
        "survived"
    );
    assert_eq!(
        check(completed(false), completed(false))["results"][0]["status"],
        "inconclusive"
    );
    assert_eq!(
        check(completed(true), json!({"status":"timeout"}))["results"][0]["status"],
        "inconclusive"
    );
    write(root, "src", "stale");
    assert_eq!(check(completed(true), completed(false))["valid"], false);
}
const RULE: &str = "### Requirement: Send\n\nService SHALL reply.\n\n#### Scenario: Accepted\n- **WHEN** sent\n- **THEN** reply";
fn save(root: &Path, t: &str) -> R<Value> {
    design::execute(
        root,
        &json!({"area":"x","change":"send","save":true,"propose":true}),
        t,
    )
}
fn accept(root: &Path, v: &Value) -> R<Value> {
    design::run(
        root,
        &json!({"area":"x","change":"send","accept":v["revision"],"decision":"approved","history":true,"details":true}),
    )
}
#[test]
fn behavior_review_flags_ambiguity_and_conflicts() {
    let dir = tempdir().unwrap();
    let e = save(
        dir.path(),
        &(RULE.to_owned() + "\n#### Scenario: accepted\nWhen sent\nThen nothing\nTODO"),
    )
    .unwrap_err();
    assert!(
        e.contains("Duplicate scenario names.")
            && e.contains("Conflicting outcomes")
            && e.contains("Ambiguous placeholder")
    );
}
#[test]
fn design_iterations_preserve_history_and_evidence_through_acceptance() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let original = RULE.to_owned() + "\n- Verify: test x/test\n- Implementation: file.rs";
    write(root, "openspec/specs/x/spec.md", &original);
    save(root, &RULE.replace("reply", "respond")).unwrap();
    let p = save(root, &RULE.replace("reply", "answer")).unwrap();
    let v = accept(root, &p).unwrap();
    assert_eq!(v["stage"], "accepted");
    assert_eq!(arr(&v["iterations"]).len(), 2);
    assert_eq!(arr(&v["evidence"]).len(), 2);
    assert_eq!(
        fs::read_to_string(root.join("openspec/specs/x/spec.md")).unwrap(),
        original
    );
    assert!(accept(root, &p).is_err());
}
#[test]
fn acceptance_guards_reject_unresolved_or_stale_proposals() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    assert!(save(root, &format!("## Open questions\nWho?\n{RULE}")).is_err());
    let p = save(root, RULE).unwrap();
    let q = save(root, &RULE.replace("reply", "answer")).unwrap();
    assert!(accept(root, &p).is_err());
    write(root, "openspec/specs/x/spec.md", RULE);
    assert!(accept(root, &q).is_err());
    let fresh = save(root, &RULE.replace("reply", "answer")).unwrap();
    write(
        root,
        "openspec/changes/other/specs/x/spec.md",
        "## RENAMED Requirements\n- FROM: `### Requirement: Send`",
    );
    assert!(accept(root, &fresh).unwrap_err().contains("Overlapping"));
}

#[test]
fn openspec_setup_preserves_existing_project() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    executable(
        root,
        "openspec-stub",
        "#!/bin/sh
set -eu
test \"$*\" = 'init --tools claude,codex .'
mkdir openspec
echo keep > openspec/config.yaml
",
    );
    let opts = json!({"openspec-bin":root.join("openspec-stub")});
    let (first, status) = run("init", root, &opts).unwrap();
    assert_eq!(status, 0);
    assert_eq!(first["openspec"], "initialized");
    let (second, status) = run("init", root, &opts).unwrap();
    assert_eq!(status, 0);
    assert_eq!(second["openspec"], "existing");
    assert_eq!(
        fs::read_to_string(root.join("openspec/config.yaml")).unwrap(),
        "keep
"
    );
}

#[test]
fn setup_failure_does_not_apply_installation() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    executable(root, "openspec-stub", "#!/bin/sh\nexit 3\n");
    let (_, code) = run(
        "init",
        root,
        &json!({"openspec-bin":root.join("openspec-stub")}),
    )
    .unwrap();
    assert_eq!(code, 2);
    assert!(!root.join("formal").exists());
    assert!(!root.join("AGENTS.md").exists());
}

#[test]
fn symlink_instruction_target_requires_explicit_selection() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(root, "CLAUDE.md", "Team instructions\n");
    symlink("CLAUDE.md", root.join("AGENTS.md")).unwrap();
    assert!(
        run("init", root, &json!({"skip-openspec":true}))
            .unwrap_err()
            .contains("--agents CLAUDE.md")
    );
    run(
        "init",
        root,
        &json!({"skip-openspec":true,"agents":"CLAUDE.md"}),
    )
    .unwrap();
    assert_eq!(run("doctor", root, &json!({})).unwrap().1, 0);
    assert_eq!(
        fs::read_link(root.join("AGENTS.md")).unwrap(),
        PathBuf::from("CLAUDE.md")
    );
}
#[test]
fn renewed_acceptance_preserves_evidence_and_flags_changed_prose() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let delta = root.join("openspec/changes/send/specs/x/spec.md");
    let p = save(root, RULE).unwrap();
    accept(root, &p).unwrap();
    let content = fs::read_to_string(&delta).unwrap() + "\n- Verify: test x/send\n";
    fs::write(&delta, &content).unwrap();
    write(
        root,
        "openspec/specs/x/spec.md",
        "### Requirement: Other\nMUST stay.",
    );
    let inspect = || design::run(root, &json!({"area":"x","change":"send"})).unwrap();
    let stale = inspect();
    assert_eq!(stale["previousDecision"], "approved");
    assert_eq!(accept(root, &stale).unwrap()["stage"], "accepted");
    assert_eq!(fs::read_to_string(&delta).unwrap(), content);
    fs::write(&delta, content.replace("reply", "fail")).unwrap();
    assert_eq!(inspect()["stage"], "active");
}
fn tool_bin(root: &Path, names: &[&str]) {
    for name in names {
        executable(
            root,
            &format!(".specify/tools/bin/{name}"),
            "#!/bin/sh\necho 1.0\n",
        );
    }
}
#[test]
fn verification_tool_setup() {
    crate::install::SEARCH_PATH.with(|p| *p.borrow_mut() = Some("/nonexistent".into()));
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(root, "src/lib.rs", "pub fn run() {}");
    write(
        root,
        "openspec/specs/counter/spec.md",
        "# counter\n\n## Requirements\n\n### Requirement: Bounded\n\nThe counter SHALL stay bounded.\n\n- Formal: quint formal/Counter.qnt bounded\n\n#### Scenario: Step\n\n- **WHEN** it steps\n- **THEN** it stays bounded\n",
    );
    let (v, code) = run("init", root, &json!({"skip-openspec":true})).unwrap();
    assert_eq!(code, 0, "{v}");
    let script = root.join("formal/install-tools.sh");
    assert_ne!(
        fs::metadata(&script).unwrap().permissions().mode() & 0o100,
        0
    );
    let tools = &v["toolchain"];
    assert_eq!(tools["missing"], json!(["ael", "quint"]), "{tools}");
    assert_eq!(tools["install"], "bash formal/install-tools.sh ael quint");
    assert!(s(&v["next"]).contains("keep every requirement"));
    // Without CI the missing tools are not installed anywhere, so doctor fails.
    let (report, code) = run("doctor", root, &json!({})).unwrap();
    assert_eq!(code, 1, "{report}");
    assert!(s(&report["next"]).contains("upgrade --ci"));
    // CI that runs the reusable workflow installs the same tools.
    write(
        root,
        ".github/workflows/own.yml",
        &format!(
            "jobs:\n  formal:\n    uses: gm2211/specify/.github/workflows/formal.yml@v{}\n",
            env!("CARGO_PKG_VERSION")
        ),
    );
    let (report, code) = run("doctor", root, &json!({})).unwrap();
    assert_eq!(code, 0, "{report}");
    assert_eq!(report["toolchain"]["ci"], true);
    assert!(report["toolchain"]["uncovered"].is_null());
    // Tools from the installer's folder count as installed.
    tool_bin(root, &["ael", "quint"]);
    let (report, _) = run("doctor", root, &json!({})).unwrap();
    assert_eq!(report["toolchain"]["missing"], json!([]), "{report}");
    assert!(report["toolchain"]["next"].is_null());
    // The installer finds the same tools and installs nothing when they are present.
    let shell = |args: &[&str]| {
        Command::new("bash")
            .arg(&script)
            .args(args)
            .env("PATH", "/usr/bin:/bin")
            .output()
            .unwrap()
    };
    let out = shell(&["--check"]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "Installed: ael quint\n"
    );
    fs::remove_file(root.join(".specify/tools/bin/ael")).unwrap();
    let out = shell(&["--check"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("Missing: ael."));
    assert_eq!(shell(&["brew"]).status.code(), Some(2));
}
#[test]
fn tool_installer_rejects_tampered_downloads() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    run("init", root, &json!({"skip-openspec":true,"tools":"none"})).unwrap();
    // A download whose checksum differs from the pin is refused and nothing is linked.
    executable(
        root,
        "fake/curl",
        "#!/bin/sh\nwhile [ $# -gt 1 ]; do if [ \"$1\" = --output ]; then echo tampered > \"$2\"; fi; shift; done\n",
    );
    let out = Command::new("bash")
        .arg(root.join("formal/install-tools.sh"))
        .arg("ael")
        .env(
            "PATH",
            format!("{}:/usr/bin:/bin", root.join("fake").display()),
        )
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("Checksum mismatch"),
        "{out:?}"
    );
    assert!(!root.join(".specify/tools/bin/ael").exists());
}
#[test]
fn tool_installer_reports_broken_wrappers() {
    crate::install::SEARCH_PATH.with(|p| *p.borrow_mut() = Some("/nonexistent".into()));
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "openspec/specs/a/spec.md",
        "### Requirement: Bounded\n\nIt SHALL hold.\n\n- Formal: quint formal/a.qnt safe\n",
    );
    run("init", root, &json!({"skip-openspec":true,"tools":"none"})).unwrap();
    let wrapper = root.join(".specify/tools/bin/quint");
    let wrap = |target: &Path| {
        let text = format!("#!/bin/sh\nexec \"{}\" \"$@\"\n", target.display());
        executable(root, ".specify/tools/bin/quint", &text)
    };
    // A working quint on PATH does not hide the broken wrapper, which the CLI would find first.
    executable(root, "fake/quint", "#!/bin/sh\necho 0\n");
    executable(root, "fake/npm", "#!/bin/sh\nexit 1\n");
    executable(
        root,
        "fake/curl",
        "#!/bin/sh\nwhile [ $# -gt 1 ]; do if [ \"$1\" = --output ]; then : > \"$2\"; fi; shift; done\n",
    );
    let shell = |args: &[&str]| {
        let out = Command::new("bash")
            .arg(root.join("formal/install-tools.sh"))
            .args(args)
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", root.join("fake").display()),
            )
            .output()
            .unwrap();
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).into_owned()
                + &String::from_utf8_lossy(&out.stderr),
        )
    };
    let installed = || {
        let (v, _) = run("doctor", root, &json!({})).unwrap();
        arr(&v["toolchain"]["tools"])
            .iter()
            .find(|t| t["tool"] == "quint")
            .unwrap()["installed"]
            .clone()
    };
    wrap(&root.join("gone/quint"));
    let (ok, text) = shell(&["--check", "quint"]);
    assert!(!ok);
    assert!(text.contains("Broken: quint."), "{text}");
    assert!(
        text.contains("Run bash formal/install-tools.sh quint"),
        "{text}"
    );
    assert_eq!(installed(), false);
    wrap(&root.join("fake/quint"));
    assert!(shell(&["--check", "quint"]).0);
    assert_eq!(installed(), true);
    // An install that fails halfway leaves no wrapper, not one that points at nothing.
    fs::remove_file(root.join("fake/quint")).unwrap();
    let script = root.join("formal/install-tools.sh");
    let empty =
        "z4PhNX7vuL3xVChQ1m2AB9Yg5AULVxXcg/SpIdNs6c5H0NE8XYXysP+DGNKHfuwvY7kxvUdBeoGlODJ6+SfaPg==";
    let text = Regex::new(r"(?m)^quint_integrity=.*$")
        .unwrap()
        .replace(
            &fs::read_to_string(&script).unwrap(),
            format!("quint_integrity=sha512-{empty}").as_str(),
        )
        .into_owned();
    fs::write(&script, text).unwrap();
    let (ok, text) = shell(&["quint"]);
    assert!(!ok && text.contains("Not installed: quint"), "{text}");
    assert!(!wrapper.exists());
}
#[test]
fn tool_installer_matches_ci_pins() {
    let script = include_str!("install-tools.sh.in");
    let workflow = include_str!("../../.github/workflows/formal.yml");
    let lemmascript = include_str!("../../scripts/install-lemmascript.sh");
    let pin = |name: &str| {
        let re = Regex::new(&format!(r"(?m)^      {name}:\n(?:        description:.*\n(?:          .*\n)*)?        type: string\n        default: (\S+)")).unwrap();
        re.captures(workflow).unwrap_or_else(|| panic!("{name}"))[1].to_owned()
    };
    for input in [
        "quint-version",
        "quint-integrity",
        "lean-version",
        "lean-sha256",
        "ael-version",
        "ael-sha256",
        "verus-version",
        "verus-sha256",
        "verus-rust-toolchain",
    ] {
        assert!(
            script.contains(&pin(input)),
            "{input} differs from formal.yml"
        );
    }
    for line in ["lemmascript_version=", "dafny_version=", "dafny_sha256="] {
        let value = lemmascript
            .lines()
            .find_map(|l| l.strip_prefix(line))
            .unwrap();
        assert!(
            script.contains(value),
            "{line} differs from install-lemmascript.sh"
        );
    }
}
#[test]
fn github_projects_get_ci() {
    let git = |root: &Path, args: &[&str]| {
        assert!(
            Command::new("git")
                .current_dir(root)
                .args(args)
                .status()
                .unwrap()
                .success()
        )
    };
    let dir = tempdir().unwrap();
    let root = dir.path();
    git(root, &["init", "-q"]);
    git(
        root,
        &[
            "remote",
            "add",
            "origin",
            "https://github.com/example/app.git",
        ],
    );
    let (v, _) = run("init", root, &json!({"skip-openspec":true})).unwrap();
    assert!(root.join(".github/workflows/specify.yml").is_file(), "{v}");
    assert_eq!(v["toolchain"]["ci"], true);
    let other = tempdir().unwrap();
    git(other.path(), &["init", "-q"]);
    git(
        other.path(),
        &[
            "remote",
            "add",
            "origin",
            "https://github.com/example/app.git",
        ],
    );
    run(
        "init",
        other.path(),
        &json!({"skip-openspec":true,"no-ci":true}),
    )
    .unwrap();
    assert!(!other.path().join(".github/workflows/specify.yml").exists());
    // Later runs keep the recorded choice.
    run("upgrade", other.path(), &json!({})).unwrap();
    assert!(!other.path().join(".github/workflows/specify.yml").exists());
}

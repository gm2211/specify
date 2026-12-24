use super::*;
use std::process::Command;

fn commit(root: &Path) {
    for args in [
        vec!["init", "-q"],
        vec!["add", "."],
        vec![
            "-c",
            "user.name=Tester",
            "-c",
            "user.email=test@example.org",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-qm",
            "base",
        ],
    ] {
        assert!(
            Command::new("git")
                .current_dir(root)
                .args(args)
                .status()
                .unwrap()
                .success()
        );
    }
}
fn put(root: &Path, file: &str, body: &str) {
    let path = root.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
}
const DOC: &str = "### Requirement: Dispatch\nJobs SHALL run once.\n- Implementation: job.rs\n- Verify: test runs_once\n#### Scenario: Retry\n- **WHEN** retried\n- **THEN** reuse the result\n\n### Requirement: Display\nShow a summary.\n- Verify: test display\n#### Scenario: Output\n- **WHEN** asked\n- **THEN** show status\n";
#[test]
fn reconcile_changes() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let spec = "openspec/specs/jobs/spec.md";
    put(root, spec, DOC);
    put(
        root,
        "formal/specify.json",
        r#"{"changeReview":true,"testReports":["tests.tap"]}"#,
    );
    put(root, "job.rs", "fn dispatch() {}\n");
    commit(root);
    put(root, "job.rs", "fn dispatch() { retry(); }\n");
    put(root, spec, &DOC.replace("summary", "counter"));
    let opts = json!({"base":"HEAD"});
    let (mut record, _) = review(root, &json!({"base":"HEAD","template":true})).unwrap();
    assert_eq!(record["rows"][0]["state"], "unchanged");
    assert_eq!(review(root, &opts).unwrap().1, 1);
    record["rows"][1]["decision"] = json!("changed");
    record["rows"][1]["reason"] = json!("Counter replaces summary display");
    record["rows"][1]["test"] = json!("display");
    record["rows"][1]["staticRule"] =
        json!({"rule":"none","reason":"Display text needs a rendering test"});
    let check = |record: &V| {
        put(root, "formal/review.json", &record.to_string());
        review(root, &opts).unwrap().1
    };
    record["rows"][0]["decision"] = json!("changed");
    record["rows"][0]["reason"] = json!("Retries reuse the existing job");
    record["rows"][0]["test"] = json!("runs_once");
    put(
        root,
        "tests.tap",
        "TAP version 13\n1..2\nok 1 - runs_once\nok 2 - display\n",
    );
    assert_eq!(check(&record), 1, "unrelated spec edit");
    record["rows"][0]["decision"] = json!("fix");
    assert_eq!(check(&record), 0);
    let cfg = crate::common::config(root).unwrap();
    assert!(enforce(root, "HEAD", &cfg, &opts).unwrap().is_empty());
    assert!(!enforce(root, "HEAD", &json!({}), &opts).unwrap().is_empty());
    put(
        root,
        "tests.tap",
        "TAP version 13\n1..1\nnot ok 1 - runs_once\n",
    );
    assert_eq!(check(&record), 1);
    put(
        root,
        "tests.tap",
        "TAP version 13\n1..2\nok 1 - runs_once\nok 2 - display\n",
    );
    put(root, "job.rs", "fn dispatch() { retry_twice(); }\n");
    assert_eq!(check(&record), 1, "stale decision");
    put(
        root,
        spec,
        &DOC.replace("once", "twice")
            .replace("runs_twice", "runs_once"),
    );
    let (fresh, _) = review(root, &json!({"base":"HEAD","template":true})).unwrap();
    record["rows"].as_array_mut().unwrap().truncate(1);
    record["digest"] = fresh["digest"].clone();
    record["rows"][0]["decision"] = json!("changed");
    record["rows"][0]["staticRule"] = json!({"rule":"none","reason":"Run counts depend on state"});
    assert_eq!(check(&record), 0);
    put(root, "extra.swift", "Button(\"Cancel\") {}");
    let (result, exit) = review(root, &opts).unwrap();
    assert_eq!(exit, 1);
    assert_eq!(result["changes"][0]["signals"][0]["symbol"], "Cancel");
    assert_eq!(result["rows"][0]["state"], "unmapped");
}

#[test]
fn history_and_context() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    put(root, "app.spec/spec.yaml", "areas: [areas/jobs.yaml]");
    put(
        root,
        "app.spec/areas/jobs.yaml",
        "behaviors:\n  - id: dispatch\n    description: Retry only if idle.",
    );
    commit(root);
    let opts = json!({"spec":"app.spec","last":"1"});
    let report = history::audit(root, &opts).unwrap();
    assert_eq!(report["totals"]["specEdited"], 1);
    let plan = start(root, &opts, "Retry dispatch").unwrap();
    assert_eq!(plan["candidates"][0]["id"], "dispatch");
    assert_eq!(plan["constraintsToCheck"][0], "dispatch");
    assert!(
        start(root, &opts, "unknown").unwrap()["candidates"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    put(root, "job.go", "func Run() {}\n");
    let (mut record, _) = review(
        root,
        &json!({"spec":"app.spec","base":"HEAD","template":true}),
    )
    .unwrap();
    let row = &mut record["rows"][0];
    row["requirement"] = json!("dispatch");
    row["decision"] = json!("fix");
    row["reason"] = json!("Retry respects idle state");
    row["test"] = json!("TestIdle");
    put(root, "formal/review.json", &record.to_string());
    put(
        root,
        "report.tap",
        "TAP version 13\n1..1\nok 1 - TestIdle\n",
    );
    assert_eq!(
        review(
            root,
            &json!({"spec":"app.spec","base":"HEAD","test-report":"report.tap"})
        )
        .unwrap()
        .1,
        0
    );
}

#[test]
fn advisory_review_cannot_clear_a_missing_decision() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    put(root, "openspec/specs/jobs/spec.md", DOC);
    put(root, "job.rs", "fn run() {}\n");
    commit(root);
    put(root, "job.rs", "fn run() { dispatch(); }\n");
    let reviewer = root.join("adapter");
    let opts = json!({"base":"HEAD","reviewer":reviewer});
    let adapter = |line: u32| {
        put(
            root,
            "adapter",
            &format!(
                r#"#!/bin/sh
grep -q 'dispatch();' "$1" || exit 1
grep -q 'pending' "$1" && exit 1
echo '[{{"path":"job.rs","line":{line},"finding":"Check retry handling"}}]'
"#
            ),
        );
        fs::set_permissions(&reviewer, fs::Permissions::from_mode(0o700)).unwrap();
    };
    adapter(1);
    let (report, code) = review(root, &opts).unwrap();
    assert_eq!(code, 1);
    assert_eq!(report["advisory"][0]["line"], 1);
    adapter(9);
    assert!(review(root, &opts).is_err());
}

fn git_run(root: &Path, args: &[&str]) {
    let identity = [
        "-c",
        "user.name=Tester",
        "-c",
        "user.email=test@example.org",
    ];
    assert!(
        Command::new("git")
            .current_dir(root)
            .args(identity)
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .status()
            .unwrap()
            .success()
    );
}
fn digest(root: &Path) -> V {
    review(root, &json!({"base":"HEAD","template":true}))
        .unwrap()
        .0["digest"]
        .take()
}

#[test]
fn unrelated_merges_keep_a_review_fresh() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let spec = "openspec/specs/jobs/spec.md";
    put(root, spec, DOC);
    put(root, "job.rs", "fn dispatch() {}\n");
    put(root, "other.rs", "fn other() {}\n");
    commit(root);
    put(root, "job.rs", "fn dispatch() { retry(); }\n");
    let reviewed = digest(root);

    // The target gains an unrelated file edit and a requirement above the reviewed one.
    put(root, "other.rs", "fn other() { log(); }\n");
    let audit = "### Requirement: Audit\nRecord each run.\n- Verify: test audit\n#### Scenario: Run\n- **WHEN** run\n- **THEN** record it\n\n";
    put(
        root,
        spec,
        &format!("{audit}{}", DOC.replace("summary", "counter")),
    );
    git_run(
        root,
        &["commit", "-qm", "unrelated", "--", "other.rs", spec],
    );
    assert_eq!(digest(root), reviewed, "unrelated merge");

    // The target changes the reviewed file, so the reviewed patch no longer exists.
    put(root, "job.rs", "fn dispatch() { log(); }\n");
    git_run(root, &["commit", "-qm", "related", "--", "job.rs"]);
    put(root, "job.rs", "fn dispatch() { retry(); }\n");
    assert_ne!(digest(root), reviewed, "target edit to a reviewed file");
    let moved = digest(root);

    // The target rewrites the contract the reviewed file answers to.
    let text = fs::read_to_string(root.join(spec)).unwrap();
    put(root, spec, &text.replace("run once", "run at most once"));
    git_run(root, &["commit", "-qm", "contract", "--", spec]);
    assert_ne!(digest(root), moved, "target edit to a reviewed contract");
}

#[test]
fn reviewer_authors_a_record_outside_the_tree() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let root = dir.path();
    put(root, "openspec/specs/jobs/spec.md", DOC);
    put(
        root,
        "formal/specify.json",
        r#"{"changeReview":true,"testReports":["tests.tap"]}"#,
    );
    put(root, "job.rs", "fn run() {}\n");
    commit(root);
    put(root, "job.rs", "fn run() { dispatch(); }\n");
    put(
        root,
        "tests.tap",
        "TAP version 13\n1..1\nok 1 - runs_once\n",
    );
    let (blank, _) = review(root, &json!({"base":"HEAD","template":true})).unwrap();
    let id = blank["rows"][0]["requirement"].as_str().unwrap().to_owned();
    let reviewer = outside.path().join("adapter");
    let adapter = |decision: &str| {
        fs::write(
            &reviewer,
            format!(
                r#"#!/bin/sh
grep -q '"rows"' "$1" || exit 1
grep -q 'pending' "$1" && exit 1
echo '{{"rows":[{{"path":"job.rs","requirement":"{id}","decision":"{decision}","reason":"Run still dispatches once","test":"runs_once"}}],"findings":[{{"path":"job.rs","line":1,"finding":"Check retries"}}]}}'
"#
            ),
        )
        .unwrap();
        fs::set_permissions(&reviewer, fs::Permissions::from_mode(0o700)).unwrap();
    };
    let record = outside.path().join("review.json");
    let opts =
        |file: &Path| json!({"base":"HEAD","reviewer":reviewer,"decide":true,"decisions":file});

    // A claim the spec does not support is rejected and leaves no record.
    adapter("changed");
    let (report, code) = review(root, &opts(&record)).unwrap();
    assert_eq!(code, 1);
    assert_eq!(report["decisions"][0]["decision"], "changed");
    assert!(!record.exists());

    adapter("fix");
    let (report, code) = review(root, &opts(&record)).unwrap();
    assert_eq!(code, 0, "{report}");
    assert_eq!(report["advisory"][0]["finding"], "Check retries");
    let saved: V = serde_json::from_str(&fs::read_to_string(&record).unwrap()).unwrap();
    assert_eq!(saved["source"], "reviewer");
    assert_eq!(saved["digest"], blank["digest"]);
    assert!(!root.join("formal/review.json").exists());

    // The gate accepts the caller's record and still requires one by default.
    let cfg = crate::common::config(root).unwrap();
    let gate = |o: V| enforce(root, "HEAD", &cfg, &o).unwrap();
    assert!(gate(json!({"base":"HEAD","decisions":record})).is_empty());
    assert!(!gate(json!({"base":"HEAD"})).is_empty());
    put(root, "job.rs", "fn run() { dispatch_twice(); }\n");
    assert!(
        !gate(json!({"base":"HEAD","decisions":record})).is_empty(),
        "stale"
    );

    assert!(
        review(
            root,
            &json!({"base":"HEAD","reviewer":reviewer,"decide":true})
        )
        .is_err()
    );
    assert!(
        review(
            root,
            &json!({"base":"HEAD","decide":true,"decisions":record})
        )
        .is_err()
    );
    let escape =
        json!({"base":"HEAD","reviewer":reviewer,"decide":true,"decisions":"../review.json"});
    assert!(review(root, &escape).is_err());
}

#[test]
fn a_folder_keeps_one_record_per_change() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let root = dir.path();
    put(root, "openspec/specs/jobs/spec.md", DOC);
    put(
        root,
        "formal/specify.json",
        r#"{"changeReview":true,"reviewRecords":"openspec/reviews","testReports":["tests.tap"]}"#,
    );
    put(root, "job.rs", "fn run() {}\n");
    // Earlier changes left their records and a note behind.
    put(
        root,
        "openspec/reviews/2026-01-01-earlier.json",
        r#"{"digest":"old","rows":[]}"#,
    );
    put(
        root,
        "openspec/reviews/README.md",
        "One record per change.\n",
    );
    commit(root);
    put(root, "job.rs", "fn run() { dispatch(); }\n");
    put(
        root,
        "tests.tap",
        "TAP version 13\n1..1\nok 1 - runs_once\n",
    );
    let cfg = crate::common::config(root).unwrap();
    let gate = || enforce(root, "HEAD", &cfg, &json!({"base":"HEAD"})).unwrap();
    assert!(!gate().is_empty(), "no record for this change yet");

    // A hand-named record is found by its digest.
    let (mut record, _) = review(root, &json!({"base":"HEAD","template":true})).unwrap();
    assert_eq!(record["rows"].as_array().unwrap().len(), 1, "{record}");
    let id = record["rows"][0]["requirement"]
        .as_str()
        .unwrap()
        .to_owned();
    record["rows"][0]["decision"] = json!("fix");
    record["rows"][0]["reason"] = json!("Run still dispatches once");
    record["rows"][0]["test"] = json!("runs_once");
    let named = "openspec/reviews/2026-12-24-dispatch.json";
    put(root, named, &record.to_string());
    assert!(gate().is_empty(), "{:?}", gate());

    // The next change needs its own record. The earlier ones stay as history.
    put(root, "job.rs", "fn run() { dispatch_twice(); }\n");
    assert!(!gate().is_empty(), "stale");
    let reviewer = outside.path().join("adapter");
    fs::write(
        &reviewer,
        format!(
            r#"#!/bin/sh
echo '{{"rows":[{{"path":"job.rs","requirement":"{id}","decision":"fix","reason":"Run dispatches once more","test":"runs_once"}}]}}'
"#
        ),
    )
    .unwrap();
    fs::set_permissions(&reviewer, fs::Permissions::from_mode(0o700)).unwrap();
    let (report, code) = review(
        root,
        &json!({"base":"HEAD","reviewer":reviewer,"decide":true}),
    )
    .unwrap();
    assert_eq!(code, 0, "{report}");
    let digest = report["digest"].as_str().unwrap();
    assert!(
        root.join(format!("openspec/reviews/{}.json", &digest[..16]))
            .is_file()
    );
    assert!(root.join(named).is_file());
    assert!(gate().is_empty(), "{:?}", gate());

    put(
        root,
        "formal/specify.json",
        r#"{"reviewRecords":"../reviews"}"#,
    );
    assert!(crate::common::config(root).is_err());
}

#[test]
fn static_rule_choice() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let spec = "openspec/specs/jobs/spec.md";
    put(root, spec, DOC);
    put(
        root,
        "formal/specify.json",
        r#"{"changeReview":true,"testReports":["tests.tap"]}"#,
    );
    put(root, "job.rs", "fn dispatch() {}\n");
    commit(root);
    put(root, "job.rs", "fn dispatch() { retry(); }\n");
    put(root, spec, &DOC.replace("run once", "run once per key"));
    put(
        root,
        "tests.tap",
        "TAP version 13\n1..1\nok 1 - runs_once\n",
    );
    let opts = json!({"base":"HEAD"});
    let (mut record, _) = review(root, &json!({"base":"HEAD","template":true})).unwrap();
    // The template asks for the choice on the changed contract.
    assert_eq!(
        record["rows"][0]["staticRule"],
        json!({"rule":"","reason":""})
    );
    record["rows"][0]["decision"] = json!("changed");
    record["rows"][0]["reason"] = json!("Dispatch now runs once per key");
    record["rows"][0]["test"] = json!("runs_once");
    let check = |record: &V| {
        put(root, "formal/review.json", &record.to_string());
        review(root, &opts).unwrap()
    };
    let (result, exit) = check(&record);
    assert_eq!(exit, 1);
    assert!(result.to_string().contains("Record staticRule"), "{result}");
    record["rows"][0]["staticRule"] =
        json!({"rule":"lint/once.yml","reason":"ast-grep bans direct run calls"});
    let (result, exit) = check(&record);
    assert_eq!(exit, 1);
    assert!(
        result
            .to_string()
            .contains("Name an existing lint rule file"),
        "{result}"
    );
    put(root, "lint/once.yml", "id: once\n");
    assert_eq!(check(&record).1, 0);
    // An agent may decide a linter is not a good fit, and the reason is recorded.
    let none = json!({"rule":"none","reason":"Once per key depends on runtime state"});
    record["rows"][0]["staticRule"] = none.clone();
    let (result, exit) = check(&record);
    assert_eq!(exit, 0);
    assert_eq!(result["rows"][0]["staticRule"], none);
    record["rows"][0]["staticRule"] = json!({"rule":"none","reason":"no"});
    assert_eq!(check(&record).1, 1);
}

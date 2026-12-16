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

use serde_json::{Value, json};
use std::{fs, os::unix::fs::PermissionsExt, path::Path, process::Command};

fn project(links: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let specs = dir.path().join("openspec/specs/fixture");
    fs::create_dir_all(&specs).unwrap();
    fs::write(
        specs.join("spec.md"),
        format!("### Requirement: Safety\n{links}\n"),
    )
    .unwrap();
    dir
}

fn tool(root: &Path, body: &str) {
    let path = root.join("tool");
    fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
}

fn run(root: &Path, args: &[&str], code: i32) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_specify"))
        .current_dir(root)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(code), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn missing_quint_is_unavailable() {
    let dir = project("- Formal: quint Model.qnt safe mode=simulate max-steps=3 samples=1 seed=1");
    let root = dir.path();
    fs::write(root.join("Model.qnt"), "module Model {}").unwrap();
    let report = run(root, &["formal", "check", "--quint-bin", "./missing"], 1);
    assert_eq!(report["results"][0]["outcome"]["status"], "unavailable");
}

#[test]
fn evidence_scope_matches_the_selected_links() {
    let dir = project(
        "- Formal: quint Model.qnt safe mode=simulate max-steps=3 samples=1 seed=1\n- Formal: verus lib.rs\n- Verify: test behavior",
    );
    let root = dir.path();
    fs::write(root.join("Model.qnt"), "module Model {}").unwrap();
    fs::write(root.join("lib.rs"), "pub fn checked() {}").unwrap();
    fs::write(root.join("tests.tap"), "ok 1 - behavior\n").unwrap();
    tool(root, "echo '[ok] No violation found'");
    let model = run(
        root,
        &[
            "formal",
            "check",
            "--tool",
            "quint",
            "--quint-bin",
            "./tool",
        ],
        0,
    );
    assert_eq!(model["scope"], "formal-models-only");
    let certificate = json!({"verification-results":{"is-verifying-entire-crate":true,"encountered-vir-error":false,"encountered-error":false,"verified":1,"errors":0,"success":true}});
    tool(root, &format!("echo '{certificate}'"));
    let proof = run(
        root,
        &[
            "formal",
            "check",
            "--tool",
            "verus",
            "--verus-bin",
            "./tool",
        ],
        0,
    );
    assert_eq!(proof["scope"], "linked-checks-only");
    fs::write(
        root.join("openspec/specs/fixture/spec.md"),
        "### Requirement: Safety
- Formal: none (fixture)
- Verify: test behavior
",
    )
    .unwrap();
    let report = run(root, &["gate", "--test-report", "tests.tap"], 0);
    assert_eq!(report["scope"], "test-reports-only");
}

#[test]
fn verus_rejects_an_empty_verification() {
    let dir = project("- Formal: verus lib.rs");
    let root = dir.path();
    fs::write(root.join("lib.rs"), "pub fn unchecked() {}").unwrap();
    let certificate = json!({"verification-results":{"is-verifying-entire-crate":true,"encountered-vir-error":false,"encountered-error":false,"verified":0,"errors":0,"success":true}});
    tool(root, &format!("echo '{certificate}'"));
    let report = run(root, &["formal", "check", "--verus-bin", "./tool"], 1);
    assert_eq!(report["results"][0]["outcome"]["status"], "error");
}

#[test]
fn lemmascript_requires_dafny() {
    let dir = project("- Formal: lemmascript lib.ts");
    let root = dir.path();
    fs::write(
        root.join("lib.ts"),
        r"//@ ensures \result === value
export function check(value: boolean): boolean { return value; }
",
    )
    .unwrap();
    tool(
        root,
        r#"case "$1" in
info)
    printf '{"schema":1,"file":"%s","options":{"unread-annotations":"error"},"classes":[],"functions":[{"ensures":["result"]}],"externs":[],"dafny":{"axioms":[],"unprobedAxioms":[]}}\n' "$5" ;;
check)
    printf 'ERROR: `dafny` not found on PATH\n' >&2
    exit 1 ;;
*) exit 2 ;;
esac"#,
    );
    let report = run(root, &["formal", "check", "--lemmascript-bin", "./tool"], 1);
    assert_eq!(report["results"][0]["outcome"]["status"], "unavailable");
}

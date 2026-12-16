use serde_json::{Value, json};
use std::{fs, os::unix::fs::PermissionsExt, path::Path, process::Command};

fn git(root: &Path, args: &[&str]) {
    let status = Command::new("git")
        .current_dir(root)
        .args(args)
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?} failed: {status}");
}

fn cli(root: &Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_specify"))
        .current_dir(root)
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn verus_process_exit() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("openspec/specs/fixture")).unwrap();
    fs::write(
        root.join("openspec/specs/fixture/spec.md"),
        "### Requirement: Verdict\n- Formal: verus lib.rs\n",
    )
    .unwrap();
    fs::write(root.join("lib.rs"), "pub fn id(x: bool) -> bool { x }\n").unwrap();
    for (status, exit) in [("holds", 0), ("fails", 1), ("unavailable", 1)] {
        let bin = root.join(status);
        if status != "unavailable" {
            let data = json!({"verification-results":{"is-verifying-entire-crate":true,"encountered-vir-error":false,"encountered-error":exit!=0,"verified":1-exit,"errors":exit,"success":exit==0}});
            fs::write(&bin, format!("#!/bin/sh\necho '{data}'\nexit {exit}\n")).unwrap();
            fs::set_permissions(&bin, fs::Permissions::from_mode(0o700)).unwrap();
        }
        let result = Command::new(env!("CARGO_BIN_EXE_specify"))
            .current_dir(root)
            .args(["formal", "check", "--verus-bin"])
            .arg(bin)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(exit), "{result:?}");
        let report: Value = serde_json::from_slice(&result.stdout).unwrap();
        assert_eq!(report["valid"], exit == 0);
        assert_eq!(
            report["results"][0]["outcome"]["status"], status,
            "{report}"
        );
        assert_eq!(report["results"][0]["ok"], exit == 0);
    }
}

#[test]
fn real_lemmascript() {
    if std::env::var("SPECIFY_REAL_LEMMASCRIPT").as_deref() != Ok("1") {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("openspec/specs/fixture")).unwrap();
    fs::write(
        root.join("openspec/specs/fixture/spec.md"),
        "### Requirement: Identity\n- Formal: lemmascript input.ts\n",
    )
    .unwrap();
    let identity = r"//@ ensures \result === value
export function check(value: boolean): boolean { return value; }
";
    for (source, status) in [
        (identity.to_string(), "holds"),
        (identity.replace("return value", "return !value"), "fails"),
        (identity.lines().nth(1).unwrap().into(), "error"),
        (format!("//@ verify\n{identity}"), "error"),
        (format!("{identity}export class X {{}}"), "error"),
        (format!("{identity}export cl\\u0061ss X {{}}"), "error"),
    ] {
        fs::write(root.join("input.ts"), &source).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_specify"))
            .current_dir(root)
            .args(["formal", "check"])
            .output()
            .unwrap();
        let report: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(
            report["results"][0]["outcome"]["status"], status,
            "{source}: {report}"
        );
    }
}

#[test]
fn known_gaps() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("formal")).unwrap();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::create_dir_all(root.join("openspec/specs")).unwrap();
    fs::write(
        root.join("formal/specify.json"),
        r##"{
  "schemaVersion": 1,
  "policy": "strict",
  "testReports": [],
  "knownGaps": [{"issue":"#202","summary":"Missing evidence","paths":["src/checks.rs"]}]
}"##,
    )
    .unwrap();
    fs::write(root.join("src/checks.rs"), "fn checks() {}\n").unwrap();

    for args in [
        &["status", "--format", "text"] as &[&str],
        &["impact", "--file", "src/checks.rs", "--format", "text"] as &[&str],
    ] {
        let output = cli(root, args);
        assert!(output.status.success(), "{args:?}: {output:?}");
        let text = String::from_utf8_lossy(&output.stdout);
        assert!(text.contains("#202"), "{args:?}: {text}");
        assert!(text.contains("Missing evidence"), "{args:?}: {text}");
        assert!(text.contains("src/checks.rs"), "{args:?}: {text}");
    }

    git(root, &["init", "-q"]);
    git(root, &["add", "."]);
    git(
        root,
        &[
            "-c",
            "user.name=Specify test",
            "-c",
            "user.email=specify-test@example.invalid",
            "-c",
            "commit.gpgSign=false",
            "commit",
            "-qm",
            "fixture",
        ],
    );
    fs::write(root.join("other.txt"), "unrelated").unwrap();
    let unrelated = cli(root, &["gate", "--base", "HEAD"]);
    assert!(unrelated.status.success(), "{unrelated:?}");
    fs::write(root.join("src/checks.rs"), "fn checks() { true; }\n").unwrap();

    let blocked = cli(root, &["gate", "--base", "HEAD", "--policy", "strict"]);
    assert!(!blocked.status.success(), "{blocked:?}");
    let blocked_text = String::from_utf8_lossy(&blocked.stdout);
    assert!(blocked_text.contains("#202"), "{blocked_text}");
    assert!(blocked_text.contains("Missing evidence"), "{blocked_text}");

    fs::create_dir_all(root.join("openspec/changes/defer-checks/specs")).unwrap();
    fs::write(
        root.join("openspec/changes/defer-checks/proposal.md"),
        "Defer: #202 — concrete reason: checks implementation is being migrated.\n",
    )
    .unwrap();
    let deferred = cli(root, &["gate", "--base", "HEAD", "--policy", "strict"]);
    assert!(deferred.status.success(), "{deferred:?}");

    assert!(String::from_utf8_lossy(&deferred.stdout).contains("concrete reason"));
    git(root, &["add", "."]);
    git(
        root,
        &[
            "-c",
            "user.name=Specify test",
            "-c",
            "user.email=specify-test@example.invalid",
            "-c",
            "commit.gpgSign=false",
            "commit",
            "-qm",
            "deferred",
        ],
    );
    fs::write(root.join("src/checks.rs"), "another edit").unwrap();
    let proposal = root.join("openspec/changes/defer-checks/proposal.md");
    fs::write(
        &proposal,
        "New title\nDefer: #202 — concrete reason: checks implementation is being migrated.\n",
    )
    .unwrap();
    assert!(!cli(root, &["gate"]).status.success());
    assert!(cli(root, &["gate", "--policy", "warn"]).status.success());
    fs::write(root.join("formal/specify.json"), r#"{"policy":"strict"}"#).unwrap();
    let removed = cli(root, &["gate"]);
    assert!(!removed.status.success());
    assert!(String::from_utf8_lossy(&removed.stdout).contains("Resolve: #202"));
    fs::write(proposal, "Resolve: #202 — added regression coverage").unwrap();
    assert!(cli(root, &["gate"]).status.success());
}

#![cfg(unix)]

use serde_json::Value;
use std::{fs, path::Path, process::Command, thread};

/// A command that ignores the caller's Git and Specify settings.
fn isolated(program: &str, dir: &Path) -> Command {
    let mut cmd = Command::new(program);
    cmd.current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1");
    for name in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "SPECIFY_GATE_RECORD",
        "SPECIFY_GATE_PUSH_RECORDS",
        "SPECIFY_RECORD_COMMIT",
        "CI",
    ] {
        cmd.env_remove(name);
    }
    cmd
}
fn git(dir: &Path, args: &[&str]) -> String {
    let out = isolated("git", dir).args(args).output().unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}
fn specify(dir: &Path) -> Command {
    isolated(env!("CARGO_BIN_EXE_specify"), dir)
}
/// A passing project under the default policy. `--policy strict` fails it.
fn project(dir: &Path) {
    fs::create_dir_all(dir.join("openspec/specs/sample")).unwrap();
    fs::write(
        dir.join("openspec/specs/sample/spec.md"),
        "### Requirement: Safety\n- Formal: none (fixture)\n- Verify: test behavior\n",
    )
    .unwrap();
    git(dir, &["init", "-q", "-b", "main"]);
    git(dir, &["config", "user.name", "Test"]);
    git(dir, &["config", "user.email", "test@example.com"]);
    git(dir, &["add", "."]);
    git(dir, &["commit", "-qm", "start"]);
}
fn gate(dir: &Path, args: &[&str]) -> (i32, String) {
    let out = specify(dir).arg("gate").args(args).output().unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}
fn parsed(text: &str) -> Vec<Value> {
    text.lines()
        .filter(|l| !l.is_empty())
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}
fn notes(dir: &Path, commit: &str) -> Vec<Value> {
    parsed(&git(dir, &["notes", "--ref=specify-gate", "show", commit]))
}
fn stats(dir: &Path) -> Value {
    let out = specify(dir)
        .args(["gate-stats", "--json"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    serde_json::from_slice(&out.stdout).unwrap()
}

#[test]
fn gate_run_records_are_written() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    project(root);
    assert_eq!(gate(root, &[]).0, 0);
    assert_eq!(gate(root, &["--policy", "strict"]).0, 1);
    assert_eq!(gate(root, &["--base", "no-such-ref"]).0, 10);

    let head = git(root, &["rev-parse", "HEAD"]);
    let records = notes(root, &head);
    assert_eq!(records.len(), 3, "every run on a commit keeps its record");
    let local = parsed(&fs::read_to_string(root.join(".git/specify-gate.jsonl")).unwrap());
    assert_eq!(local, records);
    assert_eq!(records[0]["pass"], true);
    assert_ne!(records[0]["id"], records[1]["id"]);
    assert_eq!(records[0]["commit"], head.as_str());
    assert_eq!(records[0]["branch"], "main");
    assert_eq!(records[0]["policy"], "warn");
    assert_eq!(records[0]["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(records[0]["host"].as_str().unwrap().len(), 12);
    assert!(records[0]["ms"].is_u64());
    assert!(records[0]["failures"].is_null());
    assert_eq!(records[1]["pass"], false);
    let codes: Vec<_> = records[1]["failures"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["code"].as_str().unwrap())
        .collect();
    assert!(codes.contains(&"lock:missing"), "{codes:?}");
    assert!(codes.contains(&"verify:no-report"), "{codes:?}");
    assert_eq!(records[2]["failures"][0]["code"], "error");
    // Codes and ids only: no messages or paths from the project.
    for failure in records[1]["failures"].as_array().unwrap() {
        for key in failure.as_object().unwrap().keys() {
            assert!(matches!(key.as_str(), "code" | "id"), "{failure}");
        }
    }
    let author = git(
        root,
        &["log", "-1", "--format=%ae", "refs/notes/specify-gate"],
    );
    assert_eq!(author, "specify@localhost");
}

#[test]
fn gate_records_opt_out() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    project(root);
    let out = specify(root)
        .arg("gate")
        .env("SPECIFY_GATE_RECORD", "0")
        .output()
        .unwrap();
    assert!(out.status.success());
    fs::create_dir(root.join("formal")).unwrap();
    fs::write(
        root.join("formal/specify.json"),
        r#"{"gate":{"record":false}}"#,
    )
    .unwrap();
    assert_eq!(gate(root, &[]).0, 0);
    assert!(!root.join(".git/specify-gate.jsonl").exists());
    assert!(git(root, &["for-each-ref", "refs/notes"]).is_empty());
    fs::write(root.join("formal/specify.json"), r#"{"gate":{"record":1}}"#).unwrap();
    assert_eq!(gate(root, &[]).0, 10);
}

#[test]
fn gate_recording_never_fails_the_gate() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    project(root);
    // Neither the record file nor the lock can be opened.
    fs::create_dir(root.join(".git/specify-gate.lock")).unwrap();
    let (code, stderr) = gate(root, &["--push-records"]);
    assert_eq!(code, 0);
    assert!(stderr.contains("gate run record not saved"), "{stderr}");
    assert!(stderr.contains("gate run records not pushed"), "{stderr}");
    // Outside Git there is nothing to record and nothing to report.
    let plain = tempfile::tempdir().unwrap();
    project(plain.path());
    fs::remove_dir_all(plain.path().join(".git")).unwrap();
    let (code, stderr) = gate(plain.path(), &[]);
    assert_eq!(code, 0, "{stderr}");
    assert!(!stderr.contains("Warning"), "{stderr}");
}

#[test]
fn gate_records_merge_across_machines() {
    let dir = tempfile::tempdir().unwrap();
    let origin = dir.path().join("origin.git");
    git(
        dir.path(),
        &["init", "-q", "--bare", "-b", "main", "origin.git"],
    );
    let first = dir.path().join("first");
    fs::create_dir(&first).unwrap();
    project(&first);
    git(
        &first,
        &["remote", "add", "origin", origin.to_str().unwrap()],
    );
    git(&first, &["push", "-q", "origin", "main"]);
    git(
        dir.path(),
        &["clone", "-q", origin.to_str().unwrap(), "second"],
    );
    let second = dir.path().join("second");
    let head = git(&first, &["rev-parse", "HEAD"]);

    // Both machines start without the other's records and push at the same time.
    for round in 1..=3 {
        thread::scope(|scope| {
            for machine in [&first, &second] {
                scope.spawn(move || {
                    let (code, stderr) = gate(machine, &["--push-records"]);
                    assert_eq!(code, 0);
                    assert!(!stderr.contains("Warning"), "{stderr}");
                });
            }
        });
        assert_eq!(notes(&origin, &head).len(), round * 2);
    }
    // The config option pushes without the flag.
    fs::create_dir(second.join("formal")).unwrap();
    fs::write(
        second.join("formal/specify.json"),
        r#"{"gate":{"pushRecords":true}}"#,
    )
    .unwrap();
    assert_eq!(gate(&second, &["--policy", "strict"]).0, 1);
    assert_eq!(notes(&origin, &head).len(), 7);

    // A third machine reads everything, and local records are not counted twice.
    git(
        dir.path(),
        &["clone", "-q", origin.to_str().unwrap(), "third"],
    );
    for machine in [&first, &second, &dir.path().join("third")] {
        let v = stats(machine);
        assert_eq!((&v["runs"], &v["passed"]), (&7.into(), &6.into()), "{v}");
    }
    // The documented fetch setting brings the notes in and keeps unpushed ones.
    git(
        &first,
        &[
            "config",
            "--add",
            "remote.origin.fetch",
            "+refs/notes/specify-gate*:refs/notes/remotes/origin/specify-gate*",
        ],
    );
    assert_eq!(gate(&first, &[]).0, 0);
    git(&first, &["fetch", "-q"]);
    assert_eq!(stats(&first)["runs"], 8);
}

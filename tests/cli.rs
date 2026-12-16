use serde_json::{Value, json};
use std::{fs, os::unix::fs::PermissionsExt, process::Command};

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
fn pr_spec_local() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("repo");
    let specs = root.join("openspec/specs/fixture");
    fs::create_dir_all(&specs).unwrap();
    let git = |args: &[&str]| {
        let output = Command::new("git")
            .current_dir(&root)
            .args([
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=test@example.org",
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "{args:?}: {output:?}");
    };
    git(&["init", "-b", "main"]);
    let base = "### Requirement: Shared\nClients SHALL authenticate.\n";
    let write_spec = |name: &str| {
        fs::write(
            specs.join("spec.md"),
            format!("{base}\n### Requirement: {name}\nClients SHALL display {name}.\n"),
        )
        .unwrap();
    };
    fs::write(specs.join("spec.md"), base).unwrap();
    git(&["add", "."]);
    git(&["commit", "-m", "common ancestor"]);
    git(&["branch", "feature"]);
    write_spec("UpstreamOnly");
    git(&["commit", "-am", "unrelated main change"]);
    git(&["switch", "feature"]);
    write_spec("CommittedFeature");
    git(&["commit", "-am", "add feature"]);
    write_spec("LocalDraft");

    let preview = |args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_specify"))
            .current_dir(dir.path())
            .args(["pr-spec", "--root"])
            .arg(&root)
            .args(["--base", "main", "--format", "markdown"])
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    };
    let summary = preview(&[]);
    assert!(summary.contains("CommittedFeature"), "{summary}");
    assert!(!summary.contains("UpstreamOnly"), "{summary}");
    assert!(!summary.contains("LocalDraft"), "{summary}");

    let begin = "<!-- specify:begin:pr-spec -->";
    let end = "<!-- specify:end:pr-spec -->";
    let body = dir.path().join("body.md");
    let original = format!("# Author notes\n\n{begin}\nStale summary\n{end}\n\n- [ ] Review\n");
    fs::write(&body, &original).unwrap();
    let args = ["--body", body.to_str().unwrap()];
    let updated = preview(&args);
    assert_eq!(fs::read_to_string(&body).unwrap(), original);
    assert!(updated.starts_with("# Author notes\n\n"));
    assert!(updated.ends_with("\n\n- [ ] Review\n"));
    assert_eq!(updated.matches(begin).count(), 1);
    assert_eq!(updated.matches(end).count(), 1);
    assert!(!updated.contains("Stale summary"));
    assert!(updated.contains(summary.trim()), "{updated}");
    fs::write(&body, &updated).unwrap();
    assert_eq!(preview(&args), updated);
}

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
fn waiver_evidence() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let spec = root.join("openspec/specs/example/spec.md");
    fs::create_dir_all(spec.parent().unwrap()).unwrap();
    let git = |args: &[&str]| {
        assert!(
            Command::new("git")
                .current_dir(root)
                .args([
                    "-c",
                    "user.email=test@example.invalid",
                    "-c",
                    "user.name=Test",
                    "-c",
                    "commit.gpgSign=false"
                ])
                .args(args)
                .status()
                .unwrap()
                .success()
        );
    };
    git(&["init", "-q"]);
    git(&["commit", "--allow-empty", "-qm", "base"]);
    let cli = |args: &[&str], expected: i32| {
        let out = Command::new(env!("CARGO_BIN_EXE_specify"))
            .current_dir(root)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(expected), "{args:?} {out:?}");
        serde_json::from_slice::<Value>(&out.stdout).unwrap()
    };
    let check = |reason: &str, verify: &str, expected: i32| {
        fs::write(
            &spec,
            format!(
                "### Requirement: Delivery\nDeliver once.\n- Formal: none ({reason})\n{verify}\n"
            ),
        )
        .unwrap();
        cli(&["lock"], 0);
        cli(
            &[
                "gate",
                "--policy",
                "strict",
                "--base",
                "HEAD",
                "--test-report",
                "results.tap",
            ],
            expected,
        )
    };
    for reason in ["covered by unit tests", "checked elsewhere"] {
        let report = check(reason, "", 1);
        assert_eq!(report["findings"][0]["requirementId"], "example/Delivery");
        assert_eq!(report["findings"][0]["rule"], "no-verify");
    }
    let selector = "- Verify: test real_case";
    assert_eq!(
        check("I/O", selector, 1)["verify"][0]["status"],
        "no-report"
    );
    // A waiver the target branch carries needs no approval.
    git(&["add", "openspec", "formal"]);
    git(&["commit", "-qm", "reviewed waiver"]);
    for (tap, exit) in [
        ("ok 1 - real_case", 0),
        ("not ok 1 - real_case", 1),
        ("ok 1 - other", 1),
    ] {
        fs::write(root.join("results.tap"), format!("1..1\n{tap}\n")).unwrap();
        check("I/O", selector, exit);
    }
    let exempt = "- Verify: none (product decision)";
    check("I/O", "- Verify: none ()", 1);
    check("I/O", exempt, 1);
    cli(&["gate", "--policy", "incremental", "--skip-verify"], 1);
    let delta = root.join("openspec/changes/change/specs/example/spec.md");
    fs::create_dir_all(delta.parent().unwrap()).unwrap();
    fs::copy(&spec, &delta).unwrap();
    cli(&["gate", "--policy", "strict", "--skip-verify"], 1);
    fs::remove_file(&delta).unwrap();
    // Simulate a reviewed exception already present on the protected target.
    git(&["add", "."]);
    git(&["commit", "-qm", "reviewed exception"]);
    let report = check("I/O", exempt, 0);
    assert_eq!(report["totals"]["unverified"], 1);
    assert_eq!(report["matrix"][0]["test"], "unverified");
    check("I/O", "- Verify: none (different reason)", 1);
    check("I/O", &format!("{exempt}\n{selector}"), 1);
    check("I/O", exempt, 0);
    fs::write(&delta,format!("## MODIFIED Requirements\n### Requirement: Delivery\nDeliver twice.\n- Formal: none (I/O)\n{exempt}\n")).unwrap();
    cli(&["gate", "--policy", "strict", "--base", "HEAD"], 1);
}

#[test]
fn feedback_issue() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let bin = root.join("bin");
    fs::create_dir(&bin).unwrap();
    let gh_args = root.join("gh-args");
    let gh_body = root.join("gh-body");
    let gh = bin.join("gh");
    fs::write(
        &gh,
        r#"#!/bin/sh
printf '%s\n' "$@" > "$GH_ARGS"
/bin/cat > "$GH_BODY"
if [ "${GH_FAIL:-}" = 1 ]; then
  exit 17
fi
printf '%s\n' 'https://github.com/gm2211/specify/issues/123'
"#,
    )
    .unwrap();
    fs::set_permissions(&gh, fs::Permissions::from_mode(0o700)).unwrap();
    let run = |args: &[&str], fail: bool| {
        Command::new(env!("CARGO_BIN_EXE_specify"))
            .current_dir(root)
            .env("PATH", &bin)
            .env("GH_ARGS", &gh_args)
            .env("GH_BODY", &gh_body)
            .env("GH_FAIL", if fail { "1" } else { "0" })
            .arg("feedback")
            .args(args)
            .output()
            .unwrap()
    };
    let invitation = run(&[], false);
    assert!(invitation.status.success());
    assert!(String::from_utf8_lossy(&invitation.stdout).contains("gm2211/specify"));
    for args in [
        &["--title", "Summary"][..],
        &["--body", "Details"][..],
        &["--title", " ", "--body", "Details"][..],
        &["--title", "Summary", "--body", "\n"][..],
    ] {
        assert!(!run(args, false).status.success(), "{args:?}");
    }
    let title = "Feedback on `guide`";
    let body = "Helpful examples.\nPlease explain $(pwd) and $PATH.";
    let args = ["--title", title, "--body", body];
    let preview = run(&[&args[..], &["--dry-run"]].concat(), false);
    assert!(preview.status.success());
    let data: Value = serde_json::from_slice(&preview.stdout).unwrap();
    assert_eq!(data["title"], title);
    assert_eq!(data["body"], body);
    assert!(!gh_args.exists(), "gh invoked before submission");

    let submitted = run(&args, false);
    assert!(submitted.status.success(), "{submitted:?}");
    let report: Value = serde_json::from_slice(&submitted.stdout).unwrap();
    assert_eq!(
        report["url"],
        "https://github.com/gm2211/specify/issues/123"
    );
    assert_eq!(
        fs::read_to_string(&gh_args).unwrap(),
        format!(
            "issue\ncreate\n--repo\ngithub.com/gm2211/specify\n--title\n{title}\n--body-file\n-\n"
        )
    );
    assert_eq!(fs::read_to_string(&gh_body).unwrap(), body);
    assert!(!run(&args, true).status.success());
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

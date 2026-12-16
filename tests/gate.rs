#![cfg(unix)]

use std::{
    fs,
    io::Write,
    os::unix::fs::PermissionsExt,
    process::{Command, Stdio},
};

#[test]
fn gate_hook_exit_contract() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("openspec/specs/fixture")).unwrap();
    fs::write(
        root.join("openspec/specs/fixture/spec.md"),
        "### Requirement: Safety\n- Formal: quint model.qnt safe mode=simulate samples=1 seed=3 max-steps=4\n- Formal: quint model.qnt safe main=Before mode=simulate samples=1 seed=3 max-steps=4 expect=fails\n- Verify: test behavior\n",
    )
    .unwrap();
    fs::write(root.join("model.qnt"), "module Model {}").unwrap();
    fs::write(root.join("tests.tap"), "ok 1 - behavior\n").unwrap();
    let cmd = || {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_specify"));
        cmd.current_dir(root);
        cmd
    };
    assert!(cmd().arg("lock").output().unwrap().status.success());
    let tool = root.join("quint");
    fs::write(
        &tool,
        "#!/bin/sh\necho '[violation] Found an issue'\nexit 1\n",
    )
    .unwrap();
    fs::set_permissions(&tool, fs::Permissions::from_mode(0o700)).unwrap();
    for (hook, active, bin, expected) in [
        ("stop", false, "quint", 2),
        ("pre-push", false, "quint", 1),
        ("stop", true, "quint", 0),
        ("pre-push", false, "missing", 0),
    ] {
        let mut child = cmd()
            .args([
                "gate",
                "--hook",
                hook,
                "--test-report",
                "tests.tap",
                "--quint-bin",
            ])
            .arg(root.join(bin))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        if hook == "stop" {
            writeln!(
                child.stdin.take().unwrap(),
                "{{\"stop_hook_active\":{active}}}"
            )
            .unwrap();
        }
        let output = child.wait_with_output().unwrap();
        assert_eq!(output.status.code(), Some(expected), "{output:?}");
        assert!(output.stdout.is_empty(), "{output:?}");
        if expected == 0 {
            assert!(output.stderr.is_empty(), "{output:?}");
        } else {
            assert!(
                String::from_utf8_lossy(&output.stderr).contains("fixture/Safety"),
                "{output:?}"
            );
        }
    }
}

//! New and changed `Formal: none` waivers need a listed reviewer's approval.
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

const CONFIG: &str =
    r#"{"policy":"strict","testReports":["results.tap"],"waivers":{"approvers":["Owner"]}}"#;

struct Project {
    dir: tempfile::TempDir,
}
impl Project {
    fn new(config: &str) -> Self {
        let project = Self {
            dir: tempfile::tempdir().unwrap(),
        };
        project.git(&["init", "-q"]);
        project.put("formal/specify.json", config);
        project.put("results.tap", "1..2\nok 1 - first\nok 2 - second\n");
        project
    }
    fn root(&self) -> &Path {
        self.dir.path()
    }
    fn put(&self, file: &str, text: &str) {
        let path = self.root().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    fn git(&self, args: &[&str]) -> String {
        let out = Command::new("git")
            .current_dir(self.root())
            .args([
                "-c",
                "user.email=test@example.invalid",
                "-c",
                "user.name=Test",
                "-c",
                "commit.gpgSign=false",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?} {out:?}");
        String::from_utf8(out.stdout).unwrap().trim().into()
    }
    fn specify(&self, args: &[&str], env: &[(&str, &str)]) -> (i32, String) {
        let out = Command::new(env!("CARGO_BIN_EXE_specify"))
            .current_dir(self.root())
            .args(args)
            .env("SPECIFY_GATE_RECORD", "0")
            .env_remove("SPECIFY_PR_REVIEWS")
            .env_remove("SPECIFY_WAIVERS_SUMMARY")
            .env_remove("GITHUB_EVENT_NAME")
            .envs(env.iter().copied())
            .output()
            .unwrap();
        (
            out.status.code().unwrap(),
            String::from_utf8(out.stdout).unwrap(),
        )
    }
    fn waive(&self, first: &str) {
        self.put(
            "openspec/specs/sample/spec.md",
            &format!("### Requirement: First\n- Formal: none ({first})\n- Verify: test first\n"),
        );
        assert_eq!(self.specify(&["lock"], &[]).0, 0);
    }
    fn commit(&self) -> String {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-qm", "change", "--allow-empty"]);
        self.git(&["rev-parse", "HEAD"])
    }
    /// The exit code and the waiver rows of a gate against `base`.
    fn gate(&self, base: &str, env: &[(&str, &str)], more: &[&str]) -> (i32, Value) {
        let mut args = vec!["gate", "--base", base];
        args.extend(more);
        let (code, out) = self.specify(&args, env);
        (code, serde_json::from_str(&out).unwrap_or(Value::Null))
    }
}
fn reviews(entries: &[(&str, &str, &str)]) -> String {
    json!(
        entries
            .iter()
            .map(|(login, state, commit)| json!({"login":login,"state":state,"commit":commit}))
            .collect::<Vec<_>>()
    )
    .to_string()
}
fn approval(report: &Value) -> (&str, &str) {
    let row = &report["waiverApprovals"][0];
    (
        row["change"].as_str().unwrap_or_default(),
        row["approval"].as_str().unwrap_or_default(),
    )
}

#[test]
fn waiver_approval_by_listed_reviewer() {
    let project = Project::new(CONFIG);
    let base = project.commit();
    project.waive("external I/O");
    let waived = project.commit();

    let (code, report) = project.gate(&base, &[], &[]);
    assert_eq!(code, 1, "{report}");
    assert_eq!(approval(&report), ("new", "needs-approval"));
    assert_eq!(
        report["failureCodes"],
        json!([{"code":"waiver:unapproved","id":"sample/First"}])
    );
    assert!(
        report["failures"][0]
            .as_str()
            .unwrap()
            .contains("Owner must approve")
    );

    // Warn reports it, and hooks never block the push that opens the pull request.
    for more in [["--policy", "warn"], ["--hook", "pre-push"]] {
        assert_eq!(project.gate(&base, &[], &more).0, 0, "{more:?}");
    }

    let pull = |list: &str| {
        project.gate(
            &base,
            &[
                ("SPECIFY_PR_REVIEWS", list),
                ("GITHUB_EVENT_NAME", "pull_request"),
            ],
            &[],
        )
    };
    let (code, report) = pull(&reviews(&[("owner", "APPROVED", &waived)]));
    assert_eq!(code, 0, "{report}");
    assert_eq!(approval(&report), ("new", "approved"));
    assert_eq!(report["waiverApprovals"][0]["approvedBy"], "owner");
    // A later comment leaves the approval standing.
    let commented = [
        ("owner", "APPROVED", &*waived),
        ("owner", "COMMENTED", &waived),
    ];
    assert_eq!(pull(&reviews(&commented)).0, 0);
    for refused in [
        reviews(&[("someone", "APPROVED", &waived)]),
        reviews(&[("owner", "APPROVED", &base)]),
        reviews(&[("owner", "APPROVED", &"0".repeat(40))]),
        reviews(&[
            ("owner", "APPROVED", &waived),
            ("owner", "DISMISSED", &waived),
        ]),
        reviews(&[
            ("owner", "APPROVED", &waived),
            ("owner", "CHANGES_REQUESTED", &waived),
        ]),
    ] {
        assert_eq!(pull(&refused).0, 1, "{refused}");
    }
    // Reviews that could not be read say what to grant.
    let (_, report) = project.gate(&base, &[("GITHUB_EVENT_NAME", "pull_request")], &[]);
    assert!(
        report["failures"][0]
            .as_str()
            .unwrap()
            .contains("pull-requests: read")
    );

    // A reason edited after the approval needs a new one.
    project.waive("checked elsewhere");
    project.commit();
    assert_eq!(pull(&reviews(&[("owner", "APPROVED", &waived)])).0, 1);
}

#[test]
fn waiver_approval_target_branch() {
    let project = Project::new(CONFIG);
    project.waive("external I/O");
    let base = project.commit();
    let (code, report) = project.gate(&base, &[], &[]);
    assert_eq!(code, 0, "{report}");
    assert_eq!(approval(&report), ("unchanged", "on-target"));

    project.waive("checked elsewhere");
    let (code, report) = project.gate(&base, &[], &[]);
    assert_eq!(code, 1, "{report}");
    assert_eq!(approval(&report), ("changed", "needs-approval"));
    project.waive("external I/O");

    // A requirement that loses its formal link gains a waiver.
    project.put(
        "openspec/specs/sample/spec.md",
        "### Requirement: First\n- Formal: quint m.qnt safe\n- Verify: test first\n",
    );
    let linked = project.commit();
    project.waive("external I/O");
    let (_, report) = project.gate(&linked, &[], &[]);
    assert_eq!(approval(&report), ("new", "needs-approval"));

    // So does a waiver proposed in an active change.
    project.put(
        "openspec/changes/more/specs/sample/spec.md",
        "## ADDED Requirements\n### Requirement: Second\n- Formal: none (later)\n- Verify: test second\n",
    );
    let (_, report) = project.gate(&base, &[], &[]);
    assert_eq!(
        report["waiverApprovals"][1]["requirementId"],
        "sample/Second"
    );
    assert_eq!(report["waiverApprovals"][1]["approval"], "needs-approval");

    // A waiver the target removed after the branch forked is not the branch's addition.
    project.git(&["checkout", "-qf", &base]);
    project.git(&["clean", "-qfd"]);
    project.git(&["checkout", "-qb", "branch"]);
    project.commit();
    project.git(&["checkout", "-qb", "target", &base]);
    project.waive("modeled soon");
    project.commit();
    project.git(&["checkout", "-q", "branch"]);
    let (_, report) = project.gate("target", &[], &[]);
    assert_eq!(approval(&report).1, "on-target", "{report}");
}

#[test]
fn waiver_approvers_come_from_the_target() {
    let project = Project::new(r#"{"policy":"strict","testReports":["results.tap"]}"#);
    let base = project.commit();
    project.put("formal/specify.json", CONFIG);
    project.waive("external I/O");
    let head = project.commit();
    let list = reviews(&[("owner", "APPROVED", &head)]);
    let (code, report) = project.gate(&base, &[("SPECIFY_PR_REVIEWS", &list)], &[]);
    assert_eq!(code, 1, "{report}");
    assert!(
        report["failures"][0]
            .as_str()
            .unwrap()
            .contains("No approver is configured")
    );
    for bad in [
        r#"{"approvers":[]}"#,
        r#"{"approvers":"owner"}"#,
        r#"{"other":1}"#,
    ] {
        project.put("formal/specify.json", &format!(r#"{{"waivers":{bad}}}"#));
        assert_ne!(project.gate(&base, &[], &[]).0, 0, "{bad}");
    }
}

#[test]
fn waiver_list_for_the_pull_request() {
    let project = Project::new(CONFIG);
    project.waive("external I/O");
    let base = project.commit();
    project.put(
        "openspec/changes/more/specs/sample/spec.md",
        "## ADDED Requirements\n### Requirement: Second\n- Formal: none (a | b @someone)\n- Verify: test second\n",
    );
    let summary = project.root().join("waivers.md");
    let env = [("SPECIFY_WAIVERS_SUMMARY", summary.to_str().unwrap())];
    assert_eq!(project.gate(&base, &env, &[]).0, 1);
    let text = fs::read_to_string(summary).unwrap();
    assert!(
        text.contains("### Waivers (2, 1 new or changed, 1 awaiting approval)"),
        "{text}"
    );
    assert!(
        text.contains("| sample/Second | a \\| b &#64;someone | **new** | **needs approval** |"),
        "{text}"
    );
    assert!(
        text.contains("| sample/First | external I/O | - | on target branch |"),
        "{text}"
    );

    let (_, out) = project.specify(&["converge", "--dry-run", "--base", &base], &[]);
    let report: Value = serde_json::from_str(&out).unwrap();
    let advisory = report["advisory"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["id"] == "waiver-approval")
        .unwrap_or_else(|| panic!("{report}"));
    assert_eq!(advisory["detail"][0]["requirementId"], "sample/Second");
}

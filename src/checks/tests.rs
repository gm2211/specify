use super::*;
fn project(directives: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("openspec/specs/sample")).unwrap();
    fs::create_dir(root.join("formal")).unwrap();
    fs::write(
        root.join("openspec/specs/sample/spec.md"),
        format!("### Requirement: Safety\n{directives}\n"),
    )
    .unwrap();
    dir
}
#[cfg(unix)]
fn fixture(root: &Path, body: &str) -> String {
    use std::os::unix::fs::PermissionsExt;
    let p = root.join("tool");
    fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(&p, fs::Permissions::from_mode(0o700)).unwrap();
    p.display().to_string()
}
#[test]
#[cfg(unix)]
fn tlc_temporal_checks() {
    let dir = project("");
    let root = dir.path();
    let tool = fixture(
        root,
        r#"echo "$*"
echo '[ok] No violation found'"#,
    );
    let check = json!({"tool":"quint","property":"eventuallyDone","mode":"verify","kind":"temporal","backend":"tlc","main":"Queue"});
    let v = adapters::quint_with_endpoint(
        root,
        Path::new("Queue.qnt"),
        &check,
        &tool,
        2000,
        json!({}),
        || Ok("127.0.0.1:34567".parse().unwrap()),
    );
    assert_eq!(v["status"], "holds");
    assert!(s(&v["stdout"]).starts_with("verify Queue.qnt --backend tlc --temporal eventuallyDone --verbosity 3 --main Queue --server-endpoint 127.0.0.1:34567"));
}
#[test]
fn quint_never_falls_back_to_a_shared_server() {
    for backend in ["tlc", "apalache"] {
        let check = json!({"tool":"quint","property":"ok","mode":"verify","kind":"invariant","backend":backend});
        let v = adapters::quint_with_endpoint(
            Path::new("."),
            Path::new("Model.qnt"),
            &check,
            "not-installed",
            2000,
            json!({}),
            || Err(std::io::Error::other("denied")),
        );
        assert_eq!(v["status"], "error");
        assert!(s(&v["message"]).contains("Could not allocate a local Apalache endpoint: denied"));
    }
}
#[test]
#[cfg(unix)]
fn architecture_checks() {
    let dir = project("- Formal: ael .ael");
    let root = dir.path();
    fs::create_dir(root.join(".ael")).unwrap();
    fs::write(root.join(".ael/kcl.mod"), "module").unwrap();
    for (phase, code) in [("ran", 0), ("skipped", 1)] {
        let report = json!({"status":"evaluated","strict":true,"entities":2,"phases":{"spec_compile":"ran","static_graph":"ran","code_boundaries":phase,"drift_and_pins":"ran"},"diagnostics":[]});
        let tool = fixture(
            root,
            &format!(
                "test \"$*\" = 'check --root . --no-daemon --strict --json --allow-spec-edit' || exit 2\necho '{report}'"
            ),
        );
        let (v, exit) = run("formal check", root, &json!({"ael-bin":tool})).unwrap();
        assert_eq!(exit, code, "{v}");
        assert_eq!(v["scope"], "linked-checks-only");
    }
}
#[test]
#[cfg(unix)]
fn mutation_controls() {
    let dir = project("- Formal: verus lib.rs mutation=recipe.json");
    let root = dir.path();
    fs::write(root.join("lib.rs"), "pub fn good() {}").unwrap();
    let tool = fixture(
        root,
        r#"if grep -q good "$1"; then
echo '{"verification-results":{"success":true,"is-verifying-entire-crate":true,"encountered-error":false,"encountered-vir-error":false,"verified":1,"errors":0}}'
else
echo '{"verification-results":{"success":false,"is-verifying-entire-crate":true,"encountered-error":true,"encountered-vir-error":false,"verified":0,"errors":1}}'
exit 1
fi"#,
    );
    for (from, code) in [("good", 0), ("absent", 1), ("o", 1)] {
        fs::write(
            root.join("recipe.json"),
            json!({"from":from,"to":"bad"}).to_string(),
        )
        .unwrap();
        let (v, exit) = run("formal check", root, &json!({"verus-bin":tool})).unwrap();
        assert_eq!(exit, code, "{v}");
    }
    assert_eq!(read(root.join("lib.rs")).unwrap(), "pub fn good() {}")
}
#[test]
fn gate_checks_bound_evidence() {
    let dir = project("- Formal: none (test fixture)\n- Evidence: conform rules.json events.jsonl");
    let root = dir.path();
    fs::write(
        root.join("rules.json"),
        r#"[{"operation":"check","requirement":"sample/Safety","expect":{"output.ok":true}}]"#,
    )
    .unwrap();
    run("lock", root, &json!({})).unwrap();
    for ok in [true, false] {
        fs::write(root.join("events.jsonl"),json!({"operation":"check","requirement":"sample/Safety","input":{},"output":{"ok":ok}}).to_string()).unwrap();
        let (v, exit) = run("gate", root, &json!({"policy":"strict"})).unwrap();
        assert_eq!(exit, (!ok) as i32, "{v}");
        assert_eq!(v["evidence"][0]["valid"], ok, "{v}");
    }
}
#[test]
fn evidence_receipt() {
    let dir = project("- Formal: none (test fixture)\n- Implementation: api.rs");
    let root = dir.path();
    fs::write(
        root.join(CONFIG),
        r#"{"receipt":"receipt.json","testReports":["report.tap"]}"#,
    )
    .unwrap();
    fs::write(root.join("report.tap"), "ok 1 - first").unwrap();
    fs::write(root.join("api.rs"), "pub fn first(){}").unwrap();
    run("lock", root, &json!({})).unwrap();
    let (v, _) = run("receipt", root, &json!({})).unwrap();
    fs::write(root.join("receipt.json"), v.to_string()).unwrap();
    let reports = arr(&v["reports"]);
    assert_eq!(check_receipt(root, reports), None);
    fs::write(root.join("api.rs"), "pub fn second(){}").unwrap();
    assert_eq!(
        check_receipt(root, reports).as_deref(),
        Some("Stale evidence receipt for api.rs")
    );
}
#[test]
fn strict_gate_closes_on_policy_findings() {
    let dir = project("");
    let root = dir.path();
    let (v, exit) = run("gate", root, &json!({"policy":"strict"})).unwrap();
    assert_eq!(exit, 1);
    assert_eq!(v["findings"][0]["rule"], "unlinked");
    assert!(s(&v["failures"][0]).contains("no Formal link and no waiver"));
}
#[test]
fn report_failure_beats_pass_and_skips() {
    let dir = project("");
    let root = dir.path();
    fs::write(
        root.join("report.tap"),
        "ok 1 - name\nnot ok 2 - name # TODO\n",
    )
    .unwrap();
    fs::write(
        root.join("report.xml"),
        r#"<testcase classname="suite" name="name"><error/></testcase>"#,
    )
    .unwrap();
    let links = [json!({"test":"name","requirementId":"sample/Safety"})];
    let v = verify(root, &links, &[json!("report.tap"), json!("report.xml")]);
    assert_eq!(v[0]["status"], "failed");
    assert_eq!(v[0]["matched"], 3)
}
#[test]
#[cfg(unix)]
fn process_stops_on_timeout_and_combined_limit() {
    let d = tempfile::tempdir().unwrap();
    let v = process(d.path(), "sh", &["-c", "sleep 10"], 30);
    assert_eq!(v["timedOut"], true);
    let v = process(
        d.path(),
        "sh",
        &[
            "-c",
            "head -c 600000 /dev/zero; head -c 600000 /dev/zero >&2",
        ],
        3000,
    );
    assert_eq!(v["outputLimit"], true);
    assert_eq!(s(&v["stdout"]).len() + s(&v["stderr"]).len(), 1024 * 1024)
}
#[test]
#[cfg(unix)]
fn gate_cache_tracks_models_and_filters_failed_runs() {
    let dir = project(
        "- Formal: quint model.qnt safe mode=simulate samples=1 seed=3 max-steps=4\n- Formal: quint model.qnt safe main=broken mode=simulate samples=1 seed=3 max-steps=4 expect=fails\n- Verify: test behavior",
    );
    let root = dir.path();
    fs::write(root.join("model.qnt"), "module Model {}").unwrap();
    fs::write(root.join("tests.tap"), "ok 1 - behavior\n").unwrap();
    let tool = fixture(
        root,
        r#"case "$*" in
    --version) echo 'quint fixture' ;;
    *broken*) echo '[State 1]'; echo 'value = 1'; echo '[violation] Found an issue'; exit 1 ;;
    *) if test -f fail; then exit 2; fi; echo '[ok] No violation found' ;;
esac"#,
    );
    run("lock", root, &json!({})).unwrap();
    let mut opts = json!({"quint-bin":tool,"test-report":"tests.tap","policy":"strict","jobs":"2"});
    for n in [0, 2] {
        let (v, status) = run("gate", root, &opts).unwrap();
        assert_eq!(status, 0, "{v}");
        assert_eq!(v["cachedChecks"], n);
        assert_eq!(v["results"][1]["outcome"]["trace"], "[State 1]\nvalue = 1");
    }
    fs::write(root.join("dependency.qnt"), "module Other {}").unwrap();
    assert_eq!(run("gate", root, &opts).unwrap().0["cachedChecks"], 0);
    fs::write(root.join("dependency.qnt"), "module New {}").unwrap();
    fs::write(root.join("fail"), "").unwrap();
    for n in [0, 1] {
        let (v, status) = run("gate", root, &opts).unwrap();
        assert_eq!(status, 1);
        assert_eq!(v["cachedChecks"], n);
        assert_eq!(v["results"][0]["outcome"]["status"], "error");
    }
    opts["no-cache"] = json!(true);
    assert_eq!(run("gate", root, &opts).unwrap().0["cachedChecks"], 0);
}
#[test]
fn verus_rejects_exclusions_and_external_inputs_before_spawn() {
    let d = project("- Formal: verus source.rs");
    let root = d.path();
    for source in [
        "#!/bin/*\n#[verifier::external] fn omitted() {}\n// */",
        "#! /* comment */ [verifier(external)]",
        "#[cfg_attr(test, verifier(opaque, external))] fn omitted() {}",
        "mod 内 { mod 子; }",
        "const X: &str = core::include_str![\"../data\"];",
        "use core::{include as pull}; pull!(\"other.rs\");",
        "#[cfg_attr(test, path = \"other.rs\")] mod inline {}",
        "const X: &str = \"/*\"; #[verifier::r#external] fn omitted() {} // */",
    ] {
        fs::write(root.join("source.rs"), source).unwrap();
        let v = run(
            "formal check",
            root,
            &json!({"verus-bin":"missing-verus-fixture"}),
        )
        .unwrap()
        .0;
        assert_eq!(
            v["results"][0]["outcome"]["status"], "error",
            "{source}: {v}"
        );
    }
    fs::write(root.join("source.rs"),r##"/* nested /* #[verifier(external)] */ */ mod inline {const S:&str=r#"include_str!()"#;}"##).unwrap();
    let v = run(
        "formal check",
        root,
        &json!({"verus-bin":"missing-verus-fixture"}),
    )
    .unwrap()
    .0;
    assert_eq!(v["results"][0]["outcome"]["status"], "unavailable");
}
#[test]
fn lemmascript_rejects_classes_and_bypass_directives() {
    let d = project("- Formal: lemmascript sample.ts");
    let root = d.path();
    for source in [
        "//@ assume false",
        "//@ verify special",
        r"export cl\u0061ss /* feature */ Example {}",
        r"export \u{63}lass Example<T> {}",
    ] {
        fs::write(root.join("sample.ts"), source).unwrap();
        let v = run(
            "formal check",
            root,
            &json!({"lemmascript-bin":"missing-lemma-fixture"}),
        )
        .unwrap()
        .0;
        assert_eq!(
            v["results"][0]["outcome"]["status"], "error",
            "{source}: {v}"
        );
    }
}
#[test]
#[cfg(unix)]
fn lean_proof_requires_single_matching_certificate_and_standard_axioms() {
    let dir = project("- Formal: lean Proof.lean Proof.ok");
    let root = dir.path();
    fs::write(
        root.join("Proof.lean"),
        "theorem Proof.ok : True := trivial",
    )
    .unwrap();
    for (axiom, status) in [("Classical.choice", "holds"), ("sorryAx", "fails")] {
        let body=r#"if test "$2" = "-R"; then exit 0; fi
marker=$(grep -o 'SPECIFY_PROOF_[a-z0-9]*:' "$2")
printf '{"severity":"information","data":"%s{\\"theorem\\":\\"Proof.ok\\",\\"statement\\":\\"True\\",\\"axioms\\":[\\"AXIOM\\"]}"}\n' "$marker""#.replace("AXIOM",axiom);
        let tool = fixture(root, &body);
        let v = run("formal check", root, &json!({"lean-bin":tool}))
            .unwrap()
            .0;
        assert_eq!(v["results"][0]["outcome"]["status"], status, "{v}");
    }
    let tool = fixture(root, "echo '{}'");
    assert_eq!(
        run("formal check", root, &json!({"lean-bin":tool}))
            .unwrap()
            .0["results"][0]["outcome"]["status"],
        "error"
    )
}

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
    let dir = project(
        "- Formal: none (test fixture)\n- Evidence: conform rules.json events.jsonl\n- Verify: test behavior",
    );
    let root = dir.path();
    fs::write(
        root.join("rules.json"),
        r#"[{"operation":"check","requirement":"sample/Safety","expect":{"output.ok":true}}]"#,
    )
    .unwrap();
    fs::write(root.join("tests.tap"), "ok 1 - behavior\n").unwrap();
    run("lock", root, &json!({})).unwrap();
    for ok in [true, false] {
        fs::write(root.join("events.jsonl"),json!({"operation":"check","requirement":"sample/Safety","input":{},"output":{"ok":ok}}).to_string()).unwrap();
        let (v, exit) = run(
            "gate",
            root,
            &json!({"policy":"strict","test-report":"tests.tap"}),
        )
        .unwrap();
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
    assert!(s(&v["failures"][0]).contains("no Verify test, no Formal link and no waiver"));
}
#[test]
fn strict_gate_counts_a_passing_test() {
    let dir = project("- Verify: test counter stays bounded");
    let root = dir.path();
    fs::write(root.join("tests.tap"), "ok 1 - counter stays bounded\n").unwrap();
    run("lock", root, &json!({})).unwrap();
    let opts = json!({"policy":"strict","test-report":"tests.tap"});
    let (v, exit) = run("gate", root, &opts).unwrap();
    assert_eq!(exit, 0, "{v}");
    assert_eq!(v["findings"], json!([]), "{v}");
    // The test still has to pass.
    fs::write(root.join("tests.tap"), "not ok 1 - counter stays bounded\n").unwrap();
    let (v, exit) = run("gate", root, &opts).unwrap();
    assert_eq!(exit, 1, "{v}");
    assert_eq!(v["verify"][0]["status"], "failed", "{v}");
}
#[test]
fn strict_gate_requires_a_model_for_an_invariant() {
    let dir = project("- Invariant: yes\n- Verify: test counter stays bounded");
    let root = dir.path();
    fs::write(root.join("tests.tap"), "ok 1 - counter stays bounded\n").unwrap();
    run("lock", root, &json!({})).unwrap();
    let opts = json!({"policy":"strict","test-report":"tests.tap"});
    let (v, exit) = run("gate", root, &opts).unwrap();
    assert_eq!(exit, 1, "{v}");
    assert_eq!(v["findings"][0]["rule"], "unlinked", "{v}");
    assert!(
        s(&v["findings"][0]["message"]).contains("Invariant: yes"),
        "{v}"
    );
}
#[test]
fn strict_gate_fails_without_a_test_or_waiver() {
    let dir = project("The counter SHALL stay bounded.");
    let root = dir.path();
    run("lock", root, &json!({})).unwrap();
    let (v, exit) = run("gate", root, &json!({"policy":"strict"})).unwrap();
    assert_eq!(exit, 1, "{v}");
    assert_eq!(v["findings"][0]["rule"], "unlinked", "{v}");
}
#[test]
fn gate_reports_redundant_waivers() {
    let dir = project("- Formal: none (pure function)\n- Verify: test counter stays bounded");
    let root = dir.path();
    fs::write(root.join("tests.tap"), "ok 1 - counter stays bounded\n").unwrap();
    run("lock", root, &json!({})).unwrap();
    let opts = json!({"policy":"strict","test-report":"tests.tap"});
    let (v, exit) = run("gate", root, &opts).unwrap();
    assert_eq!(exit, 0, "{v}");
    assert_eq!(
        v["redundantWaivers"][0]["requirementId"], "sample/Safety",
        "{v}"
    );
    assert!(
        arr(&v["warnings"])
            .iter()
            .any(|w| s(w).contains("waivers are redundant")),
        "{v}"
    );
    // An invariant's waiver is not redundant: it stands in for the model.
    let dir = project(
        "- Invariant: yes\n- Formal: none (pure function)\n- Verify: test counter stays bounded",
    );
    let scan = spec::parse(dir.path()).unwrap();
    assert_eq!(redundant_waivers(&scan), Vec::<Value>::new());
    assert_eq!(policy(&scan), Vec::<Value>::new());
}
#[test]
fn removing_an_invariant_marker_is_a_weakening() {
    let dir = project("- Invariant: yes\n- Formal: none (pure function)\n- Verify: test x");
    let base = build_lock(dir.path(), &spec::parse(dir.path()).unwrap()).unwrap();
    let dir = project("- Formal: none (pure function)\n- Verify: test x");
    let current = build_lock(dir.path(), &spec::parse(dir.path()).unwrap()).unwrap();
    let kinds: Vec<_> = diff_locks(&base, &current, &HashSet::new())
        .into_iter()
        .map(|w| w["kind"].clone())
        .collect();
    assert_eq!(kinds, vec![json!("invariant-removed")]);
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
    assert_eq!(v[0]["matched"], 3);
    assert_eq!(
        verify(root, &links, &[json!("absent.tap")])[0]["status"],
        "no-report"
    );
    fs::write(root.join("report.tap"), "ok 1 - unrelated\n").unwrap();
    assert_eq!(
        verify(root, &links, &[json!("report.tap")])[0]["status"],
        "missing"
    );
    fs::write(root.join("report.tap"), "ok 1 - a longer name\n").unwrap();
    assert_eq!(
        verify(root, &links, &[json!("report.tap")])[0]["status"],
        "passed"
    );
}
#[test]
fn report_completeness_and_token_boundaries() {
    let dir = project("");
    let root = dir.path();
    let links = [json!({"test":"name","requirementId":"sample/Safety"})];
    let status = |file: &str, text: &str| {
        fs::write(root.join(file), text).unwrap();
        verify(root, &links, &[json!(file)])[0]["status"].clone()
    };
    for (text, expected) in [
        (
            "ok 1 - name\nBail out! database gone\n",
            "incomplete-report",
        ),
        ("ok 1 - name\n    Bail out!\n1..1\n", "incomplete-report"),
        ("1..2\nok 1 - name\n", "incomplete-report"),
        ("ok 1 - name\nok 2 - other\n1..1\n", "incomplete-report"),
        ("TAP version 13\nok 1 - name\n", "incomplete-report"),
        (
            "TAP version 13\n# Subtest: suite\n    ok 1 - name\n",
            "incomplete-report",
        ),
        (
            "TAP version 13\n    ok 1 - name\n    1..2\nok 1 - suite\n1..1\n",
            "incomplete-report",
        ),
        (
            "ok 1 - name\n  ---\n  duration_ms: 1\n",
            "incomplete-report",
        ),
        ("", "incomplete-report"),
        ("okay name\nnot okname\n", "missing"),
        (
            "TAP version 13\n# Subtest: suite\n    ok 1 - name\n    1..1\nnot ok 1 - suite\n1..1\n",
            "passed",
        ),
        (
            "TAP version 13\n# Subtest: suite\n    not ok 1 - name\n    1..1\nnot ok 1 - suite\n1..1\n",
            "failed",
        ),
        (
            "TAP version 13\nok 1 - name\n  ---\n  error: |-\n    Bail out!\n    not ok 9 - name\n  ...\n1..1\nTAP version 13\nok 1 - two\n1..1\n",
            "passed",
        ),
        ("ok 1 - name\nnot ok 2 - name\n1..2\n", "failed"),
        ("ok 1 - name # SKIP later\n1..1\n", "skipped"),
        ("ok - name\n1..1 # all\n", "passed"),
    ] {
        assert_eq!(status("report.tap", text), expected, "{text:?}");
    }
    for (text, expected) in [
        (
            "<testsuite><testcase classname='a' name='name'><failure/></testcase></testsuite>",
            "failed",
        ),
        (
            "<testsuite><testcase classname='a' name='name'/></testsuite>",
            "passed",
        ),
        (
            "<testsuite><testcase name = \"a>b name\" ><error message='x'/></testcase></testsuite>",
            "failed",
        ),
        (
            "<testsuite><testcase name='name'><system-out><![CDATA[</testcase>]]></system-out><failure/></testcase></testsuite>",
            "failed",
        ),
        (
            "<testsuite><testcase name='name'><system-out><![CDATA[<failure>]]></system-out></testcase></testsuite>\n<!-- done -->\n",
            "passed",
        ),
        (
            "<testsuite><testcase name='name'/><testcase name='name'><failure/>",
            "incomplete-report",
        ),
        (
            "<testsuite><testcase name='name'><testcase name='x'></testcase></testsuite>",
            "incomplete-report",
        ),
        (
            "<testsuites><testsuite><testcase name='name'/>",
            "incomplete-report",
        ),
        ("<testsuites>\n</testsuites>", "missing"),
    ] {
        assert_eq!(status("report.xml", text), expected, "{text:?}");
    }
    // A passing report cannot make up for another one that stopped early.
    fs::write(root.join("report.tap"), "ok 1 - name\n1..1\n").unwrap();
    fs::write(root.join("report.xml"), "<testsuite><testcase name='name'>").unwrap();
    let v = verify(root, &links, &[json!("report.tap"), json!("report.xml")]);
    assert_eq!(v[0]["status"], "incomplete-report");
    assert!(s(&v[0]["message"]).starts_with("report.xml: "), "{v:?}");
}
#[test]
fn strict_gate_rejects_incomplete_and_single_quoted_reports() {
    let dir = project("- Formal: none (test fixture)\n- Verify: test behavior");
    let root = dir.path();
    let gate = |reports: &[(&str, &str)]| {
        for (file, text) in reports {
            fs::write(root.join(file), text).unwrap();
        }
        let names: Vec<_> = reports.iter().map(|r| r.0).collect();
        let opts = json!({"policy":"strict","test-report":names.join(",")});
        run("gate", root, &opts).unwrap().0
    };
    let pass = ("pass.tap", "TAP version 13\nok 1 - behavior\n1..1\n");
    assert_eq!(gate(&[pass])["verify"][0]["status"], "passed");
    for (file, text, status) in [
        (
            "cut.tap",
            "TAP version 13\nok 1 - behavior\n",
            "incomplete-report",
        ),
        (
            "bail.tap",
            "ok 1 - behavior\nBail out!\n",
            "incomplete-report",
        ),
        (
            "fail.xml",
            "<testsuite><testcase name='behavior'><failure/></testcase></testsuite>",
            "failed",
        ),
    ] {
        let v = gate(&[pass, (file, text)]);
        assert_eq!(v["verify"][0]["status"], status, "{v}");
        assert_eq!(v["valid"], false, "{v}");
    }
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
    *broken*)
        touch before-started
        echo '[State 1]'; echo 'value = 1'; echo '[violation] Found an issue'; exit 1 ;;
    *)
        if test -f fail; then exit 2; fi
        attempts=0
        until test -f before-started; do
            attempts=$((attempts + 1))
            test "$attempts" -lt 100 || exit 2
            sleep 0.02
        done
        echo '[ok] No violation found' ;;
esac"#,
    );
    run("lock", root, &json!({})).unwrap();
    let mut opts = json!({"quint-bin":tool,"test-report":"tests.tap","policy":"strict","jobs":"2"});
    for n in [0, 2] {
        let (v, status) = run("gate", root, &opts).unwrap();
        assert_eq!(status, 0, "{v}");
        assert_eq!(v["cachedChecks"], n);
        assert_eq!(v["results"][0]["check"]["expect"], "holds");
        assert_eq!(v["results"][1]["check"]["expect"], "fails");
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
#[cfg(unix)]
fn concurrent_quint_runs_match_serial_runs() {
    let links = (0..3)
        .map(|i| {
            format!("- Formal: quint model.qnt p{i}\n- Formal: quint model.qnt p{i} main=Before expect=fails\n")
        })
        .collect::<String>();
    let dir = project(&format!(
        "{links}- Formal: quint model.qnt p0 mode=simulate samples=1 seed=3 max-steps=4\n- Verify: test behavior"
    ));
    let root = dir.path();
    fs::write(root.join("model.qnt"), "module Model {}").unwrap();
    fs::write(root.join("tests.tap"), "ok 1 - behavior\n").unwrap();
    // Like Quint, the first verify run unpacks a distribution into an empty home, and every run
    // starts its own server on the endpoint it is given. Overlapping installs or a shared endpoint
    // fail the run.
    let tool = fixture(
        root,
        r#"case "$*" in
    --version) echo 'quint fixture'; exit 0 ;;
    run*) echo '[ok] No violation found'; exit 0 ;;
esac
if ! test -d home/installed; then
    mkdir home/downloading 2>/dev/null || { echo 'overlapping install'; exit 3; }
    sleep 0.3
    mkdir home/installed
    rmdir home/downloading
fi
endpoint=$(echo "$*" | sed -n 's/.*--server-endpoint \([^ ]*\).*/\1/p')
mkdir "ports/$endpoint" 2>/dev/null || { echo 'shared endpoint'; exit 4; }
sleep 0.2
rmdir "ports/$endpoint"
case "$*" in
    *Before*) echo '[State 0]'; echo '[violation] Found an issue'; exit 1 ;;
esac
echo '[ok] No violation found'"#,
    );
    run("lock", root, &json!({})).unwrap();
    let mut verdicts = vec![];
    for jobs in [None, Some("1"), Some("4")] {
        for d in ["home", "ports"] {
            let _ = fs::remove_dir_all(root.join(d));
            fs::create_dir(root.join(d)).unwrap();
        }
        let mut opts =
            json!({"quint-bin":tool,"test-report":"tests.tap","policy":"strict","no-cache":true});
        if let Some(n) = jobs {
            opts["jobs"] = json!(n);
        }
        let (v, status) = run("gate", root, &opts).unwrap();
        assert_eq!(status, 0, "--jobs {jobs:?}: {v}");
        verdicts.push(
            arr(&v["results"])
                .iter()
                .map(|r| {
                    (
                        s(&r["check"]["property"]).to_string(),
                        r["outcome"]["status"].clone(),
                    )
                })
                .collect::<Vec<_>>(),
        );
    }
    assert_eq!(verdicts[0], verdicts[1]);
    assert_eq!(verdicts[1], verdicts[2]);
    assert_eq!(verdicts[1][1].1, "fails");
}
#[test]
fn concurrent_quint_runs_get_distinct_endpoints() {
    let held: Vec<_> = thread::scope(|scope| {
        let workers: Vec<_> = (0..8)
            .map(|_| {
                scope.spawn(|| {
                    (0..16)
                        .map(|_| adapters::reserve_port().unwrap())
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().unwrap())
            .collect()
    });
    let ports: BTreeSet<_> = held.iter().map(|a| a.port()).collect();
    assert_eq!(ports.len(), held.len());
    for p in ports {
        adapters::release_port(p)
    }
}
#[test]
fn default_jobs_uses_available_cores() {
    let n = default_jobs();
    assert!((1..=8).contains(&n));
    let cores = thread::available_parallelism().map_or(1, |c| c.get() as u64);
    assert_eq!(n, cores.min(8));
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

#[test]
fn gate_requires_before_model() {
    let dir = project("- Formal: quint model.qnt safe");
    let (v, _) = run("gate", dir.path(), &json!({})).unwrap();
    assert!(arr(&v["findings"]).iter().any(|f| {
        f["rule"] == "no-before"
            && f["requirementId"] == "sample/Safety"
            && s(&f["message"]).contains("safe has no expect=fails link")
    }));
}

#[test]
fn gate_detects_stale_lock() {
    let dir = project(
        "- Formal: quint model.qnt safe mode=simulate samples=1 seed=3 max-steps=4\n- Verify: test behavior",
    );
    let root = dir.path();
    let model = root.join("model.qnt");
    fs::write(
        &model,
        "module Model {\n  val safe = and {\n    true,\n\n    true\n  }\n}",
    )
    .unwrap();
    let gate = || {
        run("gate", root, &json!({"quint-bin": "./missing-tool"}))
            .unwrap()
            .0
    };
    assert_eq!(gate()["lock"]["status"], "missing");
    run("lock", root, &json!({})).unwrap();
    let first = parse(&read(root.join(LOCK)).unwrap()).unwrap();
    assert_eq!(gate()["lock"]["status"], "ok");
    fs::write(
        &model,
        "module Model {\n  val safe = and {\n    true,\n\n    false\n  }\n}",
    )
    .unwrap();
    assert_eq!(gate()["lock"]["status"], "stale");
    run("lock", root, &json!({})).unwrap();
    let second = parse(&read(root.join(LOCK)).unwrap()).unwrap();
    let definition =
        |lock: &Value| lock["requirements"]["sample/Safety"]["links"][0]["definition"].clone();
    assert!(definition(&first).is_string());
    assert_ne!(definition(&first), definition(&second));
}

#[cfg(unix)]
fn commit_fixture(root: &Path) {
    for args in [
        &["init", "-q"][..],
        &["add", "."],
        &[
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
            "commit",
            "-qm",
            "fixture",
        ],
    ] {
        let output = std::process::Command::new("git")
            .current_dir(root)
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{:?}: {}",
            args,
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
#[cfg(unix)]
fn gate_requires_delta_for_weakening() {
    let dir = project(
        "- Formal: quint model.qnt safe mode=simulate samples=1 seed=3 max-steps=4\n- Verify: test behavior",
    );
    let root = dir.path();
    fs::write(root.join("model.qnt"), "module Model { val safe = true }").unwrap();
    fs::write(root.join("tests.tap"), "ok 1 - behavior\n").unwrap();
    run("lock", root, &json!({})).unwrap();
    commit_fixture(root);
    fs::write(
        root.join("openspec/specs/sample/spec.md"),
        "### Requirement: Safety\n- Formal: quint model.qnt safe mode=simulate samples=1 seed=3 max-steps=4 expect=fails\n- Verify: test behavior\n",
    ).unwrap();
    let model = fixture(root, "echo '[violation] Found an issue'; exit 1");
    run("lock", root, &json!({})).unwrap();
    let opts = json!({"policy": "strict", "quint-bin":model, "test-report":"tests.tap"});
    for covered in [false, true] {
        if covered {
            let delta = root.join("openspec/changes/fix/specs/sample");
            fs::create_dir_all(&delta).unwrap();
            fs::write(delta.join("spec.md"), "## MODIFIED Requirements\n\n### Requirement: Safety\n- Formal: quint model.qnt safe mode=simulate samples=1 seed=3 max-steps=4 expect=fails\n- Verify: test behavior\n").unwrap();
        }
        let (v, code) = run("gate", root, &opts).unwrap();
        assert_eq!(code, i32::from(!covered), "{v}");
        assert!(
            arr(&v["lock"]["weakenings"])
                .iter()
                .any(|w| w["kind"] == "expect-flipped" && w["covered"] == covered),
            "{v}"
        );
    }
}

#[test]
#[cfg(unix)]
fn gate_requires_delta_for_model_and_bound_changes() {
    let spec = |steps: u32| {
        format!(
            "### Requirement: Safety\n- Formal: quint spec/model.qnt safe mode=simulate samples=1 seed=3 max-steps={steps}\n- Verify: test behavior\n"
        )
    };
    let dir = project(
        "- Formal: quint spec/model.qnt safe mode=simulate samples=1 seed=3 max-steps=4\n- Verify: test behavior",
    );
    let root = dir.path();
    fs::create_dir_all(root.join("spec/lib")).unwrap();
    let model = "module model {\n  // import old.* from \"./gone\"\n  import helpers.* from \"./lib/helpers\"\n  action step = awake\n  val safe = true\n}\n";
    fs::write(root.join("spec/model.qnt"), model).unwrap();
    fs::write(
        root.join("spec/lib/helpers.qnt"),
        "module helpers {\n  import base(N = 1).* from \"../base\"\n  action awake = true\n}\n",
    )
    .unwrap();
    fs::write(root.join("spec/base.qnt"), "module base { const N: int }\n").unwrap();
    fs::write(root.join("tests.tap"), "ok 1 - behavior\n").unwrap();
    run("lock", root, &json!({})).unwrap();
    commit_fixture(root);
    let tool = fixture(root, "echo '[ok] No violation found'");
    let gate = || {
        run("lock", root, &json!({})).unwrap();
        let opts = json!({"policy": "strict", "quint-bin": tool, "test-report": "tests.tap", "no-cache": true});
        let v = run("gate", root, &opts).unwrap().0;
        arr(&v["lock"]["weakenings"])
            .iter()
            .filter(|w| w["covered"] == false)
            .map(|w| s(&w["kind"]).to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(gate(), Vec::<String>::new());
    // A transition, a helper in an imported file, a file that one imports, and a bound.
    for (file, from, to) in [
        (
            "spec/model.qnt",
            "step = awake",
            "step = all { awake, false }",
        ),
        ("spec/lib/helpers.qnt", "awake = true", "awake = false"),
        ("spec/base.qnt", "const N: int", "const N: int\n  val M = 0"),
    ] {
        let original = fs::read_to_string(root.join(file)).unwrap();
        fs::write(root.join(file), original.replace(from, to)).unwrap();
        assert_eq!(gate(), ["model-changed"], "{file}");
        fs::write(root.join(file), original).unwrap();
    }
    let delta = root.join("openspec/changes/fix/specs/sample");
    fs::write(root.join("openspec/specs/sample/spec.md"), spec(2)).unwrap();
    assert_eq!(gate(), ["bounds-changed"]);
    fs::create_dir_all(&delta).unwrap();
    fs::write(
        delta.join("spec.md"),
        format!("## MODIFIED Requirements\n\n{}", spec(2)),
    )
    .unwrap();
    assert_eq!(gate(), Vec::<String>::new());
}
#[test]
fn gate_warns_that_a_version_one_base_lock_hides_reviewed_inputs() {
    let dir = project("- Formal: none (test fixture)\n- Verify: test behavior");
    let root = dir.path();
    fs::write(root.join("tests.tap"), "ok 1 - behavior\n").unwrap();
    fs::write(
        root.join("formal/specify.lock"),
        r#"{"version":1,"requirements":{}}"#,
    )
    .unwrap();
    commit_fixture(root);
    run("lock", root, &json!({})).unwrap();
    let opts = json!({"policy": "strict", "test-report": "tests.tap"});
    let (v, code) = run("gate", root, &opts).unwrap();
    assert_eq!(code, 0, "{v}");
    assert!(
        arr(&v["warnings"])
            .iter()
            .any(|w| s(w).contains("version 1")),
        "{v}"
    );
}
#[test]
#[cfg(unix)]
fn gate_requires_delta_for_retargeted_test_selector() {
    let spec = |verify: &str| {
        format!("### Requirement: Safety\n- Formal: none (test fixture)\n- Verify: test {verify}\n")
    };
    let dir = project("- Formal: none (test fixture)\n- Verify: test worker/Start a job");
    let root = dir.path();
    fs::write(
        root.join("formal/specify.json"),
        r#"{"testReports":["tests.tap"]}"#,
    )
    .unwrap();
    fs::write(root.join("tests.tap"), "ok 1 - worker/Start a job\n").unwrap();
    run("lock", root, &json!({})).unwrap();
    commit_fixture(root);
    let gate = || run("gate", root, &json!({"policy": "strict"})).unwrap();
    let (v, code) = gate();
    assert_eq!(code, 0, "{v}");
    fs::write(root.join("tests.tap"), "ok 1 - worker/Other\n").unwrap();
    let (v, code) = gate();
    assert_eq!((code, s(&v["verify"][0]["status"])), (1, "missing"), "{v}");
    // A broader selector passes on unrelated evidence, even after the local lock is refreshed.
    fs::write(root.join("openspec/specs/sample/spec.md"), spec("worker")).unwrap();
    run("lock", root, &json!({})).unwrap();
    let (v, code) = gate();
    assert_eq!((code, s(&v["verify"][0]["status"])), (1, "passed"), "{v}");
    assert!(
        arr(&v["lock"]["weakenings"])
            .iter()
            .any(|w| w["kind"] == "tests-changed" && w["covered"] == false),
        "{v}"
    );
    let delta = root.join("openspec/changes/swap/specs/sample");
    fs::create_dir_all(&delta).unwrap();
    fs::write(
        delta.join("spec.md"),
        format!("## MODIFIED Requirements\n\n{}", spec("worker")),
    )
    .unwrap();
    let (v, code) = gate();
    assert_eq!(code, 0, "{v}");
}
#[test]
#[cfg(unix)]
fn gate_ignores_target_spec_changes_the_branch_did_not_make() {
    let spec = |safety: &str, other: &str| {
        format!(
            "### Requirement: Safety\n{safety}\n- Formal: none (test fixture)\n- Verify: test behavior\n\n### Requirement: Other\n{other}\n- Formal: none (test fixture)\n- Verify: test other\n"
        )
    };
    let dir = project("");
    let root = dir.path();
    let git = |args: &[&str]| {
        let output = std::process::Command::new("git")
            .current_dir(root)
            .args([
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@example.invalid",
            ])
            .args([
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    };
    let write = |f: &str, text: &str| {
        fs::create_dir_all(root.join(f).parent().unwrap()).unwrap();
        fs::write(root.join(f), text).unwrap()
    };
    write(
        "openspec/specs/sample/spec.md",
        &spec("Stay safe.", "Do other."),
    );
    write("tests.tap", "ok 1 - behavior\nok 2 - other\n");
    run("lock", root, &json!({})).unwrap();
    commit_fixture(root);
    git(&["branch", "-q", "work"]);
    // The target moves on: Other changes there, with its own proposal.
    let target = spec("Stay safe.", "Do other things.");
    write("openspec/specs/sample/spec.md", &target);
    write(
        "openspec/changes/archive/other/specs/sample/spec.md",
        &format!(
            "## MODIFIED Requirements\n\n{}",
            &target[target.find("### Requirement: Other").unwrap()..]
        ),
    );
    run("lock", root, &json!({})).unwrap();
    git(&["add", "."]);
    git(&["commit", "-qm", "target"]);
    git(&["branch", "-q", "-f", "target"]);
    git(&["checkout", "-q", "work"]);
    let opts = json!({"policy": "strict", "test-report": "tests.tap", "base": "target"});
    let (v, code) = run("gate", root, &opts).unwrap();
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["lock"]["weakenings"], json!([]), "{v}");
    // A change the branch makes itself still needs a proposal.
    write(
        "openspec/specs/sample/spec.md",
        &spec("Stay very safe.", "Do other."),
    );
    run("lock", root, &json!({})).unwrap();
    let (v, code) = run("gate", root, &opts).unwrap();
    assert_eq!(code, 1, "{v}");
    let kinds: Vec<_> = arr(&v["lock"]["weakenings"])
        .iter()
        .map(|w| (s(&w["requirementId"]).to_owned(), s(&w["kind"]).to_owned()))
        .collect();
    assert_eq!(
        kinds,
        [("sample/Safety".to_owned(), "intent-changed".to_owned())],
        "{v}"
    );
}
#[test]
#[cfg(unix)]
fn gate_checks_active_change() {
    let dir = project("- Formal: none (fixture)\n- Verify: test behavior");
    let root = dir.path();
    let delta = root.join("openspec/changes/proposal/specs/sample");
    fs::create_dir_all(&delta).unwrap();
    fs::write(delta.join("spec.md"), "## ADDED Requirements\n\n### Requirement: Pending\n- Formal: quint model.qnt safe mode=simulate samples=1 seed=3 max-steps=4 expect=fails\n- Verify: test behavior\n").unwrap();
    fs::write(root.join("model.qnt"), "module Model {}").unwrap();
    let tool = fixture(root, "echo '[violation] Found an issue'; exit 1");
    let (v, _) = run("gate", root, &json!({"quint-bin":tool})).unwrap();
    assert_eq!(v["results"][0]["change"], "proposal", "{v}");
    assert_eq!(v["results"][0]["requirementId"], "sample/Pending", "{v}");
    assert_eq!(v["results"][0]["ok"], true, "{v}");
}

#[test]
#[cfg(unix)]
fn gate_changed_only_checks() {
    let dir = project(
        "- Formal: quint model.qnt safe mode=simulate samples=1 seed=3 max-steps=4 expect=fails\n- Formal: verus lib.rs\n- Verify: test behavior",
    );
    let root = dir.path();
    fs::write(root.join("model.qnt"), "module Model {}").unwrap();
    fs::write(root.join("lib.rs"), "pub fn check() {}").unwrap();
    run("lock", root, &json!({})).unwrap();
    commit_fixture(root);
    let tool = fixture(root, "echo '[violation] Found an issue'; exit 1");
    let opts = json!({"changed":true,"quint-bin":tool,"verus-bin":"./missing-tool"});
    let (v, _) = run("gate", root, &opts).unwrap();
    assert_eq!(v["skippedChecks"], 1);
    assert_eq!(v["results"][0]["check"]["tool"], "verus");
    assert_eq!(v["lock"]["status"], "ok");
    fs::write(root.join("model.qnt"), "module Changed {}").unwrap();
    let (v, _) = run("gate", root, &opts).unwrap();
    assert_eq!(v["skippedChecks"], 0);
    assert_eq!(v["results"][0]["check"]["tool"], "quint");
    assert_eq!(v["lock"]["status"], "stale");
}

#[test]
#[cfg(unix)]
fn gate_reports_counterexample() {
    let dir = project(
        "- Formal: quint model.qnt safe mode=simulate samples=1 seed=3 max-steps=4\n- Formal: quint model.qnt safe main=broken mode=simulate samples=1 seed=3 max-steps=4 expect=fails\n- Verify: test behavior",
    );
    let root = dir.path();
    fs::write(root.join("model.qnt"), "module Model {}").unwrap();
    fs::write(root.join("tests.tap"), "ok 1 - behavior\n").unwrap();
    let tool = fixture(
        root,
        "echo '[State 1]'; echo 'value = 1'; echo '[violation] Found an issue'; exit 1",
    );
    run("lock", root, &json!({})).unwrap();
    let mut opts = json!({"quint-bin":tool,"test-report":"tests.tap"});
    let (v, code) = run("gate", root, &opts).unwrap();
    assert_eq!(code, 1);
    assert_eq!(v["results"][0]["outcome"]["trace"], "[State 1]\nvalue = 1");
    opts["format"] = json!("text");
    let (v, _) = run("gate", root, &opts).unwrap();
    let text = s(&v);
    assert!(
        text.contains("| Requirement | Model | Before model | Test |"),
        "{text}"
    );
    assert!(
        text.contains("| sample/Safety | 0/1 ✗ | 1/1 ✓ | 1/1 ✓ |"),
        "{text}"
    );
    assert_eq!(text.matches("| sample/Safety |").count(), 1);
    assert!(text.contains("[State 1]\n      value = 1"), "{text}");
    assert!(
        text.contains("Model results cover the linked properties only."),
        "{text}"
    );
}

#[test]
#[cfg(unix)]
fn gate_exports_deterministic_traces() {
    let dir = project(
        "- Formal: quint model.qnt safe main=Current\n- Formal: quint model.qnt safe main=Before expect=fails",
    );
    let root = dir.path();
    fs::write(
        root.join("model.qnt"),
        "module Current {}\nmodule Before {}",
    )
    .unwrap();
    let tool = fixture(
        root,
        r##"test "$1" = run || exit 2
while test "$#" -gt 0; do
    case "$1" in
        --seed) seed="$2" ;;
        --out-itf) path="$2" ;;
    esac
    shift
done
test "$seed" = 7 && test -n "$path" || exit 2
dir=${path%/*}
printf '{"#meta":{"timestamp":"%s"},"states":[{"value":1}]}\n' "$(cat stamp)" > "$dir/trace-0.itf.json""##,
    );
    let opts = json!({"quint-bin":tool,"seed":"7","traces":"1"});
    let path = root.join("formal/traces/Current/trace-0.itf.json");
    let export = |stamp| {
        fs::write(root.join("stamp"), stamp).unwrap();
        let (v, code) = run("trace export", root, &opts).unwrap();
        assert_eq!(code, 0, "{v}");
        assert_eq!(arr(&v["models"]).len(), 1, "{v}");
        assert!(!root.join("formal/traces/Before").exists());
        read(&path).unwrap()
    };
    let first = export("one");
    assert_eq!(first, export("two"));
    assert!(!first.contains("timestamp"));
}

#[test]
fn architecture_without_links() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("openspec/specs")).unwrap();
    fs::create_dir(root.join("formal")).unwrap();
    fs::write(root.join("main.go"), "package main\n").unwrap();
    workflow::baseline(root, false).unwrap();
    let check = |mode: &str| {
        run(
            "gate",
            root,
            &json!({"policy":mode,"changed":true,"skip-verify":true,"tool":"quint"}),
        )
        .unwrap()
    };
    for policy in ["strict", "incremental", "warn"] {
        let (report, exit) = check(policy);
        assert_eq!(exit, i32::from(policy != "warn"), "{report}");
        assert!(
            report[if policy == "warn" {
                "warnings"
            } else {
                "failures"
            }]
            .to_string()
            .contains(".ael/kcl.mod")
        );
    }
    fs::write(root.join(CONFIG), r#"{"architecture":{"required":false}}"#).unwrap();
    assert!(config(root).is_err());
    fs::write(
        root.join(CONFIG),
        r#"{"architecture":{"waiver":{"reason":"No Swift extractor","reviewedBy":"owner"}}}"#,
    )
    .unwrap();
    fs::rename(root.join("main.go"), root.join("main.swift")).unwrap();
    let a = preview_architecture(root, &config(root).unwrap()).unwrap();
    assert_eq!(a["waiver"]["reviewedBy"], "owner");
    assert_eq!(a["gaps"], json!([]));
    fs::write(root.join("main.go"), "package main\n").unwrap();
    assert_eq!(check("strict").1, 1);
}

#[cfg(unix)]
#[test]
fn architecture_control_must_fail_at_injected_import() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for d in ["openspec/specs", ".ael"] {
        fs::create_dir_all(root.join(d)).unwrap();
    }
    fs::write(root.join("main.go"), "package main\n").unwrap();
    fs::write(root.join(".ael/kcl.mod"), "module").unwrap();
    fs::write(
        root.join(".ael/control.json"),
        r#"{"source":"main.go","import":"import _ \"demo/forbidden\""}"#,
    )
    .unwrap();
    let tool = fixture(
        root,
        r#"
if [ "$1" = contract ]; then
echo '{"corpus_status":"complete","items":[{"status":"ok","file":"main.go","contract":{"kind":"source","ownership":"owned","exists":true,"boundaries_enforced":true,"owners":["app"],"forbids":[{"target":"component.forbidden"}]}}]}'
exit 0
fi
diags='[]'
code=0
if grep -q demo/forbidden main.go && [ -f .ael/reject ]; then
  diags='[{"severity":"error","rule":"arch/forbidden-dep","message":"forbidden","loc":{"file":"main.go","line":2}}]'
  code=1
fi
echo '{"status":"evaluated","strict":true,"entities":1,"phases":{"spec_compile":"ran","static_graph":"ran","code_boundaries":"ran","drift_and_pins":"ran"},"diagnostics":'"$diags"'}'
exit "$code"
"#,
    );
    let check = || run("gate", root, &json!({"policy":"strict","ael-bin":tool})).unwrap();
    let (report, exit) = check();
    assert_eq!(exit, 1, "{report}");
    assert_eq!(report["architecture"]["negativeControl"], "failed");
    fs::write(root.join(".ael/reject"), "yes").unwrap();
    let (report, exit) = check();
    assert_eq!(exit, 0, "{report}");
    assert_eq!(read(root.join("main.go")).unwrap(), "package main\n");
}
#[test]
fn linters_required_in_gate() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let git = |args: &[&str]| {
        let ok = std::process::Command::new("git")
            .args([
                "-c",
                "user.name=T",
                "-c",
                "user.email=t@example.invalid",
                "-c",
                "commit.gpgSign=false",
            ])
            .args(args)
            .current_dir(root)
            .output()
            .unwrap()
            .status
            .success();
        assert!(ok, "git {args:?}");
    };
    fs::create_dir_all(root.join("openspec/specs")).unwrap();
    fs::create_dir(root.join("formal")).unwrap();
    fs::write(root.join("app.py"), "x = 1\n").unwrap();
    let required = r#"{"linters":{"required":true}}"#;
    fs::write(root.join(CONFIG), required).unwrap();
    git(&["init", "-q"]);
    git(&["add", "-A"]);
    git(&["commit", "-qm", "init"]);
    let gate = |policy: &str| {
        let opts = json!({"policy":policy,"skip-verify":true,"tool":"quint","base":"HEAD"});
        let (report, _) = run("gate", root, &opts).unwrap();
        let lint = |k: &str| {
            arr(&report[k])
                .iter()
                .filter(|m| s(m).starts_with("Linters:"))
                .map(|m| s(m).to_owned())
                .collect::<Vec<_>>()
        };
        (
            lint("failures"),
            lint("warnings"),
            report["linters"].clone(),
        )
    };
    let (failures, _, rows) = gate("strict");
    assert_eq!(rows[0]["status"], "missing");
    assert!(
        failures[0].contains("No linter set up for Python"),
        "{failures:?}"
    );
    let (failures, warnings, _) = gate("warn");
    assert!(failures.is_empty() && warnings.len() == 1, "{warnings:?}");
    // A waiver added in the same change is not approved by the base.
    let waived = r#"{"linters":{"required":true,"waivers":[{"language":"Python","reason":"Scripts only","reviewedBy":"owner"}]}}"#;
    fs::write(root.join(CONFIG), waived).unwrap();
    let (failures, _, _) = gate("strict");
    assert!(
        failures[0].contains("Python waiver is not approved at HEAD"),
        "{failures:?}"
    );
    git(&["commit", "-qam", "waive"]);
    assert!(gate("strict").0.is_empty());
    // An enforced linter needs no waiver.
    fs::write(root.join(CONFIG), required).unwrap();
    fs::create_dir_all(root.join(".github/workflows")).unwrap();
    fs::write(
        root.join(".github/workflows/ci.yml"),
        "steps:\n  - run: ruff check .\n",
    )
    .unwrap();
    let (failures, _, rows) = gate("strict");
    assert!(failures.is_empty(), "{failures:?}");
    assert_eq!(rows[0]["status"], "enforced");
    // Off by default.
    fs::write(root.join(CONFIG), "{}").unwrap();
    fs::remove_file(root.join(".github/workflows/ci.yml")).unwrap();
    assert_eq!(gate("strict").2, Value::Null);
    for bad in [
        r#"{"linters":{"required":"yes"}}"#,
        r#"{"linters":{"waivers":[{"language":"Python","reason":"x"}]}}"#,
        r#"{"linters":{"other":true}}"#,
    ] {
        fs::write(root.join(CONFIG), bad).unwrap();
        assert!(config(root).is_err(), "{bad}");
    }
}
#[test]
#[cfg(unix)]
fn tool_errors_are_shown() {
    let dir = project(
        "- Formal: quint formal/m.qnt safe\n- Formal: lemmascript sample.ts\n- Verify: test x",
    );
    let root = dir.path();
    fs::write(root.join("formal/m.qnt"), "module m {}\n").unwrap();
    fs::write(root.join("sample.ts"), "export const id = 1\n").unwrap();
    let message = |tool: &str, body: &str| {
        let bin = fixture(root, body);
        let opts = json!({"tool":tool,format!("{tool}-bin"):bin});
        let v = run("formal check", root, &opts).unwrap().0;
        let o = v["results"][0]["outcome"].clone();
        assert_eq!(o["status"], "error", "{v}");
        assert_eq!(v["results"][0]["ok"], false);
        s(&o["message"]).to_owned()
    };
    // A rejected model reports Quint's diagnostic, with colors, underlines and the root removed.
    let m = message(
        "quint",
        r#"printf '\n \033[31mError\033[0m [QNT409]: Conflicting names\n\n  at %s/formal/m.qnt:1:1\n  ^^^^\nerror: parsing failed\n' "$PWD" >&2
exit 1"#,
    );
    assert!(
        m.starts_with(
            "Quint did not report a result for safe (exit 1): Error [QNT409]: Conflicting names at "
        ),
        "{m}"
    );
    assert!(m.ends_with("formal/m.qnt:1:1 error: parsing failed"), "{m}");
    let m = message("quint", "exit 1");
    assert!(m.ends_with("(exit 1, no output)"), "{m}");
    let m = message("quint", "echo error: $(printf '%02000d' 0); exit 1");
    assert!(m.chars().count() < 700, "{m}");
    let m = message(
        "lemmascript",
        "echo 'error TS2304: Cannot find name foo' >&2; exit 2",
    );
    assert_eq!(
        m,
        "LemmaScript could not inspect the linked source (exit 2): error TS2304: Cannot find name foo"
    );
    // A tool that cannot start says so, and names its repair. It never reads as a model problem.
    for (tool, name) in [("quint", "Quint"), ("lemmascript", "LemmaScript")] {
        for body in [
            r#"exec "/nonexistent/tool" "$@""#,
            "echo 'code: MODULE_NOT_FOUND' >&2; exit 1",
        ] {
            let m = message(tool, body);
            assert!(
                m.starts_with(&format!("{name} is broken, so nothing was checked: ")),
                "{m}"
            );
            assert!(
                m.ends_with(&format!("`bash formal/install-tools.sh {tool}`")),
                "{m}"
            );
        }
        let m = message(tool, r#"exec "/nonexistent/tool" "$@""#);
        assert!(m.contains("/nonexistent/tool"), "{m}");
    }
    // A file the system refuses to start is broken too, not an unexplained result.
    fs::write(root.join("plain"), "not executable").unwrap();
    let opts = json!({"tool":"quint","quint-bin":root.join("plain")});
    let v = run("formal check", root, &opts).unwrap().0;
    let m = s(&v["results"][0]["outcome"]["message"]);
    assert!(
        m.starts_with("Quint is broken") && m.contains("ermission denied"),
        "{m}"
    );
}
#[test]
#[cfg(unix)]
fn architecture_control_keeps_python_projects() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for d in ["openspec/specs", ".ael", "scripts"] {
        fs::create_dir_all(root.join(d)).unwrap();
    }
    fs::write(root.join("scripts/server.py"), "x = 1\n").unwrap();
    fs::write(root.join(".ael/kcl.mod"), "module").unwrap();
    fs::write(
        root.join(".ael/control.json"),
        r#"{"source":"scripts/server.py","import":"from vault import lock"}"#,
    )
    .unwrap();
    // Like AEL, resolve a sibling import only inside a Python project.
    let tool = fixture(
        root,
        r#"
if [ "$1" = contract ]; then
echo '{"corpus_status":"complete","items":[{"status":"ok","file":"scripts/server.py","contract":{"kind":"source","ownership":"owned","exists":true,"boundaries_enforced":true,"owners":["server"],"forbids":[{"target":"component.vault"}]}}]}'
exit 0
fi
diags='[]'
code=0
if grep -q 'from vault' scripts/server.py && [ -f scripts/pyproject.toml ]; then
  diags='[{"severity":"error","rule":"arch/forbidden-dep","message":"forbidden","loc":{"file":"scripts/server.py","line":3}}]'
  code=1
fi
echo '{"status":"evaluated","strict":true,"entities":1,"phases":{"spec_compile":"ran","static_graph":"ran","code_boundaries":"ran","drift_and_pins":"ran"},"diagnostics":'"$diags"'}'
exit "$code"
"#,
    );
    let control = || {
        let opts = json!({"policy":"strict","ael-bin":tool});
        let (report, _) = run("gate", root, &opts).unwrap();
        report["architecture"]["negativeControl"].clone()
    };
    assert_eq!(control(), "failed");
    fs::write(
        root.join("scripts/pyproject.toml"),
        "[project]\nname = \"x\"\n",
    )
    .unwrap();
    assert_eq!(control(), "rejected forbidden import");
}

use super::*;
use std::{collections::BTreeSet, fs};

fn states(model: &str) -> Vec<V> {
    let mut states = vec![];
    for entry in fs::read_dir(format!("formal/traces/{model}")).unwrap() {
        let p = entry.unwrap().path();
        if !p.to_string_lossy().ends_with(".itf.json") {
            continue;
        }
        let data: V = serde_json::from_slice(&fs::read(p).unwrap()).unwrap();
        states.extend(data["states"].as_array().unwrap().iter().cloned());
    }
    assert!(!states.is_empty());
    states
}
#[test]
fn overlay_replay() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let main = root.join("openspec/specs/cap");
    let delta = root.join("openspec/changes/c/specs/cap");
    for d in [&main, &delta] {
        fs::create_dir_all(d).unwrap()
    }
    let cases = states("Overlay");
    assert!(cases.len() > 50);
    for state in cases {
        let section = |key: &str| {
            state[key]["#set"]
                .as_array()
                .unwrap()
                .iter()
                .map(|id| {
                    format!(
                        "### Requirement: {}\n- Formal: quint {key}.qnt p\n",
                        id.as_str().unwrap()
                    )
                })
                .collect::<String>()
        };
        fs::write(main.join("spec.md"), section("main")).unwrap();
        fs::write(
            delta.join("spec.md"),
            format!(
                "## MODIFIED Requirements\n{}## REMOVED Requirements\n{}",
                section("delta"),
                section("removed")
                    .lines()
                    .filter(|l| l.starts_with("###"))
                    .collect::<Vec<_>>()
                    .join("\n")
            ),
        )
        .unwrap();
        let result = spec::overlay(root, "c").unwrap();
        let mut actual = result["references"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                format!(
                    "{}:{}",
                    &r["requirementId"].as_str().unwrap()[4..],
                    if r["source"]["file"]
                        .as_str()
                        .unwrap()
                        .starts_with("openspec/changes/")
                    {
                        "change"
                    } else {
                        "main"
                    }
                )
            })
            .collect::<Vec<_>>();
        let mut expected = state["result"]["#set"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| {
                format!(
                    "{}:{}",
                    e["#tup"][0].as_str().unwrap(),
                    e["#tup"][1].as_str().unwrap()
                )
            })
            .collect::<Vec<_>>();
        actual.sort();
        expected.sort();
        assert_eq!(actual, expected, "{state}");
    }
}
#[test]
fn expected_outcomes() {
    let mut seen = BTreeSet::new();
    for st in states("Verdict") {
        let status = st["lastStatus"].as_str().unwrap();
        assert_eq!(
            st["lastOk"],
            verdict::matches(status, st["lastExpect"].as_str().unwrap())
        );
        seen.insert(status.to_owned());
    }
    for status in ["error", "timeout", "unavailable"] {
        assert!(seen.contains(status))
    }
}
#[test]
fn report_exit() {
    let mut empty = false;
    for st in states("Verdict") {
        let flags: Vec<bool> = serde_json::from_value(st["oks"].clone()).unwrap();
        empty |= flags.is_empty();
        assert_eq!(st["valid"], verdict::valid(&flags));
    }
    assert!(empty)
}
#[test]
fn outcome_matrix() {
    for (status, row) in [
        ("holds", [true, false]),
        ("fails", [false, true]),
        ("error", [false, false]),
        ("timeout", [false, false]),
        ("unavailable", [false, false]),
    ] {
        assert_eq!(row, ["holds", "fails"].map(|e| verdict::matches(status, e)))
    }
}
#[test]
fn run_matrix() {
    for n in 0..=3 {
        for mask in 0..1 << n {
            let flags = (0..n).map(|i| mask & (1 << i) != 0).collect::<Vec<_>>();
            assert_eq!(verdict::valid(&flags), mask > 0 && mask == (1 << n) - 1)
        }
    }
}
#[test]
fn policy_strictness() {
    for a in [false, true] {
        for b in [false, true] {
            for c in [false, true] {
                assert_eq!(
                    verdict::verify_failure_blocks_gate(a, b, c),
                    matches!((a, b, c), (_, true, _) | (true, false, false))
                );
                assert_eq!(
                    verdict::allow_coverage_gap(a, b, c),
                    (a, b, c) == (true, true, false)
                );
            }
        }
    }
}
#[test]
fn managed_instructions() {
    for st in states("ManagedRegion") {
        let count = |k: &str| st[k]["#bigint"].as_str().unwrap().parse::<usize>().unwrap();
        let notes = (0..count("userText"))
            .map(|i| format!("User note {i}."))
            .collect::<Vec<_>>();
        let mut blocks = notes.clone();
        for id in ["spec-workflow", "intent-workflow"]
            .into_iter()
            .take(count("legacy"))
            .chain(std::iter::repeat_n("formal-workflow", count("regions")))
        {
            blocks.push(format!(
                "<!-- specify:begin:{id} -->\nstale\n<!-- specify:end:{id} -->"
            ))
        }
        let out = install::agents_content(&blocks.join("\n\n"), "fresh").unwrap();
        assert_eq!(
            out.matches("<!-- specify:begin:formal-workflow -->")
                .count(),
            1
        );
        assert_eq!(
            out.matches("<!-- specify:end:formal-workflow -->").count(),
            1
        );
        for token in ["stale", "spec-workflow", "intent-workflow"] {
            assert!(!out.contains(token))
        }
        for note in notes {
            assert!(out.contains(&note))
        }
    }
}
fn args(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_owned).collect()
}
#[test]
fn guide_validation() {
    for bad in [
        "guide --invalid",
        "unrecognized",
        "guide fake --workflow design",
        "discover --deep --deep",
        "gate --jobs --quiet",
        "guide --workflow",
        "trace export --format yaml",
    ] {
        assert!(parse(&args(bad)).is_err(), "{bad}")
    }
    let manifest = guide::registry();
    let mut seen = BTreeSet::new();
    for cmd in guide::commands() {
        assert!(seen.insert(cmd["name"].as_str().unwrap()));
        for example in cmd["examples"].as_array().unwrap() {
            let args = args(example.as_str().unwrap());
            let (name, _, _) = parse(&args[1..]).unwrap_or_else(|e| panic!("{example}: {e}"));
            assert_eq!(cmd["name"], name);
        }
    }
    for (name, info) in manifest["backends"].as_object().unwrap() {
        for ex in info["examples"].as_array().unwrap() {
            assert_eq!(
                spec::formal(ex.as_str().unwrap().trim_start_matches("- Formal: ")).unwrap()["tool"],
                *name
            )
        }
    }
}
#[test]
fn guide_topics() {
    for item in guide::registry()["topics"].as_array().unwrap() {
        let args = vec![
            "guide".into(),
            item["topic"].as_str().unwrap().into(),
            "--format".into(),
            "json".into(),
        ];
        let report: V = serde_json::from_str(&cli(&args).unwrap().0).unwrap();
        assert_eq!(report["purpose"], item["purpose"]);
        assert!(report["steps"].as_array().unwrap().len() > 1);
    }
    assert!(cli(&args("guide verfiy")).is_err())
}
#[test]
fn agent_guidance() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("policy.rs"), "fn main() {}").unwrap();
    let data = guide::report(dir.path(), &json!({"workflow":"design"}), None).unwrap();
    assert!(
        data["inventory"]
            .as_array()
            .unwrap()
            .contains(&json!("policy.rs"))
    );
    assert!(data["guidance"].to_string().contains("--accept"));
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    assert!(guide::report(dir.path(), &json!({"workflow":"fake"}), None).is_err());
}
#[test]
fn parser_fences_bindings_and_invalid_links() {
    let doc = spec::scan(
        "Formal: ael .ael\n### Requirement: C# ###\n- Implementation: `./a b.rs`\n- Dependency: ../no.rs\n~~~\n- Formal: ael .ael\n~~~\n- **Verify:** test 'some test'\n- Formal: none (external I/O)",
        "cap",
        "file",
    );
    assert_eq!(doc["references"].as_array().unwrap().len(), 1);
    assert!(doc["references"][0]["error"].is_string());
    assert_eq!(doc["requirements"][0]["bindings"][0]["file"], "a b.rs");
    assert!(doc["requirements"][0]["bindingErrors"][0].is_string());
    assert_eq!(doc["verifies"][0]["test"], "some test");
    assert_eq!(doc["waivers"][0]["requirementId"], "cap/C#");
    for bad in [
        "quint a.qnt p max-steps=1",
        "quint a.qnt p temporal mode=simulate",
        "quint a.qnt p seed=1",
        "quint a.qnt p expect=holds expect=fails",
        "lean A.lean P challenge=./A.lean",
        "lean A.lean P expect=fails",
        "verus ../x.rs",
        "verus x.rs mutation=../bad.json",
        "ael .ael expect=fails",
        "lemmascript ../a.ts",
        "quint a p Formal: quint b p",
    ] {
        assert!(spec::formal(bad).is_err(), "{bad}")
    }
    assert_eq!(
        spec::formal("quint a.qnt p backend=apalache").unwrap()["maxSteps"],
        10
    )
}
#[test]
fn output_paths() {
    let data = json!({"a":[{"b":"sample"}]});
    assert_eq!(
        format_output(data.clone(), &json!({"fields":"a[0].b","format":"text"})),
        "sample"
    );
    assert_eq!(
        format_output(data, &json!({"fields":"missing,a[0].b","format":"ndjson"})),
        r#"{"a[0].b":"sample"}"#
    );
}
#[test]
fn waivers_replay() {
    use crate::checks::waivers::{Waiver, decide};
    let number = |v: &V| {
        v["#bigint"]
            .as_str()
            .map(|n| n.parse().unwrap())
            .or_else(|| v.as_i64())
            .unwrap()
    };
    let waiver = |reason: i64| -> Waiver { ("cap/Safety".into(), reason.to_string()) };
    let set = |reason: i64| -> BTreeSet<Waiver> {
        (reason != 0).then(|| waiver(reason)).into_iter().collect()
    };
    let (mut accepted, mut refused) = (0, 0);
    for state in states("Waivers") {
        let [target, proposed, approved] =
            ["target", "proposed", "approved"].map(|k| number(&state[k]));
        if proposed == 0 {
            continue;
        }
        let approvals = [("owner".to_owned(), set(approved))];
        let (verdict, by) = decide(&waiver(proposed), &set(target), &approvals);
        let expected = if proposed == target {
            "on-target"
        } else if proposed == approved {
            "approved"
        } else {
            "needs-approval"
        };
        assert_eq!(verdict, expected, "{state}");
        assert_eq!(by.is_some(), verdict == "approved");
        if verdict == "needs-approval" {
            refused += 1
        } else {
            accepted += 1
        }
    }
    assert!(accepted > 0 && refused > 0);
}

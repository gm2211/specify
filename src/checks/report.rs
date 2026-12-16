use super::*;
fn mark(ok: bool) -> &'static str {
    if ok { "✓" } else { "✗" }
}
fn column(c: &Value) -> &'static str {
    match s(&c["tool"]) {
        "verus" if c["mutation"].is_string() => "mutation",
        "verus" => "rust",
        "lemmascript" => "typescript",
        "ael" => "architecture",
        "quint" if c["expect"] == "fails" => "before",
        _ => "model",
    }
}
pub(super) fn matrix(scan: &Value, results: &[Value], verify: &[Value]) -> Vec<Value> {
    let mut seen = HashSet::new();
    arr(&scan["requirementIds"]).iter().filter(|id|seen.insert(s(id))).map(|id|{
let mut row=json!({"requirementId":id,"model":if own(&scan["waivers"],id).next().is_some(){"waived"}else{"-"},"before":"-","test":"-"});
if own(&scan["exemptions"],id).next().is_some(){row["test"]=json!("unverified");}
let mut counts=HashMap::<&str,(usize,usize)>::new();
for v in results.iter().chain(verify).filter(|v|v["requirementId"]==*id&&v["change"].is_null()){
let key=if v["matched"].is_number(){"test"}else{column(&v["check"])};
let (ok,total)=counts.entry(key).or_default();*total+=1;if v["ok"]==true{*ok+=1}
}
for(k,(ok,total))in counts{row[k]=json!(format!("{ok}/{total} {}",mark(ok==total)))}
row
}).collect()
}
fn describe(c: &Value) -> String {
    let f = s(&c["file"]);
    let p = s(&c["property"]);
    match s(&c["tool"]) {
        "" => "invalid Formal line".into(),
        "verus" if c["mutation"].is_string() => format!("verus {f} mutant {}", s(&c["mutation"])),
        "lean" if c["challenge"].is_string() => format!(
            "lean comparator {p}{}",
            c["witness"]
                .as_str()
                .map(|w| format!(" + {w}"))
                .unwrap_or_default()
        ),
        "lean" => format!("lean {p}"),
        "quint" => format!(
            "quint {p}{} ({}, {})",
            c["main"]
                .as_str()
                .map(|m| format!(" in {m}"))
                .unwrap_or_default(),
            s(&c["kind"]),
            if c["mode"] == "simulate" {
                "simulate"
            } else {
                s(&c["backend"])
            }
        ),
        tool => format!("{tool} {f}"),
    }
}
fn row(cells: &[&str]) -> String {
    format!(
        "| {} |",
        cells
            .iter()
            .map(|v| v.replace('|', "\\|"))
            .collect::<Vec<_>>()
            .join(" | ")
    )
}
pub(super) fn format(v: &Value) -> String {
    let gate = v["policy"].is_string();
    let results = arr(&v["results"]);
    let has = |t: &str| results.iter().any(|r| r["check"]["tool"] == t);
    let mut limits = vec![];
    if has("quint") || has("lean") {
        limits.push("Model results cover the linked properties only.")
    }
    if has("lemmascript") {
        limits.push("LemmaScript covers checked TypeScript contracts.")
    }
    if has("verus") {
        limits.push("Verus covers checked Rust contracts.")
    }
    if results.iter().any(|r| r["outcome"]["sandboxed"] == false) {
        limits.push("Local Lean comparison ran without sandboxing.")
    }
    if has("ael") || v["architecture"]["check"] == "holds" {
        limits.push("AEL checks declared architecture.")
    }
    if limits.is_empty() {
        limits.push("No model, Rust or architecture check ran.")
    } else {
        limits
            .push("These results do not certify the whole application or its English requirements.")
    }
    let boundary = limits.join(" ");
    let mut lines = vec![];
    if gate {
        if v["architecture"].is_object() {
            lines.push(architecture_summary(&v["architecture"]));
            lines.push(String::new());
        }
        let mut cols = vec![
            ("Requirement", "requirementId"),
            ("Model", "model"),
            ("Before model", "before"),
        ];
        if has("lemmascript") {
            cols.push(("LemmaScript (TypeScript)", "typescript"))
        }
        if results.iter().any(|r| r["check"]["mutation"].is_string()) {
            cols.push(("Verus mutant", "mutation"))
        }
        if has("verus") {
            cols.push(("Verus (Rust)", "rust"))
        }
        if has("ael") {
            cols.push(("AEL (architecture)", "architecture"))
        }
        cols.push(("Test", "test"));
        lines.push(row(&cols.iter().map(|x| x.0).collect::<Vec<_>>()));
        lines.push(row(&vec!["---"; cols.len()]));
        for e in arr(&v["matrix"]) {
            lines.push(row(&cols
                .iter()
                .map(|x| opt(e, x.1, "-"))
                .collect::<Vec<_>>()))
        }
    } else {
        lines.push(row(&["Requirement", "Check", "Expect", "Result", ""]));
        lines.push(row(&["---"; 5]));
        for r in results {
            lines.push(row(&[
                s(&r["requirementId"]),
                &describe(&r["check"]),
                opt(&r["check"], "expect", "-"),
                s(&r["outcome"]["status"]),
                mark(r["ok"] == true),
            ]))
        }
    }
    for (i, r) in results.iter().filter(|r| r["ok"] != true).enumerate() {
        if i == 0 {
            lines.push("\nNot as expected:".into())
        }
        let o = &r["outcome"];
        let c = &r["check"];
        let msg = if o["status"] == "holds" && c["expect"] == "fails" {
            if c["mutation"].is_string() {
                "Verus accepted the mutant"
            } else {
                "expected a counterexample, but the property holds; the \"before\" model no longer shows the bug"
            }
        } else {
            opt(
                o,
                "message",
                if o["status"] == "fails" {
                    "property does not hold"
                } else {
                    s(&o["status"])
                },
            )
        };
        lines.push(format!(
            "- {} ({}:{}): {msg}",
            s(&r["requirementId"]),
            s(&r["source"]["file"]),
            r["source"]["line"]
        ));
        if let Some(trace) = o["trace"].as_str().filter(|_| c["expect"] == "holds") {
            lines.push(format!("\n      {}\n", trace.replace('\n', "\n      ")))
        }
    }
    let waived = arr(&v["waivers"]).len();
    let count = format!("{}/{} checks as expected", v["totals"]["ok"], results.len());
    if gate {
        for (i, e) in arr(&v["evidence"]).iter().enumerate() {
            if i == 0 {
                lines.push("\nNative evidence".into())
            }
            lines.push(format!(
                "- {} · {} ({}) {} {}",
                s(&e["requirementId"]),
                s(&e["kind"]),
                s(&e["scope"]),
                mark(e["valid"] == true),
                s(&e["detail"])
            ))
        }
        let covered = arr(&v["lock"]["weakenings"])
            .iter()
            .filter(|w| w["covered"] == true)
            .count();
        if covered > 0 {
            lines.push(format!(
                "\n{covered} property changes are covered by an OpenSpec change proposal."
            ))
        }
        let policy = s(&v["policy"]);
        for k in ["failures", "warnings"] {
            let n = arr(&v[k]).len();
            if n == 0 {
                continue;
            }
            lines.push(if k == "failures" {
                format!("\nGate closed ({n}):")
            } else {
                format!("\nWarnings ({n}, policy {policy}):")
            });
            for m in arr(&v[k]) {
                lines.push(format!("- {}", s(m)))
            }
        }
        let mut total = if results.is_empty() {
            "no checks selected".into()
        } else {
            count
        };
        if !arr(&v["unverified"]).is_empty() {
            total += &format!(", {} unverified", arr(&v["unverified"]).len())
        }
        for (k, label) in [
            ("skippedChecks", "unchanged checks skipped"),
            ("cachedChecks", "reused from the cache"),
        ] {
            if v[k] != 0 {
                total += &format!(", {} {label}", v[k])
            }
        }
        lines.push(format!(
            "\nGate {}: {total}, {waived} waived, policy {policy}. {boundary}",
            if v["valid"] == true { "open" } else { "closed" }
        ));
    } else {
        let unlinked = arr(&v["unlinkedRequirementIds"]);
        if !unlinked.is_empty() {
            lines.push(format!(
                "\nRequirements without a Formal line ({}):",
                unlinked.len()
            ));
            for id in unlinked {
                lines.push(format!("- {}", s(id)))
            }
        }
        if waived > 0 {
            lines.push(format!(
                "\nRequirements waived with \"Formal: none\" ({waived})."
            ))
        }
        lines.push(if results.is_empty() {
            "\nNo Formal lines found under any OpenSpec requirement.".into()
        } else {
            format!("\n{count}. {boundary}")
        })
    }
    lines.join("\n")
}

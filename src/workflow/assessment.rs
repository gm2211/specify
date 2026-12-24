use super::*;

pub(super) fn build(
    root: &Path,
    o: &Value,
    report: &Value,
    inv: &Value,
    current: &BTreeMap<String, Value>,
) -> Res {
    let sample = if o.get("observations").is_some() {
        crate::actions::assess_sample(root, o)?.0
    } else if o.get("rules").is_some() {
        return Err("--rules requires --observations".into());
    } else {
        Value::Null
    };
    let mut opportunities = vec![];
    let mut rank = |priority: u8, target: &Value, action: &str| {
        opportunities.push(json!({"priority":priority,"target":target,"action":action}));
    };
    let check = &sample["conformance"];
    for failure in arr(&check["failures"]) {
        rank(
            1,
            failure,
            "Inspect rule and event mapping. Reproduce any violation through the caller with a passing control. Collect missing witnesses.",
        );
    }
    if check.is_null() {
        for gap in arr(&sample["discontinuities"]) {
            rank(
                1,
                gap,
                "Check trace ordering and missing transitions before inferring an invariant.",
            );
        }
    }
    // Agents read linter output, so a language without an enforced linter is a top gap.
    let lint_gaps = linters::linter_gaps(&inv["linters"]);
    for (row, gap) in arr(&inv["linters"])
        .iter()
        .filter(|r| r["status"] != "enforced")
        .zip(&lint_gaps)
    {
        rank(1, &json!(format!("{} linter", s(&row["language"]))), gap);
    }
    let mut seen = BTreeSet::new();
    for group in arr(&sample["observed"]["groups"]) {
        let id = s(&group["requirement"]);
        if current.contains_key(id) {
            seen.insert(id);
            if check.is_null() {
                rank(
                    2,
                    group,
                    "Review the event mapping against intent and compare with independent --rules. An ID match alone checks no behavior.",
                );
            }
        } else {
            rank(
                2,
                group,
                "Trace the operation to a caller. Confirm intent and challenge a proposed property with a contrasting case before linking it.",
            );
        }
    }
    for gap in arr(&report["backlog"]) {
        rank(
            if gap["priority"] == 1 { 2 } else { 4 },
            &gap["target"],
            s(&gap["review"]),
        );
    }
    let mut intended = vec![];
    let mut tests = vec![];
    let mut unsampled = vec![];
    for r in arr(&report["requirements"]) {
        let id = &r["id"];
        intended.push(json!({"id":id,"source":r["source"],"text":current[s(id)]["text"],"bindings":r["bindings"],"formal":r["formal"]}));
        tests.push(json!({"id":id,"results":r["tests"]}));
        if !seen.contains(s(id)) {
            unsampled.push(id);
            if !sample.is_null() {
                rank(
                    3,
                    id,
                    "Check whether this requirement is observable. Query a missing case or propose a measurement.",
                );
            }
        }
    }
    if let Some(lead) = arr(&inv["candidates"]).first() {
        rank(
            3,
            lead,
            "Confirm the property with independent intent. Exercise a boundary and a passing control through the production caller.",
        );
    }
    if sample.is_null() && inv["maturity"] != "empty" {
        rank(
            3,
            &inv["telemetry"]
                .get(0)
                .cloned()
                .unwrap_or(json!("production caller")),
            "Inspect authorized logs, metrics, traces and incidents. Export sanitized events for specify assess --observations events.jsonl or propose a measurement.",
        );
    }
    let (target, action) = match s(&inv["maturity"]) {
        "empty" => (
            json!("first behavior"),
            "Define one user goal, a passing scenario and a counterexample.",
        ),
        "mixed" | "formal" => (
            inv["proofs"][0].clone(),
            "Trace proof assumptions to every production caller. Challenge a bypass with a regression test.",
        ),
        "tested" => (
            inv["tests"][0].clone(),
            "Challenge a native assertion with a boundary case and link it to reviewed intent.",
        ),
        _ => (
            inv["sources"]
                .get(0)
                .cloned()
                .unwrap_or(json!("public API")),
            "Characterize a production path with contrasting examples. Keep intended behavior open.",
        ),
    };
    rank(
        if inv["maturity"] == "empty" && !sample.is_null() {
            4
        } else {
            3
        },
        &target,
        action,
    );
    opportunities.sort_by_key(|r| r["priority"].as_u64());
    Ok(json!({
        "maturity":inv["maturity"],"truncated":inv["truncated"],
        "linters":inv["linters"],
        "assets":{"tests":inv["tests"],"proofs":inv["proofs"],"reports":inv["reports"],"telemetryLeads":inv["telemetry"]},
        "coverage":{"unbound":report["unbound"],"unsampled":unsampled,"sampledIds":seen},
        "intended":intended,
        "inferred":{"repository":inv["candidates"],"sample":sample["candidates"]},
        "observed":sample["observed"],"discontinuities":sample["discontinuities"],
        "verified":{"conformance":check,"testReports":tests,"formalExecution":report["formalExecution"],"reportRevision":report["reportRevision"]},
        "opportunities":opportunities,
        "limits":"Only supplied events and rules were compared. Review coverage, freshness and caller mapping. No live queries or formal checks ran. Test report revision unverified."
    }))
}

pub(super) fn render(data: &Value) -> Value {
    let mut lines = vec![
        format!(
            "{} project · {} intended requirements · {} unbound sources · {} unsampled requirements",
            s(&data["maturity"]),
            arr(&data["intended"]).len(),
            arr(&data["coverage"]["unbound"]).len(),
            arr(&data["coverage"]["unsampled"]).len()
        ),
        format!(
            "Inferred: {} repository leads, {} sample candidates. Telemetry leads: {}.",
            arr(&data["inferred"]["repository"]).len(),
            arr(&data["inferred"]["sample"]).len(),
            arr(&data["assets"]["telemetryLeads"]).len()
        ),
    ];
    let lint: Vec<_> = arr(&data["linters"])
        .iter()
        .map(|r| format!("{} {}", s(&r["language"]), s(&r["status"])))
        .collect();
    if !lint.is_empty() {
        lines.push(format!("Linters: {}.", lint.join(", ")));
        let rules: Vec<_> = arr(&data["linters"])
            .iter()
            .filter(|r| !s(&r["rules"]).is_empty())
            .map(|r| format!("{} with {}", s(&r["language"]), s(&r["rules"])))
            .collect();
        if !rules.is_empty() {
            lines.push(format!(
                "Project rules: encode structural properties as AST lint rules. {}.",
                rules.join("; ")
            ));
        }
    }
    if data["truncated"] == true {
        lines.push("Partial inventory. Narrow the search with specify discover --area.".into());
    }
    let observed = &data["observed"];
    if observed.is_null() {
        lines.push("Observed: no sample supplied.".into());
    } else {
        lines.push(format!(
            "Observed: {} events, {} unlinked, {} timestamped.",
            observed["count"], observed["unlinked"], observed["timestamped"]
        ));
        if !observed["windowStart"].is_null() {
            lines.push(format!(
                "Unix bounds {} to {}.",
                observed["windowStart"], observed["windowEnd"]
            ));
        }
        lines.extend(vals(&observed["blindSpots"]).into_iter().map(String::from));
    }
    lines.push(format!(
        "Rule comparison: {}.",
        match data["verified"]["conformance"]["valid"].as_bool() {
            Some(true) => "sample passed",
            Some(false) => "failed",
            None => "not run",
        }
    ));
    for row in arr(&data["opportunities"]).iter().take(5) {
        let target = &row["target"];
        let label = if let Some(file) = target["file"].as_str() {
            format!("{}:{}", file, target["line"])
        } else if let Some(operation) = target["operation"].as_str() {
            format!(
                "{} ({})",
                operation,
                target["requirement"].as_str().unwrap_or("unlinked")
            )
        } else if let Some(text) = target.as_str() {
            text.to_owned()
        } else {
            target.to_string()
        };
        lines.push(format!(
            "P{} {} — {}",
            row["priority"],
            label,
            s(&row["action"])
        ));
    }
    lines.push(s(&data["limits"]).into());
    json!(lines.join("\n"))
}

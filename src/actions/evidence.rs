use super::*;
fn fields(v: &Value, label: &str) -> R<()> {
    if !v.as_object().is_some_and(|m| !m.is_empty()) {
        return Err(format!("{label} must be a nonempty JSON object"));
    }
    Ok(())
}
fn name<'a>(v: &'a Value, label: &str) -> R<&'a str> {
    let t = s(v);
    if t.trim() != t || t.is_empty() {
        return Err(format!("{label} must be a nonempty, trimmed string"));
    }
    Ok(t)
}
fn parse(data: &[u8], key: &str) -> R<Value> {
    let v: Value = serde_json::from_slice(data).map_err(|_| format!("Invalid JSON for {key}"))?;
    fields(&v, key)?;
    if v["version"] != 1 || arr(&v[key]).is_empty() {
        return Err(format!("Expected version 1 and nonempty {key}"));
    }
    let mut ids = HashSet::new();
    for row in arr(&v[key]) {
        fields(row, key)?;
        let id = name(&row["id"], "Mutation id")?;
        if !ids.insert(id) {
            return Err(format!("Duplicate {key} id: {id}"));
        }
    }
    Ok(v)
}
fn completed(v: &Value) -> Option<&Value> {
    if v["status"] == "completed" && v.as_object()?.len() == 2 {
        v.get("value")
    } else {
        None
    }
}
fn mutate(root: &Path, o: &Value) -> R<Vec<Value>> {
    let data = read(root, o["plan"].as_str().unwrap_or("formal/mutations.json"))?;
    let plan = parse(&data, "mutants")?;
    let mut inputs = json!({});
    if arr(&plan["inputs"]).is_empty() {
        return Err("Mutation plan needs at least one input".into());
    }
    for input in arr(&plan["inputs"]) {
        let path = name(input, "Mutation input")?;
        if inputs.get(path).is_some() {
            return Err("Duplicate mutation input".into());
        }
        inputs[path] = json!(sha(read(root, path)?));
    }
    let mutants = arr(&plan["mutants"]);
    for m in mutants {
        name(&m["requirement"], "Mutation requirement")?;
        name(&m["case"], "Mutation case")?;
        fields(&m["expected"], "Expected observation")?;
        fields(&m["violation"], "Violation")?;
        if m["expected"] == m["violation"] {
            return Err(format!(
                "Expected and forbidden observations coincide for {}",
                s(&m["id"])
            ));
        }
    }
    let report = parse(
        &read(
            root,
            o["report"].as_str().unwrap_or("reports/mutations.json"),
        )?,
        "results",
    )?;
    if report["planSha256"] != sha(data) || report["inputs"] != inputs {
        return Err("Stale mutation evidence: plan or input digest mismatch".into());
    }
    let mut rows = HashMap::new();
    for row in arr(&report["results"]) {
        let id = s(&row["id"]);
        if !mutants.iter().any(|m| m["id"] == id) {
            return Err(format!("Unplanned mutation: {id}"));
        }
        rows.insert(id, row);
    }
    let mut out = vec![];
    for m in mutants {
        if !o["requirement"].is_null() && m["requirement"] != o["requirement"] {
            continue;
        }
        let row = rows.get(s(&m["id"])).copied().unwrap_or(&Value::Null);
        let actual = completed(&row["mutant"]);
        let (status, msg) = if row["case"] != m["case"] {
            ("inconclusive", "Missing result for the required case")
        } else if completed(&row["baseline"]) != m.get("expected") {
            (
                "inconclusive",
                "Baseline failed or differed from the expected observation",
            )
        } else if actual == m.get("expected") {
            ("survived", "Mutation preserved the tested observation")
        } else if actual != m.get("violation") {
            (
                "inconclusive",
                "Mutant did not exhibit the predicted violation",
            )
        } else {
            ("killed", "")
        };
        let mut item =
            json!({"id":m["id"],"requirement":m["requirement"],"case":m["case"],"status":status});
        if !msg.is_empty() {
            item["message"] = json!(msg)
        }
        out.push(item);
    }
    if out.is_empty() {
        return Err(format!("No planned mutations for {}", s(&o["requirement"])));
    }
    Ok(out)
}
fn key(v: &Value) -> R<String> {
    if v.as_f64().is_some_and(|n| n.abs() > 9007199254740991.) {
        return Err("Use strings for numbers outside the safe JSON range".into());
    }
    if let Some(n) = v.as_f64().filter(|n| n.fract() == 0.) {
        return Ok((n as i64).to_string());
    }
    if let Some(a) = v.as_array() {
        return Ok(format!(
            "[{}]",
            a.iter().map(key).collect::<R<Vec<_>>>()?.join(",")
        ));
    }
    if let Some(m) = v.as_object() {
        let mut keys = m.keys().collect::<Vec<_>>();
        keys.sort();
        let mut parts = vec![];
        for k in keys {
            parts.push(format!("{}:{}", json!(k), key(&m[k])?))
        }
        return Ok(format!("{{{}}}", parts.join(",")));
    }
    Ok(v.to_string())
}
fn cases(
    rows: &Value,
    field: &str,
    ids: &HashSet<String>,
    selected: &Value,
) -> R<Vec<(String, Value)>> {
    let mut out = vec![];
    let mut seen = HashSet::new();
    for row in rows
        .as_array()
        .ok_or_else(|| format!("Expected a list of {field} cases"))?
    {
        let obj = row
            .as_object()
            .ok_or_else(|| format!("Expected a JSON object for {field}"))?;
        let req = s(&row["requirement"]);
        if !ids.contains(req) {
            return Err(format!("Unknown OpenSpec requirement: {req}"));
        }
        if obj.len() != 3 || !obj.contains_key(field) || !obj.contains_key("input") {
            return Err(format!(
                "Expected exactly requirement, input and {field} for {req}"
            ));
        }
        let id = key(&json!([req, row["input"]]))?;
        if !seen.insert(id.clone()) {
            return Err(format!("Duplicate {field} input: {id}"));
        }
        if selected.is_null() || selected == req {
            out.push((
                id,
                json!({"requirement":req,"input":row["input"],"output":row[field]}),
            ))
        }
    }
    Ok(out)
}
fn refine(root: &Path, o: &Value, result: &mut Value) -> R<()> {
    let contract = o["contract"].as_str().unwrap_or("formal/refinement.json");
    let report = o["report"].as_str().unwrap_or("reports/refinement.json");
    let bytes = read(root, contract)?;
    let spec: Value = serde_json::from_slice(&bytes).map_err(err)?;
    let observed: Value = serde_json::from_slice(&read(root, report)?).map_err(err)?;
    if spec["version"] != 1 || observed["version"] != 1 {
        return Err("Expected refinement format version 1".into());
    }
    if observed["contractSha256"] != sha(bytes) {
        return Err("Missing or stale contract SHA-256".into());
    }
    let files = observed["files"]
        .as_object()
        .ok_or("Expected a JSON object for files")?;
    let mut expected = vec![];
    for label in ["sources", "artifacts"] {
        let list = arr(&spec[label]);
        if list.is_empty() || list.iter().any(|v| s(v).trim().is_empty()) {
            return Err(format!("Expected a nonempty list of {label}"));
        }
        expected.extend(list.iter().map(s))
    }
    if files.len() != expected.len()
        || expected.iter().collect::<HashSet<_>>().len() != expected.len()
    {
        return Err("Source and artifact inventories must be complete and unique".into());
    }
    for file in expected {
        if files.get(file) != Some(&json!(sha(read(root, file)?))) {
            return Err(format!("Missing or stale SHA-256 for {file}"));
        }
    }
    let mut ids = HashSet::new();
    let mut add = |v: Value| ids.extend(arr(&v["requirementIds"]).iter().map(|r| s(r).to_owned()));
    add(crate::spec::parse(root)?);
    for change in crate::spec::changes(root) {
        add(crate::spec::overlay(root, &change)?);
    }
    let expected = cases(&spec["cases"], "expected", &ids, &o["requirement"])?;
    if expected.is_empty() {
        return Err(format!(
            "No approved cases for {}",
            o["requirement"].as_str().unwrap_or("this contract")
        ));
    }
    let actual = cases(&observed["observations"], "actual", &ids, &o["requirement"])?;
    let mut seen = HashSet::new();
    result["total"] = json!(expected.len());
    for (id, item) in &expected {
        let obs = actual.iter().find(|(k, _)| k == id).map(|(_, v)| v);
        let want = key(&item["output"])?;
        let got = obs.map(|v| key(&v["output"])).transpose()?;
        if got.as_ref() == Some(&want) {
            result["matched"] = json!(result["matched"].as_u64().unwrap() + 1);
            if seen.insert(s(&item["requirement"])) {
                result["witnesses"]
                    .as_array_mut()
                    .unwrap()
                    .push(obs.unwrap().clone())
            }
        } else {
            let mut ex = json!({"requirement":item["requirement"],"input":item["input"],"expected":item["output"]});
            if let Some(v) = obs {
                ex["actual"] = v["output"].clone()
            }
            result["counterexamples"].as_array_mut().unwrap().push(ex);
            let desc = got
                .map(|g| format!("observed {g}"))
                .unwrap_or_else(|| "missing observation".into());
            result["failures"]
                .as_array_mut()
                .unwrap()
                .push(json!(format!("{id} expected {want}, {desc}")));
        }
    }
    for (id, _) in actual {
        if !expected.iter().any(|(k, _)| k == &id) {
            result["failures"]
                .as_array_mut()
                .unwrap()
                .push(json!(format!("Undeclared input: {id}")))
        }
    }
    Ok(())
}
pub(super) fn run(cmd: &str, root: &Path, o: &Value) -> R<(Value, i32)> {
    let mut lines = vec![];
    let v = if cmd == "refine" {
        let mut v = json!({"scope":"finite-cases-only","valid":false,"matched":0,"total":0,"witnesses":[],"counterexamples":[],"failures":[]});
        if let Err(e) = refine(root, o, &mut v) {
            v["failures"].as_array_mut().unwrap().push(json!(e))
        }
        let valid = arr(&v["failures"]).is_empty();
        v["valid"] = json!(valid);
        lines.push(format!(
            "{} — {}/{} reviewed cases matched. Evidence covers these finite cases only.",
            if valid { "PASS" } else { "FAIL" },
            v["matched"],
            v["total"]
        ));
        lines.extend(arr(&v["failures"]).iter().map(|v| format!("- {}", s(v))));
        v
    } else {
        let mut v = json!({"scope":"mutation-evidence","valid":false,"results":[]});
        match mutate(root, o) {
            Err(e) => {
                v["message"] = json!(e);
                lines.push(e)
            }
            Ok(rows) => {
                let mut failed = vec![];
                for r in &rows {
                    lines.push(
                        ["requirement", "id", "case", "status", "message"]
                            .iter()
                            .filter_map(|&k| r[k].as_str())
                            .collect::<Vec<_>>()
                            .join(" | "),
                    );
                    if r["status"] != "killed" {
                        failed.push(format!("{} {}", s(&r["id"]), s(&r["status"])))
                    }
                }
                v["results"] = json!(rows);
                v["valid"] = json!(failed.is_empty());
                if !failed.is_empty() {
                    v["message"] = json!(failed.join(", "))
                }
            }
        }
        lines.push("Mutation evidence covers only the recorded cases.".into());
        v
    };
    let exit = i32::from(v["valid"] != true);
    Ok((if human(o) { json!(lines.join("\n")) } else { v }, exit))
}

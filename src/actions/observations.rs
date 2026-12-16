use super::*;
use serde_json::Map;
use std::collections::{BTreeMap, BTreeSet};
type Fields = Map<String, Value>;
fn object<'a>(v: &'a Value, at: &str) -> R<&'a Fields> {
    v.as_object()
        .ok_or_else(|| format!("Expected an object at {at}"))
}
fn parse(text: &str, at: &str) -> R<Value> {
    serde_json::from_str(text).map_err(|_| format!("Invalid JSON at {at}"))
}
fn subject(v: &Value, keys: &[&str], at: &str, allow_unlinked: bool) -> R<()> {
    for key in object(v, at)?.keys() {
        if !matches!(key.as_str(), "requirement" | "operation") && !keys.contains(&key.as_str()) {
            return Err(format!("Unexpected key {key} at {at}"));
        }
    }
    for key in ["requirement", "operation", "trace", "source"] {
        let optional =
            matches!(key, "trace" | "source") || (allow_unlinked && key == "requirement");
        if (!optional || v.get(key).is_some()) && s(&v[key]).trim().is_empty() {
            return Err(format!("Expected nonempty text at {at}.{key}"));
        }
    }
    Ok(())
}
fn fields(v: &Value, at: &str, pattern: &Regex, prefix: &str) -> R<Fields> {
    let mut out = Fields::new();
    for (k, x) in object(v, at)? {
        if !pattern.is_match(k) {
            return Err(format!("Invalid field {k} at {at}"));
        }
        let val = if let Some(n) = x
            .as_f64()
            .filter(|n| n.fract() == 0. && n.abs() <= 9007199254740991.)
        {
            json!(n as i64)
        } else if x.is_null() || x.is_string() || x.is_boolean() {
            x.clone()
        } else {
            return Err(format!(
                "Expected string, safe integer, boolean or null at {at}.{k}"
            ));
        };
        out.insert(format!("{prefix}{k}"), val);
    }
    Ok(out)
}
struct Event {
    requirement: Option<String>,
    source: Option<String>,
    observed_at: Option<u64>,
    operation: String,
    line: usize,
    trace: String,
    given: Fields,
    observed: Fields,
}
fn events(root: &Path, file: &str, o: &Value, allow_unlinked: bool) -> R<Vec<Event>> {
    let mut rows = vec![];
    let pattern = Regex::new(r"^[a-zA-Z_][a-zA-Z0-9_-]*$").unwrap();
    for (i, text) in String::from_utf8_lossy(&read(root, file)?)
        .lines()
        .enumerate()
    {
        if text.trim().is_empty() {
            continue;
        }
        let line = i + 1;
        let at = format!("{file}:{line}");
        let v = parse(text, &at)?;
        subject(
            &v,
            &[
                "trace",
                "input",
                "output",
                "before",
                "after",
                "source",
                "observedAt",
            ],
            &at,
            allow_unlinked,
        )?;
        let observed_at = v
            .get("observedAt")
            .map(|x| {
                x.as_u64()
                    .filter(|&n| n <= 9_007_199_254_740_991)
                    .ok_or_else(|| {
                        format!(
                            "Expected nonnegative Unix seconds as a safe integer at {at}.observedAt"
                        )
                    })
            })
            .transpose()?;
        let mut given = fields(&v["input"], &at, &pattern, "input.")?;
        let mut observed = fields(&v["output"], &at, &pattern, "output.")?;
        if ["before", "after", "trace"]
            .iter()
            .any(|&k| v.get(k).is_some())
        {
            let before = fields(&v["before"], &format!("{at}.before"), &pattern, "before.")?;
            let after = fields(&v["after"], &format!("{at}.after"), &pattern, "after.")?;
            if before.is_empty() || after.is_empty() {
                return Err(format!("Expected nonempty before and after at {at}"));
            }
            given.extend(before);
            observed.extend(after);
        } else if observed.is_empty() {
            return Err(format!("Expected an observation at {at}"));
        }
        if o["requirement"].is_null() || o["requirement"] == v["requirement"] {
            rows.push(Event {
                requirement: v["requirement"].as_str().map(String::from),
                source: v["source"].as_str().map(String::from),
                observed_at,
                operation: s(&v["operation"]).into(),
                line,
                trace: s(&v["trace"]).into(),
                given,
                observed,
            })
        }
    }
    Ok(rows)
}
fn sample(rows: &[Event]) -> Value {
    let mut groups = BTreeMap::new();
    let mut sources = BTreeSet::new();
    let times = rows.iter().filter_map(|r| r.observed_at);
    let timestamped = times.clone().count();
    let mut blind_spots = vec![
        "Only supplied events are visible. Sampling and instrumentation coverage are unknown.",
    ];
    if timestamped < rows.len() {
        blind_spots
            .push("Some events lack timestamps. Check freshness before drawing conclusions.");
    }
    if rows.iter().any(|r| r.source.is_none()) {
        blind_spots.push("Some events lack a source label.");
    }
    for r in rows {
        *groups
            .entry((&r.requirement, &r.operation))
            .or_insert(0usize) += 1;
        if let Some(source) = &r.source {
            sources.insert(source);
        }
    }
    let groups = groups.into_iter().map(|((requirement, operation), count)| {
        json!({"requirement":requirement, "operation":operation, "count":count})
    }).collect::<Vec<_>>();
    json!({
        "count": rows.len(),
        "unlinked": rows.iter().filter(|r| r.requirement.is_none()).count(),
        "groups": groups,
        "sources": sources,
        "timestamped": timestamped,
        "windowStart": times.clone().min(),
        "windowEnd": times.max(),
        "blindSpots": blind_spots,
    })
}
fn continuity(rows: &[Event]) -> Vec<Value> {
    let mut prev = HashMap::new();
    let mut out = vec![];
    for r in rows {
        if r.trace.is_empty() {
            continue;
        }
        let Some(p) = prev.insert((&r.requirement, &r.trace), r) else {
            continue;
        };
        let after = p
            .observed
            .iter()
            .filter_map(|(k, v)| k.strip_prefix("after.").map(|name| (name, v)))
            .collect::<HashMap<_, _>>();
        let before = r
            .given
            .iter()
            .filter_map(|(k, v)| k.strip_prefix("before.").map(|name| (name, v)))
            .collect::<HashMap<_, _>>();
        if after != before {
            out.push(json!({"line":r.line,"message":format!("State differs from trace predecessor on line {}",p.line)}))
        }
    }
    out
}
fn infer(rows: &[Event]) -> Vec<Value> {
    let mut groups: Vec<Vec<&Event>> = vec![];
    for r in rows {
        if let Some(g) = groups
            .iter_mut()
            .find(|g| g[0].operation == r.operation && g[0].requirement == r.requirement)
        {
            g.push(r)
        } else {
            groups.push(vec![r])
        }
    }
    let mut out = vec![];
    for g in groups {
        let first = g[0];
        let mut inputs = first.given.keys().collect::<Vec<_>>();
        inputs.sort();
        let mut outputs = first.observed.keys().collect::<Vec<_>>();
        outputs.sort();
        for i in inputs {
            if g.iter().any(|r| !r.given.contains_key(i)) {
                continue;
            }
            let mut buckets: Vec<Vec<&Event>> = vec![];
            for &r in &g {
                if let Some(b) = buckets.iter_mut().find(|b| b[0].given[i] == r.given[i]) {
                    b.push(r)
                } else {
                    buckets.push(vec![r])
                }
            }
            if buckets.len() < 2 {
                continue;
            }
            for &k in &outputs {
                if g.iter().any(|r| !r.observed.contains_key(k)) {
                    continue;
                }
                let base = json!({"requirement":first.requirement,"operation":first.operation,"total":g.len()});
                if g.iter().all(|r| r.observed[k] == r.given[i]) {
                    let mut c = base;
                    c["same"] = json!({(k):i});
                    c["support"] = json!(g.len());
                    out.push(c);
                    continue;
                }
                if g.iter().all(|r| r.observed[k] == first.observed[k]) {
                    continue;
                }
                for b in &buckets {
                    if b.iter().all(|r| r.given == b[0].given)
                        || b.iter().any(|r| r.observed[k] != b[0].observed[k])
                    {
                        continue;
                    }
                    let mut c = base.clone();
                    c["when"] = json!({(i):b[0].given[i]});
                    c["expect"] = json!({(k):b[0].observed[k]});
                    c["support"] = json!(b.len());
                    out.push(c);
                }
            }
        }
    }
    out
}
fn conform(root: &Path, file: &str, rows: &[Event], o: &Value) -> R<Value> {
    let rules = parse(&String::from_utf8_lossy(&read(root, file)?), file)?;
    let claims = rules
        .as_array()
        .ok_or_else(|| format!("Expected an array of conformance rules in {file}"))?;
    let given = Regex::new(r"^(input|before)\.[a-zA-Z_][a-zA-Z0-9_-]*$").unwrap();
    let observed = Regex::new(r"^(output|after)\.[a-zA-Z_][a-zA-Z0-9_-]*$").unwrap();
    let mut failures = continuity(rows);
    let mut covered = HashSet::new();
    let mut witnesses = vec![0; claims.len()];
    let mut requirements = vec![];
    for r in rows {
        let req = r.requirement.as_deref().ok_or("Missing requirement")?;
        if !requirements.contains(&req) {
            requirements.push(req)
        }
    }
    if rows.is_empty() {
        failures.push(json!({"message":"No observations selected"}))
    }
    for (index, v) in claims.iter().enumerate() {
        let rule = index + 1;
        let at = format!("{file} rule {rule}");
        subject(v, &["when", "expect", "forbid", "same"], &at, false)?;
        let part = |k: &str, p: &Regex| {
            fields(v.get(k).unwrap_or(&json!({})), &format!("{at}.{k}"), p, "")
        };
        let when = part("when", &given)?;
        let expect = part("expect", &observed)?;
        let forbid = part("forbid", &observed)?;
        let same = part("same", &observed)?;
        if expect.is_empty() && forbid.is_empty() && same.is_empty() {
            return Err(format!("Expected at least one assertion at {at}"));
        }
        if same.values().any(|v| !given.is_match(s(v))) {
            return Err(format!("Expected input or before references at {at}.same"));
        }
        if !o["requirement"].is_null() && o["requirement"] != v["requirement"] {
            continue;
        }
        let req = s(&v["requirement"]);
        let op = s(&v["operation"]);
        if !requirements.contains(&req) {
            requirements.push(req)
        }
        for r in rows {
            if r.requirement.as_deref() != Some(req) || r.operation != op {
                continue;
            }
            let mut fail = |message: String| {
                failures.push(json!({"line":r.line,"rule":rule,"message":message}))
            };
            if let Some(k) = when.keys().find(|&k| !r.given.contains_key(k)) {
                fail(format!("Missing premise field {k}"));
                continue;
            }
            if when.iter().any(|(k, val)| &r.given[k] != val) {
                continue;
            }
            covered.insert(r.line);
            witnesses[index] += 1;
            for (k, x) in &expect {
                if r.observed.get(k) != Some(x) {
                    fail(format!(
                        "{k} expected {x}, got {}",
                        r.observed
                            .get(k)
                            .map(err)
                            .unwrap_or_else(|| "undefined".into())
                    ))
                }
            }
            for (k, x) in &forbid {
                match r.observed.get(k) {
                    None => fail(format!("Missing {k}")),
                    Some(y) if x == y => fail(format!("{k} has forbidden value {x}")),
                    _ => {}
                }
            }
            for (k, x) in &same {
                if !r.given.contains_key(s(x)) || r.observed.get(k) != r.given.get(s(x)) {
                    fail(format!("{k} must equal {}", s(x)))
                }
            }
        }
        if witnesses[index] == 0 {
            failures.push(json!({"rule":rule,"message":format!("No witness for {req} / {op}")}))
        }
    }
    for r in rows {
        if !covered.contains(&r.line) {
            failures.push(json!({"line":r.line,"message":format!("No applicable rule for {} / {}",r.requirement.as_deref().unwrap_or_default(),r.operation)}))
        }
    }
    Ok(
        json!({"scope":"observed-traces-only","valid":failures.is_empty(),"checked":rows.len(),"requirements":requirements,"witnesses":witnesses,"failures":failures}),
    )
}
fn discovery(rows: &[Event]) -> Value {
    json!({"scope":"advisory","checked":rows.len(),"candidates":infer(rows),"discontinuities":continuity(rows)})
}

pub(crate) fn assess_sample(root: &Path, o: &Value) -> R<(Value, i32)> {
    let rules = o.get("rules").filter(|v| !v.is_null());
    let rows = events(root, s(&o["observations"]), o, rules.is_none())?;
    if rows.is_empty() && rules.is_none() {
        return Err("No observations selected".into());
    }
    let mut report = discovery(&rows);
    report["observed"] = sample(&rows);
    report["conformance"] = match rules {
        Some(file) => conform(root, s(file), &rows, o)?,
        None => Value::Null,
    };
    let code = i32::from(report["conformance"]["valid"] == false);
    Ok((report, code))
}

pub(super) fn run(cmd: &str, root: &Path, o: &Value) -> R<(Value, i32)> {
    let file = s(&o["observations"]);
    let rules = s(&o["rules"]);
    if cmd == "conform" && (file.is_empty() || rules.is_empty()) {
        return Err("conform needs --observations and --rules".into());
    }
    if file.is_empty() {
        return Err("discover needs --observations".into());
    }
    let rows = events(root, file, o, cmd == "discover")?;
    let n = rows.len();
    let mut lines = vec![];
    let mut v = if cmd == "discover" {
        if n == 0 {
            return Err("No observations selected".into());
        }
        let report = discovery(&rows);
        let candidates = arr(&report["candidates"]);
        let gaps = arr(&report["discontinuities"]);
        lines.push(format!("Advisory candidates from {n} observations. Review against independent intent before adoption."));
        for c in candidates {
            let mut rule = c.clone();
            for k in ["total", "support"] {
                rule.as_object_mut().unwrap().shift_remove(k);
            }
            lines.push(format!("{}/{} events · {rule}", c["support"], c["total"]))
        }
        for g in gaps {
            lines.push(format!(
                "Discontinuity on line {} — {}",
                g["line"],
                s(&g["message"])
            ))
        }
        if candidates.is_empty() {
            lines.push("No supported relationships discovered.".into())
        }
        report
    } else {
        let v = conform(root, rules, &rows, o)?;
        lines.push(format!(
            "{} on {n} observations. Only recorded executions are covered.",
            if v["valid"] == true {
                "Passed"
            } else {
                "Failed"
            }
        ));
        for f in arr(&v["failures"]) {
            let mut msg = String::new();
            for k in ["line", "rule"] {
                if let Some(num) = f.get(k) {
                    msg += &format!("{k} {num} — ")
                }
            }
            lines.push(msg + s(&f["message"]))
        }
        v
    };
    let observed = sample(&rows);
    if human(o) {
        lines.push(format!(
            "Unlinked: {} · sources: {} · timestamps: {}/{n} · Unix seconds: {} to {}",
            observed["unlinked"],
            observed["sources"],
            observed["timestamped"],
            observed["windowStart"],
            observed["windowEnd"]
        ));
        for g in arr(&observed["groups"]) {
            lines.push(format!(
                "{} / {} · {} events",
                g["requirement"].as_str().unwrap_or("(unlinked)"),
                g["operation"],
                g["count"]
            ));
        }
        lines.extend(arr(&observed["blindSpots"]).iter().map(|x| s(x).to_owned()));
    }
    v["observed"] = observed;
    let code = i32::from(v["valid"] == false);
    Ok((if human(o) { json!(lines.join("\n")) } else { v }, code))
}

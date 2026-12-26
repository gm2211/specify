use super::*;
use finding::prompts;
const LOCK: &str = "formal/specify.lock";
fn start(root: &Path, o: &Value) -> Res<(Value, i32)> {
    let config = crate::install::project_file(root, "formal/specify.json")?;
    let fresh = !config.exists();
    let placeholder = crate::install::project_file(root, "openspec/specs/.gitkeep")?;
    let lock = crate::install::project_file(root, LOCK)?;
    let baseline_file = crate::install::project_file(root, BASELINE)?;
    let inv = inventory(root);
    let mut options = o.clone();
    options["policy"] = json!(if inv["existing"] == true
        || root.join("openspec").exists()
        || inv["truncated"] == true
        || discover(root, &json!({}))?["truncated"] == true
    {
        "incremental"
    } else {
        "strict"
    });
    let (mut result, code) =
        crate::install::run("init", root, &options, crate::setup_inputs(root)?)?;
    if code != 0 {
        return Ok((result, code));
    }
    if o["skip-openspec"] != true {
        let dir = placeholder.parent().unwrap();
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        if fs::read_dir(dir)
            .map_err(|e| e.to_string())?
            .next()
            .is_none()
        {
            fs::File::create_new(placeholder).map_err(|e| e.to_string())?;
        }
    }
    result["adoption"] = if !fresh {
        json!({"preserved":true})
    } else {
        let debt = if baseline_file.exists() {
            Value::Null
        } else {
            baseline(root, false)?
        };
        if !lock.exists() {
            let value = checks::build_lock(root, &scan(root, None)?)?;
            fs::File::create_new(&lock)
                .and_then(|mut file| writeln!(file, "{value:#}"))
                .map_err(|e| e.to_string())?;
        }
        json!({
            "maturity": inv["maturity"],
            "baseline": BASELINE,
            "unbound": debt["sources"].as_object().map_or(0,|v|v.len()),
            "gaps": debt["findings"].as_object().map_or(0,|v|v.len()),
            "reportsToReview": inv["reports"],
            "next": "specify status"
        })
    };
    result["next"] = json!(crate::install::ASSESS_NEXT);
    Ok((result, code))
}
fn links(c: &Value) -> Vec<(&str, &str)> {
    let mut list = vec![];
    for b in arr(&c["bindings"]) {
        list.push((s(&b["kind"]), s(&b["file"])));
        if let Some(p) = b["report"].as_str() {
            list.push(("report", p))
        }
    }
    for check in arr(&c["formal"]) {
        if let Some(f) = check["file"].as_str() {
            list.push((s(&check["tool"]), f))
        }
        for k in ["mutation", "challenge"] {
            if let Some(f) = check[k].as_str() {
                list.push((k, f))
            }
        }
    }
    list
}
fn deps(c: &Value) -> Vec<&str> {
    let mut seen = HashSet::new();
    links(c)
        .into_iter()
        .map(|(_, f)| f)
        .filter(|f| seen.insert(*f))
        .collect()
}
fn records(scan: &Value) -> BTreeMap<String, Value> {
    let mut map = BTreeMap::new();
    for r in arr(&scan["requirements"]) {
        let id = &r["requirementId"];
        let mut v = content(scan, r);
        v["source"] = r["source"].clone();
        v["invalid"] = json!({
            "formal": own(&scan["references"],id).any(|r|r.get("error").is_some()),
            "verify": own(&scan["verifies"],id).any(|r|r.get("error").is_some()),
            "evidence": !arr(&r["bindingErrors"]).is_empty()
        });
        map.insert(s(id).into(), v);
    }
    map
}
fn previous(root: &Path, sha: &str) -> Res<BTreeMap<String, Value>> {
    let mut old = BTreeMap::new();
    for row in git(root, &["ls-tree", "-r", "-z", sha, "--", "openspec/specs"])
        .ok_or("Git could not read the comparison.")?
        .split_terminator('\0')
    {
        if !row.starts_with("100") {
            continue;
        }
        let Some((_, f)) = row.split_once('\t') else {
            continue;
        };
        if !f.ends_with("/spec.md") {
            continue;
        }
        let cap = f
            .strip_prefix("openspec/specs/")
            .and_then(|f| f.strip_suffix("/spec.md"))
            .unwrap_or(".");
        let text = git(root, &["show", &format!("{sha}:./{f}")])
            .ok_or("Git could not read the base OpenSpec specs.")?;
        old.extend(records(&spec::scan(&text, cap, f)))
    }
    Ok(old)
}
fn delta(id: &str, a: &Value, b: &Value) -> Option<Value> {
    let (kind, file, weakened) = if a.is_null() {
        ("added", &b["source"]["file"], false)
    } else if b.is_null() {
        ("removed", &a["source"]["file"], true)
    } else {
        if ["text", "bindings", "tests", "formal", "waivers"]
            .iter()
            .all(|k| a[k] == b[k])
        {
            return None;
        }
        (
            "modified",
            &b["source"]["file"],
            ["bindings", "tests", "formal"]
                .iter()
                .any(|k| arr(&a[k]).iter().any(|item| !arr(&b[k]).contains(item))),
        )
    };
    Some(json!({"id":id,"kind":kind,"file":file,"weakened":weakened,"previousFiles":deps(a)}))
}
// Preserve declaration order for formal checks and evidence. File lists are
// canonicalized independently to keep the diagnostics stable after reordering.
fn drift_links(c: &Value) -> Vec<(&str, &str)> {
    let mut items = links(c);
    items.sort_by_key(|&(kind, file)| match kind {
        "Implementation" => (2, file),
        "Test-source" => (3, file),
        "Caller" | "Decision" | "Dependency" | "Evidence" | "report" => (1, ""),
        _ => (0, ""),
    });
    items
}
fn drift_changes(root: &Path, a: &Value, b: &Value, files: &HashSet<String>) -> Vec<Value> {
    let mut changes = vec![];
    let mut add = |kind: &str, path: &str, bad: bool| {
        let item = json!({"kind":kind,"severity":if bad{"mismatch"}else{"review"},"path":path});
        if !changes.contains(&item) {
            changes.push(item)
        }
    };
    let file = s(&b["source"]["file"]);
    if a.is_null() {
        add("requirement-added", file, false)
    } else if b.is_null() {
        add("requirement-removed", s(&a["source"]["file"]), false)
    } else {
        let items = |v: &Value, k: &str| {
            let mut result: Vec<_> = match k {
                "text" => vec![v[k].to_string()],
                "formal" => arr(&v[k])
                    .iter()
                    .chain(arr(&v["waivers"]))
                    .map(ToString::to_string)
                    .collect(),
                "tests" => arr(&v[k]).iter().map(ToString::to_string).collect(),
                _ => arr(&v["bindings"])
                    .iter()
                    .filter(|item| {
                        if k == "evidence" {
                            !matches!(s(&item["kind"]), "Implementation" | "Test-source")
                        } else {
                            item["kind"] == k
                        }
                    })
                    .map(ToString::to_string)
                    .collect(),
            };
            result.sort();
            result
        };
        for (k, kind) in [
            ("evidence", "evidence-link-changed"),
            ("text", "requirement-text-changed"),
            ("formal", "formal-changed"),
            ("tests", "verify-changed"),
            ("Implementation", "implementation-link-changed"),
            ("Test-source", "test-file-link-changed"),
        ] {
            if items(a, k) != items(b, k) {
                add(kind, file, false)
            }
        }
    }
    for k in ["evidence", "formal", "verify"] {
        if b["invalid"][k] == true {
            add(&format!("{k}-invalid"), file, true)
        }
    }
    for (kind, path) in drift_links(b) {
        let typ = location(root, path);
        if typ != if kind == "ael" { "directory" } else { "file" } {
            let invalid = path
                .split('/')
                .any(|p| p == ".." || p.eq_ignore_ascii_case(".git"))
                || path.starts_with('/')
                || path.contains('\\');
            add(
                if typ == "missing" {
                    "linked-path-missing"
                } else {
                    "linked-path-invalid"
                },
                if invalid { file } else { path },
                true,
            )
        }
    }
    for (k, f) in drift_links(a).into_iter().chain(drift_links(b)) {
        let kind = match k {
            "Implementation" => "implementation-file-changed",
            "Test-source" => "test-file-changed",
            "Caller" | "Dependency" | "Evidence" | "Decision" | "report" => "evidence-file-changed",
            _ => "formal-file-changed",
        };
        let normalized_file = normalized(f);
        let f = normalized_file.as_deref().unwrap_or(f);
        if files.contains(f) {
            add(kind, f, false)
        }
        if k == "ael" {
            for x in files.iter().collect::<BTreeSet<_>>() {
                if x.starts_with(&format!("{f}/")) {
                    add(kind, x, false)
                }
            }
        }
    }
    changes
}
fn paths_for<'a>(r: &'a Value, kind: &str) -> Vec<&'a str> {
    let mut v: Vec<_> = arr(&r["bindings"])
        .iter()
        .filter(|b| b["kind"] == kind)
        .map(|b| s(&b["file"]))
        .filter(|f| {
            !f.starts_with('/')
                && !f.contains('\\')
                && !f
                    .split('/')
                    .any(|p| p == ".." || p.eq_ignore_ascii_case(".git"))
        })
        .collect();
    v.sort();
    v
}
fn status(scan: &Value, tests: &[Value], policy: &[Value], o: &Value) -> Vec<Value> {
    arr(&scan["requirements"])
        .iter()
        .filter(|r| o["requirement"].is_null() || r["requirementId"] == o["requirement"])
        .map(|r| {
            let id = &r["requirementId"];
            let implementation = paths_for(r, "Implementation");
            let sources = paths_for(r, "Test-source");
            let tests: Vec<_> = tests.iter().filter(|t| t["requirementId"] == *id).collect();
            let links = own(&scan["references"], id).collect::<Vec<_>>();
            let mut gaps: Vec<_> = policy
                .iter()
                .filter(|p| p["requirementId"] == *id)
                .map(|p| s(&p["message"]))
                .collect();
            for (cond, message) in [
                (implementation.is_empty(), "Trace production caller"),
                (sources.is_empty(), "Identify native test source"),
                (tests.is_empty(), "Add native regression"),
                (
                    links.iter().any(|l| l.get("error").is_some()),
                    "Repair invalid formal declaration",
                ),
            ] {
                if cond {
                    gaps.push(message)
                }
            }
            json!({"requirementId": id,
    "source": r["source"],
    "text": r["text"],
    "implementation": implementation,
    "testSources": sources,
    "tests": tests,
    "links": links,
    "waivers": own(&scan["waivers"],id).collect::<Vec<_>>(),
    "unverified": own(&scan["exemptions"],id).collect::<Vec<_>>(),
    "gaps": gaps})
        })
        .collect()
}
struct AdoptionContext<'a> {
    root: &'a Path,
    inv: &'a Value,
    edits: &'a HashSet<String>,
    selected: Option<&'a str>,
    tests: &'a [Value],
    policy: &'a [Value],
    reports: &'a [Value],
}
fn adoption_row(context: AdoptionContext<'_>, id: &str, c: &Value, delta: &Value) -> Value {
    let AdoptionContext {
        root,
        inv,
        edits,
        selected,
        tests,
        policy,
        reports,
    } = context;
    let paths = deps(c);
    let mut callers = vec![];
    let mut imports = vec![];
    for edge in arr(&inv["imports"]) {
        let (from, to) = (s(&edge["from"]), s(&edge["to"]));
        let (a, b) = (paths.contains(&from), paths.contains(&to));
        if a && !b && !imports.contains(&to) {
            imports.push(to)
        }
        if b && !a && !callers.contains(&from) {
            callers.push(from)
        }
    }
    let mut affected = vec![];
    for f in paths
        .iter()
        .copied()
        .chain(vals(&delta["previousFiles"]))
        .chain(callers.iter().copied())
        .chain(imports.iter().copied())
    {
        if (edits.contains(f) || f == ".ael" && edits.iter().any(|f| f.starts_with(".ael/")))
            && !affected.contains(&f)
        {
            affected.push(f)
        }
    }
    let file = s(&c["source"]["file"]);
    if selected == Some(file) || selected.is_none() && !delta.is_null() {
        affected.push(file)
    }
    let missing: Vec<_> = paths
        .iter()
        .filter(|&&f| !(local(root, f) || f == ".ael" && root.join(f).exists()))
        .collect();
    let evidence: Vec<_> = tests.iter().filter(|t| t["requirementId"] == id).collect();
    let gaps: Vec<_> = policy
        .iter()
        .filter(|p| p["requirementId"] == id)
        .map(|p| s(&p["rule"]))
        .collect();
    let mut signals = Vec::new();
    if !delta.is_null() {
        signals.push(if delta["weakened"] == true {
            "removed or replaced evidence".into()
        } else {
            format!("requirement {}", s(&delta["kind"]))
        })
    }
    let modified = affected.iter().any(|&f| f != file);
    let mtime = |f: &str| root.join(f).metadata().ok()?.modified().ok();
    let latest = paths
        .iter()
        .copied()
        .chain([file])
        .filter(|f| local(root, f))
        .filter_map(mtime)
        .max();
    for (cond, msg) in [
        (
            modified,
            "review changed implementation, decisions or evidence",
        ),
        (!missing.is_empty(), "missing linked files"),
        (
            evidence.iter().any(|t| t["ok"] != true),
            "test evidence incomplete or failing",
        ),
        (
            evidence
                .iter()
                .any(|t| t["matched"].as_u64().unwrap_or(0) > 1),
            "multiple test names matched",
        ),
        (
            !evidence.is_empty() && reports.iter().any(|r| mtime(s(r)) < latest),
            "report predates linked inputs",
        ),
        (
            paths_for(c, "Implementation").is_empty(),
            "no explicit implementation",
        ),
        (
            !delta.is_null() && !modified,
            "spec changed without linked file edits",
        ),
        (
            delta.is_null() && !affected.is_empty() && selected.is_none(),
            "linked file changed without a spec edit",
        ),
    ] {
        if cond {
            signals.push(msg.into())
        }
    }
    let observed = if evidence.iter().any(|t| t["status"] == "failed") {
        "contradicted"
    } else if evidence.iter().any(|t| t["ok"] == true) {
        "observed"
    } else {
        "unknown"
    };
    json!({
        "id": id,
        "source": c["source"],
        "intent": "specified",
        "observed": observed,
        "bindings": c["bindings"],
        "formal": c["formal"],
        "waivers": c["waivers"],
        "tests": evidence,
        "inferred": {"callers": callers,
        "imports": imports},
        "affected": affected,
        "missing": missing,
        "gaps": gaps,
        "signals": signals
    })
}
fn impact(root: &Path, base: &str, files: &HashSet<String>, scans: &[Value], o: &Value) -> Res {
    let lock = checks::build_lock(root, &scans[0])?;
    let previous: Value = match file_at(root, base, LOCK) {
        Some(text) => serde_json::from_str(&text).map_err(|e| format!("Invalid {LOCK}: {e}"))?,
        None => Value::Null,
    };
    if !previous.is_null()
        && (!matches!(previous["version"].as_u64(), Some(1 | 2))
            || !previous["requirements"].is_object())
    {
        return Err(format!("{LOCK} is not a supported lock"));
    }
    let deltas = deltas(root, files);
    let drift = if previous.is_null() {
        vec![]
    } else {
        let drift = checks::diff_locks(&previous, &lock, &deltas.keys().cloned().collect());
        match fork_point(root, base)
            .and_then(|f| file_at(root, &f, LOCK))
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        {
            Some(fork) => checks::own_weakenings(drift, &fork, &lock),
            None => drift,
        }
    };
    let mut tests: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut reasons: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut unmapped: BTreeSet<_> = files.iter().cloned().collect();
    let mut check = |id: &str, kind: &str, f: &str| {
        let mut names = vec![normalized(f).unwrap_or_else(|| f.to_owned())];
        if let Ok(full) = root.join(f).canonicalize()
            && let Ok(rel) = full.strip_prefix(root)
        {
            names.push(rel.to_string_lossy().into_owned())
        }
        for p in names {
            for x in files {
                if *x == p || kind == "ael" && x.starts_with(&format!("{p}/")) {
                    reasons
                        .entry(id.into())
                        .or_default()
                        .insert(format!("{kind} {x}"));
                    unmapped.remove(x);
                }
            }
        }
    };
    for scan in scans {
        for t in arr(&scan["verifies"]) {
            if let Some(name) = t["test"].as_str() {
                tests
                    .entry(s(&t["requirementId"]).into())
                    .or_default()
                    .insert(name.into());
            }
        }
        for (id, v) in records(scan) {
            check(&id, "spec", s(&v["source"]["file"]));
            for (k, f) in links(&v) {
                check(&id, k, f)
            }
        }
    }
    for (id, paths) in deltas {
        for f in paths {
            check(&id, "spec", &f)
        }
    }
    for item in &drift {
        reasons
            .entry(s(&item["requirementId"]).into())
            .or_default()
            .insert(format!(
                "{} ({})",
                s(&item["kind"]),
                if item["covered"] == true {
                    "covered"
                } else {
                    "needs delta"
                }
            ));
    }
    let mut affected = vec![];
    for (id, reasons) in reasons {
        if o["requirement"].is_null() || o["requirement"] == id {
            affected.push(json!({"requirementId":id,"reasons":reasons,"tests":tests.remove(&id).unwrap_or_default()}))
        }
    }
    let status = match fs::read_to_string(root.join(LOCK)) {
        Ok(t) if t == format!("{lock:#}\n") => "ok",
        Ok(_) => "stale",
        Err(_) => "missing",
    };
    Ok(json!({
        "base": base,
        "baseLock": previous["version"].as_u64().map_or(json!("missing"),Value::from),
        "lockStatus": status,
        "drift": drift,
        "affected": affected,
        "unmapped": unmapped
    }))
}
fn subset(v: &Value, keys: &[&str]) -> Value {
    Value::Object(
        keys.iter()
            .filter_map(|&k| v.get(k).map(|x| (k.to_owned(), x.clone())))
            .collect(),
    )
}
fn walkthrough(root: &Path, state: &Value, inv: &Value, drift: &Value, human: bool) -> Value {
    let properties=arr(&state["requirements"]).iter().map(|r|{
let mut row=subset(r,&["implementation","testSources","gaps","changes"]);
merge(&mut row,json!({"id": r["requirementId"],
    "source": format!("{}:{}",s(&r["source"]["file"]),r["source"]["line"]),
    "contract": r["text"],
    "formalDeclarations": arr(&r["links"]).iter().map(|l|&l["source"]["text"]).collect::<Vec<_>>(),
    "waivers": arr(&r["waivers"]).iter().map(|w|&w["reason"]).collect::<Vec<_>>(),
    "reportedTests": arr(&r["tests"]).iter().map(|t|subset(t,&["test","status","matched"])).collect::<Vec<_>>(),
    "nextCheck": r["action"]}));row}).collect::<Vec<_>>();
    let mut changes = subset(drift, &["status", "base", "reason"]);
    changes["projectRemovals"] = json!(
        arr(&drift["requirements"])
            .iter()
            .filter(|r| arr(&r["changes"])
                .iter()
                .any(|c| c["kind"] == "requirement-removed"))
            .collect::<Vec<_>>()
    );
    let mut data = json!({
        "scope": state["scope"],
        "checkoutHead": revision(root,"HEAD"),
        "selection": inv["scope"],
        "drift": changes,
        "properties": properties,
        "inventoryTruncated": inv["truncated"],
        "languages": inv["languages"],
        "files": inv["files"],
        "deleted": inv["deleted"],
        "unconfirmed": arr(&inv["candidates"]).iter().map(|c|subset(c,&["path","line","kind","falsification"])).collect::<Vec<_>>()
    });
    if let Some(c) = state.get("change") {
        data["proposedChange"] = c.clone()
    }
    if human {
        json!(format!(
            "# HTML walkthrough brief\n\n{}\n\n## Project evidence\n\n```json\n{}\n```",
            vals(&prompts()["instructions"]).join("\n\n"),
            format!("{data:#}").replace('`', "\\u0060")
        ))
    } else {
        data["instructions"] = prompts()["instructions"].clone();
        data
    }
}
fn investigate(
    root: &Path,
    mut state: Value,
    inv: Value,
    drift: Value,
    o: &Value,
    human: bool,
) -> Value {
    let files: HashSet<_> = arr(&inv["files"])
        .iter()
        .map(|f| s(&f["path"]))
        .chain(vals(&inv["deleted"]))
        .collect();
    let area = s(&inv["scope"]["area"]);
    let rows = state["requirements"].as_array_mut().unwrap();
    rows.retain_mut(|r| {
        let changes = own(&drift["requirements"], &r["requirementId"])
            .next()
            .map(|x| arr(&x["changes"]))
            .unwrap_or_default();
        let paths = std::iter::once(s(&r["source"]["file"]))
            .chain(vals(&r["implementation"]))
            .chain(vals(&r["testSources"]))
            .chain(arr(&r["links"]).iter().map(|l| s(&l["check"]["file"])))
            .chain(changes.iter().map(|c| s(&c["path"])));
        if o["requirement"].is_null()
            && !paths.into_iter().any(|f| {
                !f.is_empty()
                    && (area.is_empty() || f == area || f.starts_with(&format!("{area}/")))
                    && (inv["scope"]["changed"] != true
                        || files.contains(f)
                        || changes.iter().any(|c| c["path"] == f))
            })
        {
            return false;
        }
        let tests = arr(&r["tests"]);
        let (priority, action) = if tests.iter().any(|t| t["status"] == "failed") {
            (1, "Reproduce reported failure and minimize the input")
        } else if changes.iter().any(|c| c["severity"] == "mismatch") {
            (2, "Repair mismatched evidence")
        } else if !changes.is_empty() {
            (3, "Replay changed behavior against the rule")
        } else if tests.iter().any(|t| t["ok"] != true) || !arr(&r["gaps"]).is_empty() {
            (4, "Fill evidence gaps")
        } else {
            (5, "Try a boundary mutation through the caller")
        };
        merge(
            r,
            json!({"priority":priority,"action":action,"changes":changes}),
        );
        true
    });
    rows.sort_by_key(|r| r["priority"].as_u64());
    if o["walkthrough"] == true {
        return walkthrough(root, &state, &inv, &drift, human);
    }
    if human {
        let mut lines = rows
            .iter()
            .map(|r| format!("{} — {}", s(&r["requirementId"]), s(&r["action"])))
            .collect::<Vec<_>>();
        lines.extend([
            status_text(&state),
            drift_text(&drift),
            inventory_text(&inv),
            vals(&prompts()["steps"]).join("\n"),
        ]);
        return json!(lines.join("\n"));
    }
    state["inventory"] = inv;
    state["drift"] = drift;
    state["steps"] = prompts()["steps"].clone();
    state
}
fn report(cmd: &str, root: &Path, o: &Value, human: bool) -> Res {
    let active = spec::changes(root);
    let change = o["change"].as_str();
    if let Some(c) = change
        && !active.iter().any(|x| x == c)
    {
        return Err(format!("Unknown active change: {c}"));
    }
    let main = scan(root, change)?;
    let config = checks::config(root)?;
    let reports = if o["test-report"].is_string() {
        json!([o["test-report"]])
    } else {
        config["testReports"].clone()
    };
    let safe_reports: Vec<_> = arr(&reports)
        .iter()
        .filter(|r| local(root, s(r)))
        .cloned()
        .collect();
    let tests = checks::verify(root, arr(&main["verifies"]), &safe_reports);
    let policy = checks::policy(&main);
    let mut state = clean(json!({
        "initialized": root.join("openspec/specs").exists(),
        "policy": config["policy"],
        "reports": reports,
        "changes": active,
        "change": change,
        "requirements": status(&main,&tests,&policy,o),
        "scope": "Declarations and supplied test reports only. Report freshness unknown. Run specify gate for formal results."
    }));
    let requested = o["requirement"].as_str();
    let matches = |id: &str| requested.is_none_or(|x| x == id);
    if matches!(cmd, "investigate" | "status")
        && requested.is_some()
        && arr(&state["requirements"]).is_empty()
    {
        return Err(format!("Unknown requirement: {}", s(&o["requirement"])));
    }
    let investigation = cmd == "investigate";
    let inv = if investigation {
        discover(root, o)?
    } else {
        inventory(root)
    };
    let base = if investigation {
        inv["scope"]["comparisonCommit"].as_str()
    } else {
        o["base"].as_str()
    }
    .unwrap_or("HEAD");
    let selected = if let Some(f) = o["file"].as_str() {
        let f = f.replace('\\', "/");
        let err = "Expected a project-relative file";
        if re!("^(?:/|[A-Za-z]:)").is_match(&f) {
            return Err(err.into());
        }
        Some(normalized(&f).filter(|x| !x.is_empty()).ok_or(err)?)
    } else {
        None
    };
    let sha = revision(root, base);
    if sha.is_none() && o["base"].is_string() && !investigation {
        return Err(if cmd == "drift" {
            format!("Invalid Git base ref: {}", json!(base))
        } else {
            format!("Cannot resolve Git base {base}")
        });
    }
    let files = if sha.is_some() {
        Some(changed(root, base).ok_or("Cannot enumerate changed files")?)
    } else {
        None
    };
    let edits = if let Some(f) = &selected {
        HashSet::from([f.clone()])
    } else {
        files.clone().unwrap_or_default()
    };
    let current = records(&main);
    let mut old = BTreeMap::new();
    let mut reason = None;
    if let Some(sha) = &sha {
        if matches!(cmd, "drift" | "investigate") {
            match previous(root, sha) {
                Ok(m) => old = m,
                Err(e) => reason = Some(e),
            }
            if old.is_empty() && current.is_empty() {
                reason = Some("No OpenSpec main specs were found.".into())
            }
        } else {
            for f in &edits {
                if let Some(m) = re!(r"^openspec/specs/(.+)/spec\.md$").captures(f)
                    && let Some(body) = file_at(root, sha, f)
                {
                    old.extend(records(&spec::scan(&body, &m[1], f)))
                }
            }
        }
    } else {
        reason = Some(
            if git(root, &["rev-parse", "--is-inside-work-tree"]).is_none() {
                "The project is outside a Git working tree."
            } else {
                "Git HEAD does not resolve to a commit."
            }
            .into(),
        )
    }
    let mut drift_rows = vec![];
    let mut drift_unmapped: BTreeSet<_> = edits.iter().cloned().collect();
    let mut modifications = vec![];
    for id in old.keys().chain(current.keys()).collect::<BTreeSet<_>>() {
        let a = old.get(id).unwrap_or(&Value::Null);
        let b = current.get(id).unwrap_or(&Value::Null);
        if matches!(cmd, "drift" | "investigate") && reason.is_none() {
            let changes = drift_changes(root, a, b, &edits);
            for c in &changes {
                drift_unmapped.remove(s(&c["path"]));
            }
            if !changes.is_empty() && (matches(id) || investigation) {
                drift_rows.push(json!({"requirementId":id,"changes":changes}))
            }
        }
        if change.is_none()
            && matches(id)
            && let Some(d) = delta(id, a, b)
            && files.as_ref().is_some_and(|fs| fs.contains(s(&d["file"])))
            && selected
                .as_ref()
                .is_none_or(|f| d["file"] == *f || deps(a).contains(&f.as_str()))
        {
            modifications.push(d)
        }
    }
    let mut drift = clean(json!({
        "status": if reason.is_some(){"unknown"}else{"compared"},
        "base": base,
        "reason": reason,
        "affectedIds": drift_rows.iter().map(|r|&r["requirementId"]).collect::<Vec<_>>(),
        "requirements": drift_rows,
        "unmappedFiles": if reason.is_none(){drift_unmapped}else{BTreeSet::new()}
    }));
    if investigation {
        return Ok(investigate(root, state, inv, drift, o, human));
    }
    let mut proposals = vec![];
    let mut mapped = BTreeSet::new();
    let mut scans = vec![main.clone()];
    for name in &active {
        let overlay = scan(root, Some(name))?;
        for r in arr(&overlay["requirements"]) {
            let id = s(&r["requirementId"]);
            let f = s(&r["source"]["file"]);
            if !matches(id) || !f.starts_with("openspec/changes/") {
                continue;
            }
            let c = content(&overlay, r);
            let paths = deps(&c);
            let affected: Vec<_> = std::iter::once(f)
                .chain(paths.iter().copied())
                .filter(|f| edits.contains(*f))
                .collect();
            mapped.extend(affected.iter().map(|x| x.to_string()));
            proposals.push(json!({"change":name,"id":id,"source":r["source"],"files":paths,"affected":affected}))
        }
        scans.push(overlay)
    }
    let mut rows = vec![];
    let mut backlog = vec![];
    let mut implementations = HashSet::new();
    for req in arr(&main["requirements"]) {
        let id = s(&req["requirementId"]);
        let c = &current[id];
        implementations.extend(paths_for(c, "Implementation"));
        let d = modifications
            .iter()
            .find(|d| d["id"] == id)
            .unwrap_or(&Value::Null);
        let row = adoption_row(
            AdoptionContext {
                root,
                inv: &inv,
                edits: &edits,
                selected: selected.as_deref(),
                tests: &tests,
                policy: &policy,
                reports: &safe_reports,
            },
            id,
            c,
            d,
        );
        mapped.extend(vals(&row["affected"]).into_iter().map(String::from));
        if !matches(id) {
            continue;
        }
        let review = vals(&row["gaps"])
            .into_iter()
            .chain(vals(&row["signals"]))
            .collect::<Vec<_>>()
            .join(", ");
        if !review.is_empty() {
            backlog.push(json!({
                "target": id,
                "priority": if row["observed"]=="contradicted"||!arr(&row["missing"]).is_empty(){1}else{2},
                "review": review
            }))
        }
        rows.push(row)
    }
    if requested.is_some() && rows.is_empty() && modifications.is_empty() && proposals.is_empty() {
        return Err(format!("Unknown requirement: {}", s(&o["requirement"])));
    }
    let unbound: Vec<_> = vals(&inv["sources"])
        .into_iter()
        .filter(|f| !implementations.contains(f))
        .collect();
    for f in &unbound {
        backlog.push(json!({
            "target": f,
            "priority": if edits.contains(*f){1}else{3},
            "review": "Review behavior and link implementation"
        }))
    }
    backlog.sort_by_key(|b| b["priority"].as_u64());
    let mut affected = vec![];
    for item in rows
        .iter()
        .chain(&proposals)
        .filter(|item| !arr(&item["affected"]).is_empty())
        .chain(&modifications)
    {
        if !affected.contains(&&item["id"]) {
            affected.push(&item["id"])
        }
    }
    let mut report = json!({"initialized": root.join("formal/specify.json").exists(),
        "policy": config["policy"],
        "baseline": local(root,BASELINE),
        "revision": revision(root,"HEAD"),
        "base": sha,
        "comparison": if selected.is_some(){"selected file"}else if files.is_some(){"git"}else{"unavailable"},
        "maturity": inv["maturity"],
        "truncated": inv["truncated"],
        "formalExecution": "not run",
        "reportRevision": "unverified",
        "receipt": config.get("receipt").map(|f|json!({"file": f,
        "problem": checks::check_receipt(root,arr(&reports))})),
        "reports": reports,
        "activeChanges": active,
        "proposals": proposals,
        "affectedRequirements": affected,
        "requirements": rows,
        "deltas": modifications,
        "unbound": unbound,
        "unmapped": edits.iter().filter(|f|!mapped.contains(*f)).collect::<BTreeSet<_>>(),
        "backlog": backlog,
        "candidates": inv["candidates"],
        "limits": "Inferred imports and names are leads. Confirm intent, review callers and rerun native tests and the gate. Reports do not attest a commit."});
    if cmd == "status" {
        report["architecture"] = checks::preview_architecture(root, &config)?;
    }
    if cmd == "assess" {
        let mut data = assessment::build(root, o, &report, &inv, &current)?;
        data["architecture"] = checks::preview_architecture(root, &config)?;
        return Ok(data);
    }
    if cmd == "impact" {
        if selected.is_none() && sha.is_some() && report["initialized"] == true {
            let result = impact(root, base, &edits, &scans, o)?;
            if human {
                let mut lines = vec![format!(
                    "Compared with {base} (base lock {}, current lock {})",
                    if result["baseLock"].is_string() {
                        "missing".to_owned()
                    } else {
                        result["baseLock"].to_string()
                    },
                    s(&result["lockStatus"])
                )];
                for r in arr(&result["affected"]) {
                    lines.push(
                        std::iter::once(s(&r["requirementId"]).to_owned())
                            .chain(vals(&r["reasons"]).into_iter().map(String::from))
                            .chain(vals(&r["tests"]).iter().map(|x| format!("rerun {x}")))
                            .collect::<Vec<_>>()
                            .join(" | "),
                    )
                }
                lines.extend(
                    vals(&result["unmapped"])
                        .iter()
                        .map(|x| format!("Unmapped: {x}")),
                );
                return Ok(json!(lines.join("\n")));
            }
            merge(&mut report, result)
        }
        return Ok(if human {
            json!(adoption_text(cmd, &report))
        } else {
            report
        });
    }
    if human {
        return Ok(json!(format!(
            "{}\n{}",
            if cmd == "drift" {
                drift_text(&drift)
            } else {
                status_text(&state)
            },
            adoption_text(cmd, &report)
        )));
    }
    let extra = if cmd == "drift" {
        drift["adoption"] = report.clone();
        &mut drift
    } else {
        &mut state
    };
    for r in extra["requirements"].as_array_mut().unwrap() {
        if let Some(row) = rows.iter().find(|row| row["id"] == r["requirementId"]) {
            let mut x = row.clone();
            merge(&mut x, r.take());
            *r = x
        }
    }
    merge(&mut report, extra.take());
    Ok(report)
}
fn status_text(v: &Value) -> String {
    let changes = vals(&v["changes"]).join(", ");
    let mut lines = vec![
        s(&v["scope"]).to_owned(),
        format!(
            "Active changes: {}",
            if changes.is_empty() { "none" } else { &changes }
        ),
    ];
    for r in arr(&v["requirements"]) {
        lines.push(s(&r["requirementId"]).into());
        for t in arr(&r["tests"]) {
            lines.push(format!(
                "  {} {}",
                s(&t["status"]),
                s(t.get("test").unwrap_or(&t["message"]))
            ))
        }
        for link in arr(&r["links"]).iter().chain(arr(&r["waivers"])) {
            lines.push(s(&link["source"]["text"]).into())
        }
        lines.extend(vals(&r["gaps"]).into_iter().map(String::from))
    }
    if arr(&v["requirements"]).is_empty() {
        lines.push(
            "No matching requirements. Start with a concrete example and a counterexample.".into(),
        )
    }
    lines.join("\n")
}
fn drift_text(v: &Value) -> String {
    let mut lines = vec![
        v["reason"]
            .as_str()
            .map(String::from)
            .unwrap_or_else(|| format!("Review against {}", s(&v["base"]))),
    ];
    for r in arr(&v["requirements"]) {
        for c in arr(&r["changes"]) {
            lines.push(format!(
                "{} {} {} {}",
                s(&c["severity"]),
                s(&r["requirementId"]),
                s(&c["kind"]),
                s(&c["path"])
            ))
        }
    }
    lines.extend(
        vals(&v["unmappedFiles"])
            .iter()
            .map(|x| format!("unmapped {x}")),
    );
    lines.join("\n")
}
fn adoption_text(cmd: &str, v: &Value) -> String {
    let mut lines = vec![format!(
        "{}, {}, {} comparison. Formal checks not run.",
        s(&v["maturity"]),
        if v["initialized"] == true {
            s(&v["policy"])
        } else {
            "run specify init"
        },
        s(&v["comparison"])
    )];
    for r in arr(&v["requirements"]) {
        if cmd == "impact" && arr(&r["affected"]).is_empty()
            || cmd == "drift" && arr(&r["signals"]).is_empty() && arr(&r["gaps"]).is_empty()
        {
            continue;
        }
        lines.push(format!(
            "{} ({}) {}",
            s(&r["id"]),
            s(&r["observed"]),
            ["gaps", "signals", "affected"]
                .into_iter()
                .flat_map(|k| vals(&r[k]))
                .collect::<Vec<_>>()
                .join(", ")
        ))
    }
    for p in arr(&v["proposals"]) {
        if cmd != "impact" || !arr(&p["affected"]).is_empty() {
            lines.push(format!(
                "Proposal {}: {} — {}",
                s(&p["change"]),
                s(&p["id"]),
                vals(&p["affected"]).join(", ")
            ))
        }
    }
    for d in arr(&v["deltas"]) {
        if d["kind"] == "removed" {
            lines.push(format!(
                "Removed {} ({})",
                s(&d["id"]),
                vals(&d["previousFiles"]).join(", ")
            ))
        }
    }
    if !arr(&v["unmapped"]).is_empty() {
        lines.push(format!(
            "Unmapped changes: {}",
            vals(&v["unmapped"])
                .into_iter()
                .take(12)
                .collect::<Vec<_>>()
                .join(", ")
        ))
    }
    if v["truncated"] == true {
        lines.push("Partial inventory.".into())
    }
    lines.push(format!(
        "{} unbound sources. {} inferred leads.",
        arr(&v["unbound"]).len(),
        arr(&v["candidates"]).len()
    ));
    if cmd == "status" {
        lines.push(checks::architecture_summary(&v["architecture"]));
        for b in arr(&v["backlog"]).iter().take(10) {
            lines.push(format!(
                "{}. {} — {}",
                b["priority"],
                s(&b["target"]),
                s(&b["review"])
            ))
        }
    }
    lines.push(s(&v["limits"]).into());
    lines.join("\n")
}
fn inventory_text(data: &Value) -> String {
    let mut lines = vec![];
    if let Some(inv) = data.get("inventory") {
        lines.push(format!(
            "Repository discovery ({}). File presence is a hint. No checks were run.",
            s(&inv["maturity"])
        ));
        let langs = vals(&inv["languages"]).join(", ");
        lines.push(format!(
            "Languages: {}",
            if langs.is_empty() {
                "none detected"
            } else {
                &langs
            }
        ));
        if inv["truncated"] == true {
            lines.push("Partial scan. A read failed or a resource limit was reached.".into())
        }
        for k in [
            "entryPoints",
            "manifests",
            "ci",
            "tests",
            "reports",
            "proofs",
            "docs",
            "decisions",
            "specs",
        ] {
            let files = vals(&inv[k]);
            let n = files.len();
            if n > 0 {
                lines.push(format!(
                    "{k} ({n}): {}{}",
                    files[..n.min(6)].join(", "),
                    if n > 6 { " …" } else { "" }
                ))
            }
        }
        lines.push(format!(
            "{} inferred local imports",
            arr(&inv["imports"]).len()
        ));
        for sub in arr(&inv["subsystems"]).iter().take(30) {
            lines.push(format!(
                "{} [{}] {} sources, {} tests, {} formal files",
                s(&sub["path"]),
                s(&sub["maturity"]),
                arr(&sub["sources"]).len(),
                arr(&sub["tests"]).len(),
                arr(&sub["proofs"]).len()
            ))
        }
        lines.extend(vals(&inv["gaps"]).into_iter().map(String::from));
        lines.push("Inferred leads only. Confirm intent against requirements or decisions before adoption.".into());
        for c in arr(&inv["candidates"]).iter().take(15) {
            lines.push(format!(
                "  {} {}{} — {} {}",
                s(&c["kind"]),
                s(&c["file"]),
                if let Some(hash) = c["commit"].as_str() {
                    format!("@{hash}")
                } else {
                    format!(":{}", c["line"])
                },
                s(&c["hypothesis"]),
                s(&c["review"])
            ))
        }
    }
    lines.push(
        "Candidate observations only. Confirm intent before treating them as requirements.".into(),
    );
    lines.push(
        arr(&data["languages"])
            .iter()
            .map(|l| format!("{} {}", s(&l["name"]), l["files"]))
            .collect::<Vec<_>>()
            .join(", "),
    );
    for f in arr(&data["files"]) {
        lines.push(format!("{} {}", s(&f["kind"]), s(&f["path"])))
    }
    for f in vals(&data["deleted"]) {
        lines.push(format!("deleted {f}"))
    }
    for c in arr(&data["candidates"]) {
        lines.push(format!(
            "{}:{} {} — {}",
            s(&c["path"]),
            c["line"],
            s(&c["evidence"]),
            s(&c["falsification"])
        ))
    }
    if data["truncated"] == true {
        lines.push("Partial inventory. Narrow --area or use --deep.".into())
    }
    lines.join("\n")
}
pub fn run(cmd: &str, root: &Path, o: &Value) -> Res<(Value, i32)> {
    let human = o["fields"].is_null() && matches!(s(&o["format"]), "text" | "markdown");
    let output = match cmd {
        "start" => return start(root, o),
        "assess" => {
            let data = report(cmd, root, o, false)?;
            let code = i32::from(data["verified"]["conformance"]["valid"] == false);
            return Ok((
                if human {
                    json!(format!(
                        "{}\n{}",
                        s(&assessment::render(&data)),
                        checks::architecture_summary(&data["architecture"])
                    ))
                } else {
                    data
                },
                code,
            ));
        }
        "baseline" => baseline(root, o["refresh"] == true)?,
        "audit" => finding::audit(root, o, human)?,
        "capture" => finding::capture(root, o, human)?,
        "guide" => {
            let mut guide = crate::guide::topic("general")?;
            let inv = inventory(root);
            let steps = &prompts()["steps"];
            let template = &prompts()["template"];
            if human {
                json!(format!(
                    "{}\n\nProject: {}\n\n{}\n\nfinding.json\n{template:#}",
                    crate::guide::render(&guide),
                    s(&inv["maturity"]),
                    vals(steps).join("\n\n")
                ))
            } else {
                guide["project"] = json!({
                    "maturity": inv["maturity"],
                    "languages": inv["languages"],
                    "existing": inv["existing"],
                    "partial": inv["truncated"]
                });
                guide["steps"]
                    .as_array_mut()
                    .unwrap()
                    .extend_from_slice(arr(steps));
                guide["template"] = template.clone();
                guide
            }
        }
        "discover" => {
            let mut data = discover(root, o)?;
            if o["area"].is_null() && data["scope"]["changed"] != true {
                let inv = inventory(root);
                data["maturity"] = inv["maturity"].clone();
                data["subsystems"] = inv["subsystems"].clone();
                data["truncated"] = json!(inv["truncated"] == true || data["truncated"] == true);
                data["inventory"] = inv
            }
            if human {
                json!(inventory_text(&data))
            } else {
                data
            }
        }
        "status" | "impact" | "drift" | "investigate" => report(cmd, root, o, human)?,
        _ => return Err(format!("Unknown workflow command: {cmd}")),
    };
    Ok((output, 0))
}

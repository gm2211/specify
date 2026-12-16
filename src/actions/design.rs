use super::*;
use crate::spec::scan;
fn re(p: &str) -> Regex {
    Regex::new(p).unwrap()
}
fn safe(root: &Path, name: &str) -> R<PathBuf> {
    let mut p = root.to_path_buf();
    for part in name.split('/') {
        p.push(part);
        if p.is_symlink() {
            return Err(format!("Symlink in design path: {}", p.display()));
        }
    }
    Ok(p)
}
fn text(p: &Path) -> R<String> {
    if p.try_exists().map_err(err)? {
        fs::read_to_string(p).map_err(err)
    } else {
        Ok(String::new())
    }
}
fn record(p: &Path) -> R<Value> {
    if p.try_exists().map_err(err)? {
        serde_json::from_str(&text(p)?).map_err(err)
    } else {
        Ok(Value::Null)
    }
}
fn declarations(doc: &Value) -> Vec<(usize, Value)> {
    let mut out = vec![];
    let mut add = |r: &Value, source: &Value| {
        out.push((
            source["line"].as_u64().unwrap_or(0) as usize,
            json!({"requirementId":r["requirementId"],"line":source["text"]}),
        ))
    };
    for k in ["references", "verifies", "waivers", "exemptions"] {
        for r in arr(&doc[k]) {
            add(r, &r["source"])
        }
    }
    for r in arr(&doc["requirements"]) {
        for src in arr(&r["bindingSources"]) {
            add(r, src)
        }
    }
    out.sort_by_key(|x| x.0);
    out
}
fn behavior(text: &str, area: &str) -> String {
    let lines: HashSet<_> = declarations(&scan(text, area, "spec.md"))
        .into_iter()
        .map(|(i, _)| i)
        .collect();
    text.lines()
        .enumerate()
        .filter_map(|(i, l)| (!l.trim().is_empty() && !lines.contains(&(i + 1))).then_some(l))
        .collect::<Vec<_>>()
        .join("\n")
}
fn fences(text: &str) -> (String, Vec<String>) {
    let mut out = vec![];
    let mut blocks = vec![];
    let lines = text.split('\n').collect::<Vec<_>>();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        if let Some(f) = ["```", "~~~"]
            .into_iter()
            .find(|f| line.trim_start().starts_with(f))
            && let Some(j) = (i + 1..lines.len()).find(|&k| lines[k].trim() == f)
        {
            blocks.push(lines[i..=j].join("\n"));
            out.extend(std::iter::repeat_n("", j + 1 - i));
            i = j + 1;
            continue;
        }
        out.push(line);
        i += 1;
    }
    (out.join("\n"), blocks)
}
fn placeholder(t: &str) -> bool {
    re(r"\b(TBD|TODO|(?i:to be determined))\b").is_match(t)
}
fn examples(text: &str) -> Vec<Value> {
    let mut out = vec![];
    let mut last = String::new();
    let step = re(r"(?i)^(given|when|then|and|but)\s+(.+)$");
    let list = re(r"^[-*+]\s+");
    for line in text.lines() {
        if let Some(title) = line.strip_prefix("#### Scenario:") {
            last.clear();
            out.push(json!({"name":title.trim(),"when":"","then":""}));
            continue;
        }
        let Some(ex) = out.last_mut() else { continue };
        let normalized = list.replace(line.trim(), "").replace("**", "");
        let (sep, val) = if let Some(c) = step.captures(&normalized) {
            let key = c[1].to_lowercase();
            if !matches!(key.as_str(), "and" | "but") {
                last = key
            }
            ("; ", c.get(2).unwrap().as_str().trim())
        } else if line.starts_with(char::is_whitespace) && !line.trim().is_empty() {
            (" ", line.trim())
        } else {
            continue;
        };
        if !last.is_empty() {
            let prev = s(&ex[&last]);
            ex[&last] = json!(if prev.is_empty() {
                val.into()
            } else {
                format!("{prev}{sep}{val}")
            })
        }
    }
    out
}
fn concerns(t: &str, examples: &[Value]) -> Vec<&'static str> {
    let mut out = vec![];
    if !re(r"\b(SHALL|MUST)\b").is_match(re("(?m)^#### ").split(t).next().unwrap_or("")) {
        out.push("Missing normative rule (SHALL or MUST).")
    }
    if examples.iter().any(|e| e["name"] == "") {
        out.push("Missing scenario name.")
    }
    if examples.is_empty() {
        out.push("No scenarios or examples.")
    }
    if examples.iter().any(|e| e["when"] == "") {
        out.push("Scenario missing WHEN.")
    }
    if examples.iter().any(|e| e["then"] == "") {
        out.push("Scenario missing THEN.")
    }
    if examples
        .iter()
        .map(|e| s(&e["name"]).to_lowercase())
        .collect::<HashSet<_>>()
        .len()
        != examples.len()
    {
        out.push("Duplicate scenario names.")
    }
    let mut outcomes = HashMap::new();
    let list = re(r"(?m)^\s*[-*+]\s+");
    let norm = |v: &Value| {
        list.replace_all(s(v), "")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    for ex in examples {
        let key = (norm(&ex["given"]), norm(&ex["when"]));
        let then = norm(&ex["then"]);
        if outcomes
            .insert(key, then.clone())
            .is_some_and(|old| old != then)
        {
            out.push("Conflicting outcomes for the same GIVEN and WHEN.");
            break;
        }
    }
    if placeholder(t) {
        out.push("Ambiguous placeholder text.")
    }
    out
}
fn review(before: &Value, after: &Value) -> Vec<Value> {
    let mut rows = vec![];
    for req in arr(&after["requirements"]) {
        let id = &req["requirementId"];
        let prev = arr(&before["requirements"])
            .iter()
            .find(|r| r["requirementId"] == *id)
            .map(|r| &r["text"]);
        let body = &req["text"];
        let prose = fences(s(body)).0;
        let ex = examples(&prose);
        let kind = if prev.is_none() {
            "added"
        } else if prev == Some(body) {
            "unchanged"
        } else {
            "modified"
        };
        let mut r = json!({"requirementId":id,"kind":kind,"current":body,"examples":ex,"concerns":concerns(&prose,&ex)});
        if let Some(prior) = prev {
            r["previous"] = prior.clone()
        }
        rows.push(r);
    }
    rows
}
struct Snapshot {
    context: String,
    rows: Vec<Value>,
    concerns: Vec<String>,
}
fn inspect(t: &str, draft: &Value, base: &Value) -> Snapshot {
    let rows = review(base, draft);
    let mut concerns = vec![];
    for r in &rows {
        for c in arr(&r["concerns"]) {
            concerns.push(format!("{} — {}", s(&r["requirementId"]), s(c)))
        }
    }
    if rows.is_empty() {
        concerns.push("Add a requirement and scenario.".into())
    }
    if arr(&draft["requirementIds"])
        .iter()
        .map(s)
        .collect::<HashSet<_>>()
        .len()
        != rows.len()
    {
        concerns.push("Duplicate requirement.".into())
    }
    if !declarations(draft).is_empty() {
        concerns.push("Keep Formal, Verify and binding links in the implementation delta.".into())
    }
    let start = draft["requirements"][0]["source"]["line"]
        .as_u64()
        .map(|i| i.saturating_sub(1) as usize)
        .unwrap_or(t.lines().count());
    let context = t
        .lines()
        .take(start)
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_owned();
    let unmatched = re(r"(?m)^\s*(```|~~~)");
    for row in &rows {
        let (outside, blocks) = fences(s(&row["current"]));
        if blocks != fences(s(&row["previous"])).1 || unmatched.is_match(&outside) {
            concerns.push(
                "Preserve existing code blocks unchanged. Use native OpenSpec to change them."
                    .into(),
            )
        }
    }
    if re(r"(?im)^##\s+(Open questions|Assumptions)\b").is_match(&context) {
        concerns.push("Resolve open questions and assumptions, then remove their headings.".into())
    }
    let outside = fences(t).0;
    let valid = re(r"^### Requirement: \S");
    let loose = re(r"(?i)^###\s*requirement:");
    let heading = re(r"^#{1,3}\s");
    if re(r"(?im)^## (ADDED|MODIFIED|REMOVED|RENAMED)\b").is_match(&outside)
        || re("(?m)^### ").is_match(&context)
        || outside.lines().enumerate().any(|(i, l)| {
            (loose.is_match(l.trim()) || i >= start && heading.is_match(l)) && !valid.is_match(l)
        })
    {
        concerns.push("Use only ### Requirement: headings after the design context.".into())
    }
    if placeholder(&context) {
        concerns.push("Resolve placeholders.".into())
    }
    Snapshot {
        context,
        rows,
        concerns,
    }
}
fn delta(rows: &[Value], base: &Value) -> String {
    let mut parts = vec![];
    let evidence = declarations(base);
    for kind in ["added", "modified"] {
        let mut first = true;
        for row in rows.iter().filter(|r| r["kind"] == kind) {
            if first {
                parts.push(format!("## {} Requirements", kind.to_uppercase()));
                first = false
            }
            let id = s(&row["requirementId"]);
            let links = evidence
                .iter()
                .filter(|(_, e)| e["requirementId"] == id)
                .map(|(_, e)| s(&e["line"]))
                .collect::<Vec<_>>()
                .join("\n");
            let heading = format!("### Requirement: {}", id.split_once('/').unwrap().1);
            parts.push(
                [heading.as_str(), s(&row["current"]), &links]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join("\n\n"),
            )
        }
    }
    parts.join("\n\n") + "\n"
}
fn render(rows: &[Value]) -> String {
    rows.iter()
        .map(|r| {
            let mut lines = vec![format!(
                "### {} ({})",
                s(&r["requirementId"]),
                s(&r["kind"])
            )];
            if r["kind"] == "modified" {
                lines.extend(["Before".into(), s(&r["previous"]).into(), "After".into()])
            }
            lines.push(s(&r["current"]).into());
            lines.join("\n\n")
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}
fn human_report(v: &Value, draft: bool, refresh: bool) -> Value {
    let mut lines = vec![
        format!("# {} — {}", s(&v["area"]), s(&v["stage"])),
        s(&v["context"]).into(),
    ];
    if let Some(d) = v["decision"].as_str() {
        lines.push(format!("Decision — {d}"))
    }
    lines.push(render(arr(&v["behaviors"])));
    lines.extend(arr(&v["concerns"]).iter().map(|c| s(c).to_owned()));
    if v["stale"] == true {
        lines.push(
            if draft {
                "Baseline changed. Re-propose before accepting."
            } else if refresh {
                "Baseline changed. Review again before accepting this revision."
            } else {
                "Baseline and delta diverged. Reconcile in OpenSpec."
            }
            .into(),
        )
    }
    if let Some(d) = v["previousDecision"].as_str() {
        lines.push(format!("Previous decision — {d}"))
    }
    if let Some(r) = v["revision"].as_str() {
        lines.push(format!("Revision {r}"))
    }
    if !arr(&v["omitted"]).is_empty() {
        lines.push(format!(
            "Dropped from draft only — {}",
            arr(&v["omitted"])
                .iter()
                .map(s)
                .collect::<Vec<_>>()
                .join(", ")
        ))
    }
    let changes = arr(&v["previous"])
        .iter()
        .filter(|r| r["kind"] != "unchanged")
        .cloned()
        .collect::<Vec<_>>();
    if !changes.is_empty() {
        lines.push(format!("## Since last iteration\n\n{}", render(&changes)))
    }
    for i in arr(&v["iterations"]) {
        lines.push(format!(
            "## Iteration {} — {}\n\n{}\n\n{}",
            i["iteration"],
            s(&i["stage"]),
            s(&i["context"]),
            render(arr(&i["behaviors"]))
        ))
    }
    if v["evidence"].is_array() {
        lines.push(format!(
            "## Declared evidence (unchecked)\n\n{}",
            arr(&v["evidence"])
                .iter()
                .map(|e| format!("{} {}", s(&e["requirementId"]), s(&e["line"])))
                .collect::<Vec<_>>()
                .join("\n")
        ))
    }
    json!(
        lines
            .into_iter()
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n")
    )
}
pub(super) fn run(root: &Path, o: &Value) -> R<Value> {
    let area = s(&o["area"]);
    let change = s(&o["change"]);
    let slug = re("^[a-z0-9][a-z0-9_-]*$");
    if !slug.is_match(area) || !change.is_empty() && (!slug.is_match(change) || change == "archive")
    {
        return Err("Use --area and optional --change with lowercase slugs.".into());
    }
    let save = o["save"] == true;
    let propose = o["propose"] == true;
    let accept = !s(&o["accept"]).is_empty();
    let decision = s(&o["decision"]);
    if (save || propose || accept || !decision.is_empty()) && change.is_empty() {
        return Err("Writes require --change.".into());
    }
    if accept == decision.is_empty()
        || accept
            && (save || propose || decision.trim().is_empty() || decision.contains(['\r', '\n']))
    {
        return Err("Use --accept <revision> with --decision <single line> only.".into());
    }
    if !save && !propose && !accept {
        return execute(root, o, "");
    }
    let input = if save {
        std::io::read_to_string(std::io::stdin())
            .map_err(err)?
            .replace("\r\n", "\n")
    } else {
        String::new()
    };
    let lock = safe(root, "openspec/.specify-design.lock")?;
    let started = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(err)?
        .as_secs();
    if let Err(e) = create(
        &lock,
        &json!({"pid":std::process::id(),"started":started}).to_string(),
    ) {
        return Err(if lock.exists() {
            format!(
                "Design write locked. Check PID and time in {} and remove it only if the writer has stopped.",
                lock.display()
            )
        } else {
            e
        });
    }
    let result = execute(root, o, input.trim());
    fs::remove_file(lock).map_err(err)?;
    result
}
pub(super) fn execute(root: &Path, o: &Value, input: &str) -> R<Value> {
    let area = s(&o["area"]);
    let change = s(&o["change"]);
    let main = safe(root, &format!("openspec/specs/{area}/spec.md"))?;
    let original = text(&main)?;
    let base = scan(&original, area, "spec.md");
    let baseline = sha(&original);
    let output = safe(
        root,
        &format!("openspec/changes/{change}/specs/{area}/spec.md"),
    )?;
    let folder = safe(
        root,
        &format!("openspec/changes/{change}/iterations/{area}"),
    )?;
    let mut history: Vec<Value> = vec![];
    if !change.is_empty() && folder.exists() {
        let revision = re(r"^[0-9]+\.md$");
        let header = re(r"^<!-- specify (exploring|proposed) ([a-f0-9]{64}) -->\n");
        let mut names = fs::read_dir(&folder)
            .map_err(err)?
            .map(|e| e.map(|f| f.file_name().to_string_lossy().into_owned()))
            .collect::<Result<Vec<_>, _>>()
            .map_err(err)?;
        names.sort();
        for name in names.iter().filter(|n| revision.is_match(n)) {
            let raw = text(&safe(&folder, name)?)?;
            let c = header
                .captures(&raw)
                .ok_or_else(|| format!("Invalid design revision {name}"))?;
            history.push(json!({"stage":&c[1],"baseline":&c[2],"text":&raw[c[0].len()..]}));
        }
    }
    let accepted = safe(&folder, "accepted.json")?;
    let published = if change.is_empty() {
        String::new()
    } else {
        text(&output)?
    };
    if !change.is_empty() && accepted.exists() && published.is_empty() {
        return Err("Missing accepted delta. Restore the change from version control.".into());
    }
    let exists = "Change already has a delta. Edit evidence there or start a new change.";
    if o["save"] == true || o["propose"] == true {
        if output.exists() {
            return Err(exists.into());
        }
        let t = if o["save"] == true {
            input
        } else {
            history.last().map(|v| s(&v["text"]).trim()).unwrap_or("")
        };
        if t.is_empty() {
            return Err("Provide Markdown on stdin with --save.".into());
        }
        let stage = if o["propose"] == true {
            let snap = inspect(t, &scan(t, area, "draft.md"), &base);
            if !snap.concerns.is_empty() {
                return Err(snap.concerns.join("\n"));
            }
            if snap.rows.iter().all(|r| r["kind"] == "unchanged") {
                return Err("No behavior changes.".into());
            }
            "proposed"
        } else {
            "exploring"
        };
        let file = safe(&folder, &format!("{:06}.md", history.len() + 1))?;
        create(
            &file,
            &format!("<!-- specify {stage} {baseline} -->\n{t}\n"),
        )?;
        history.push(json!({"stage":stage,"baseline":baseline,"text":format!("{t}\n")}));
    }
    let current = history.last().unwrap_or(&Value::Null);
    let revision = sha(json!([area, o["change"], history.len(), current]).to_string());
    let changed = !current.is_null() && current["baseline"] != baseline;
    let refresh = sha(json!([revision, baseline]).to_string());
    let renewal = safe(&folder, &format!("accepted-{refresh}.json"))?;
    let previous = if change.is_empty() {
        Value::Null
    } else {
        record(&accepted)?
    };
    let renewed = if !published.is_empty() && changed {
        record(&renewal)?
    } else {
        Value::Null
    };
    let stale = changed && renewed["revision"] != refresh;
    let t = s(&current["text"]);
    let snap = inspect(t, &scan(t, area, "draft.md"), &base);
    let expected = delta(&snap.rows, &base);
    let same = !published.is_empty()
        && previous["revision"] == revision
        && behavior(&published, area) == behavior(&expected, area);
    let can_refresh = same && stale;
    if let Some(accept) = o["accept"].as_str().filter(|a| !a.is_empty()) {
        if !published.is_empty() && !can_refresh {
            return Err(exists.into());
        }
        if current["stage"] != "proposed"
            || !snap.concerns.is_empty()
            || if can_refresh {
                refresh != accept
            } else {
                stale || revision != accept
            }
        {
            return Err("Review and propose the latest behavior before accepting.".into());
        }
        let prefix = re(r"(?i)^(?:[-*+]\s+)?(?:(?:FROM|TO):\s*)?");
        let heading = re(r"(?i)^###\s*requirement:");
        for other in crate::spec::changes(root) {
            if other == change {
                continue;
            }
            let file = safe(
                root,
                &format!("openspec/changes/{other}/specs/{area}/spec.md"),
            )?;
            let normalized = text(&file)?
                .lines()
                .map(|l| {
                    heading
                        .replace(
                            prefix.replace(l.trim(), "").trim_matches('`'),
                            "### Requirement:",
                        )
                        .into_owned()
                })
                .collect::<Vec<_>>()
                .join("\n");
            let active = scan(&normalized, area, "spec.md");
            if snap.rows.iter().any(|r| {
                ["requirementIds", "removedIds"]
                    .iter()
                    .any(|&k| arr(&active[k]).contains(&r["requirementId"]))
            }) {
                return Err(format!("Overlapping change: {other}"));
            }
        }
        let decision = pretty(&json!({"revision":accept,"decision":s(&o["decision"]).trim()}));
        if can_refresh {
            if text(&main)? != original || text(&output)? != published {
                return Err("Change moved during review.".into());
            }
            create(&renewal, &decision)?;
        } else {
            if text(&main)? != original {
                return Err("Baseline changed during acceptance.".into());
            }
            fs::create_dir_all(root.join("openspec/specs")).map_err(err)?;
            create(&accepted, &decision)?;
            if let Err(e) = create(&output, &expected) {
                fs::remove_file(&accepted).map_err(err)?;
                return Err(e);
            }
        }
        let mut reread = o.clone();
        reread["accept"] = Value::Null;
        reread["decision"] = Value::Null;
        return execute(root, &reread, "");
    }
    let view = if published.is_empty() {
        base.clone()
    } else {
        scan(&published, area, "spec.md")
    };
    let stage = if published.is_empty() {
        current["stage"].as_str().unwrap_or("main")
    } else if same && previous["decision"].is_string() && !stale {
        "accepted"
    } else {
        "active"
    };
    let draft = !current.is_null() && published.is_empty();
    let rows = if draft {
        snap.rows
    } else {
        review(&base, &view)
    };
    let mut v = json!({"area":area,"stage":stage,"context":if draft||stage=="accepted"{snap.context.as_str()}else{""},"behaviors":rows,"concerns":if draft{snap.concerns}else{vec![]},"stale":stale});
    if !change.is_empty() {
        v["change"] = json!(change)
    }
    if stage == "accepted" {
        v["decision"] = renewed
            .get("decision")
            .unwrap_or(&previous["decision"])
            .clone()
    }
    if draft {
        v["revision"] = json!(revision)
    } else if can_refresh {
        v["revision"] = json!(refresh)
    }
    if stale && previous.get("decision").is_some() {
        v["previousDecision"] = previous["decision"].clone()
    }
    let mut earlier = base.clone();
    let mut iterations = vec![];
    for (i, h) in history.iter().enumerate() {
        let text = s(&h["text"]);
        let now = scan(text, area, "draft.md");
        let omitted = arr(&earlier["requirementIds"])
            .iter()
            .filter(|id| i > 0 && !arr(&now["requirementIds"]).contains(id))
            .collect::<Vec<_>>();
        iterations.push(json!({"omitted":omitted,"iteration":i+1,"stage":h["stage"],"context":inspect(text,&now,&base).context,"behaviors":review(&earlier,&now)}));
        earlier = now
    }
    if draft {
        let last = iterations.last().unwrap();
        v["omitted"] = last["omitted"].clone();
        if iterations.len() > 1 {
            v["previous"] = last["behaviors"].clone()
        }
    }
    if o["history"] == true {
        v["iterations"] = json!(iterations)
    }
    if o["details"] == true {
        v["evidence"] = json!(
            declarations(&view)
                .into_iter()
                .map(|(_, v)| v)
                .collect::<Vec<_>>()
        )
    }
    Ok(if human(o) {
        human_report(&v, draft, can_refresh)
    } else {
        v
    })
}

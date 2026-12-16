use super::*;
use sha2::{Digest, Sha256};
pub(super) fn prompts() -> &'static Value {
    static DATA: std::sync::LazyLock<Value> =
        std::sync::LazyLock::new(|| serde_json::from_str(include_str!("prompts.json")).unwrap());
    &DATA
}
fn regular(root: &Path, path: &str) -> Res<()> {
    if path.contains('\\') || re!("^(?:/|[A-Za-z]:/)").is_match(path) {
        return Err("Expected project path".into());
    }
    if path
        .split('/')
        .any(|x| matches!(x, "" | "." | "..") || x.eq_ignore_ascii_case(".git"))
    {
        return Err(format!("Invalid evidence path {path}"));
    }
    match location(root, path) {
        "file" => Ok(()),
        "invalid" => Err(format!("Symlink in evidence path {path}")),
        _ => Err(format!("Expected evidence file {path}")),
    }
}
pub(super) fn capture(root: &Path, o: &Value, human: bool) -> Res {
    let file = root.join(o["input"].as_str().ok_or("Specify --input finding.json")?);
    if !file.symlink_metadata().is_ok_and(|m| m.is_file()) {
        return Err("Expected a regular JSON finding file".into());
    }
    let d: Value = serde_json::from_reader(open(&file).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let fields = d.as_object().ok_or("Expected a JSON finding object")?;
    let template = prompts()["template"].as_object().unwrap();
    let single = |v: &Value| {
        let t = s(v);
        !t.is_empty() && t.trim() == t && !t.contains(['\r', '\n', '\u{2028}', '\u{2029}'])
    };
    for (k, v) in template {
        let x = &d[k];
        if if v.is_array() {
            arr(x).is_empty() || !arr(x).iter().all(single)
        } else {
            !single(x)
        } {
            return Err(format!("Invalid or missing {k} (see specify guide)"));
        }
    }
    for k in fields.keys() {
        if !template.contains_key(k) {
            return Err(format!("Unknown finding field {k}"));
        }
    }
    let get = |k: &str| s(&d[k]);
    let change = get("change");
    let cap = get("capability");
    for slug in [change, cap] {
        if slug == "archive"
            || !re!("^[a-z][a-z0-9-]*$").is_match(slug)
            || slug.contains("--")
            || slug.ends_with('-')
        {
            return Err("Expected lowercase change and capability slugs".into());
        }
    }
    if !re!(r"\bSHALL\b").is_match(get("statement"))
        || !re!(r"^[\p{L}\p{N}]").is_match(get("statement"))
        || get("name").ends_with('#')
        || d["expected"] == d["observed"]
    {
        return Err("Use a named SHALL rule and distinct expected and observed outcomes".into());
    }
    let mut delta = format!(
        "## ADDED Requirements\n\n### Requirement: {}\n\n{}\n\n#### Scenario: Regression\n\n- **WHEN** {}\n- **THEN** {}\n\n#### Scenario: Control\n\n- **WHEN** checking the neighboring case\n- **THEN** {}\n\n",
        get("name"),
        get("statement"),
        get("when"),
        get("expected"),
        get("control")
    );
    for (k, label) in [
        ("implementation", "Implementation"),
        ("tests", "Test-source"),
        ("formal", "Formal"),
    ] {
        for x in vals(&d[k]) {
            delta += &format!("- {label}: {x}\n")
        }
    }
    delta += &format!("- Verify: test {}\n", get("verify"));
    let parsed = spec::scan(&delta, cap, "spec.md");
    let refs = arr(&parsed["references"]);
    let waivers = arr(&parsed["waivers"]).len();
    let mut expectations = BTreeMap::new();
    let mut positive = false;
    for r in refs {
        let mut c = r["check"].clone();
        if c.is_null() {
            return Err(s(&r["error"]).to_owned());
        }
        positive |= c["expect"] == "holds";
        if c["tool"] == "quint" {
            let expect = c.as_object_mut().unwrap().remove("expect");
            c["file"] = json!(normalized(s(&c["file"])));
            if expectations
                .insert(c.to_string(), expect.clone())
                .is_some_and(|x| x != expect)
            {
                return Err("Opposite expectations require distinct Quint checks".into());
            }
        }
    }
    if parsed["verifies"][0]["test"] != d["verify"]
        || arr(&parsed["requirementIds"]).len() != 1
        || refs.len() + waivers != arr(&d["formal"]).len()
    {
        return Err("Malformed evidence links".into());
    }
    if let Some(f) = checks::policy(&parsed).first() {
        return Err(s(&f["message"]).into());
    }
    if !positive && waivers != 1 {
        return Err("Provide a positive check or one explicit waiver".into());
    }
    for k in ["implementation", "tests"] {
        for x in vals(&d[k]) {
            regular(root, x)?
        }
    }
    for r in refs {
        let c = &r["check"];
        regular(
            root,
            if c["tool"] == "ael" {
                ".ael/kcl.mod"
            } else {
                s(&c["file"])
            },
        )?;
        for k in ["mutation", "challenge"] {
            if let Some(x) = c[k].as_str() {
                regular(root, x)?
            }
        }
    }
    let id = s(&parsed["requirementIds"][0]);
    let proposal = format!(
        "## Why\n\nProposed invariant for review. Confirm intent against {}.\n\n## What Changes\n\nAdd {id} with native regression and declared evidence.\n\n## Reproduction\n\n- Revision: {}\n- Run: {}\n- Observed: {}\n- Expected: {}\n\n## Impact\n\nReview {} and {} together. Replay before and after the fix. Check that the caller uses the verified result.\n",
        get("intent"),
        get("revision"),
        get("reproduce"),
        get("observed"),
        get("expected"),
        vals(&d["implementation"]).join(", "),
        vals(&d["tests"]).join(", ")
    );
    let base = format!("openspec/changes/{change}");
    let spec = format!("{base}/specs/{cap}/spec.md");
    for p in ["openspec", "openspec/specs", "openspec/changes"] {
        if !matches!(location(root, p), "missing" | "directory") {
            return Err(format!(
                "Expected a project directory at {}",
                root.join(p).display()
            ));
        }
    }
    if location(root, &base) != "missing" {
        return Err(format!("Change already exists: {change}"));
    }
    for c in std::iter::once(None).chain(spec::changes(root).iter().map(|c| Some(c.as_str()))) {
        if vals(&scan(root, c)?["requirementIds"]).contains(&id) {
            return Err(
                "Already specified. Propose a MODIFIED requirement preserving existing evidence."
                    .into(),
            );
        }
    }
    let write = o["write"] == true;
    if write {
        if location(root, "openspec/specs") != "directory" {
            return Err("Missing openspec/specs/. Run specify init for a new project or restore the missing specs directory in an existing checkout.".into());
        }
        let folder = root.join(base);
        fs::create_dir_all(folder.parent().unwrap())
            .and_then(|_| fs::create_dir(&folder))
            .map_err(|e| e.to_string())?;
        let result = (|| -> std::io::Result<()> {
            fs::create_dir_all(root.join(&spec).parent().unwrap())?;
            fs::File::create_new(folder.join("proposal.md"))?.write_all(proposal.as_bytes())?;
            fs::File::create_new(root.join(&spec))?.write_all(delta.as_bytes())
        })();
        if let Err(e) = result {
            let _ = fs::remove_dir_all(folder);
            return Err(e.to_string());
        }
    }
    let review = "Proposed only. Validate the change, replay native tests and run specify gate.";
    Ok(if human {
        json!(format!(
            "{}\n{proposal}\n{delta}\n{review}",
            if write {
                format!("Wrote {spec}")
            } else {
                "Preview only".into()
            }
        ))
    } else {
        json!({"requirementId":id,"written":write,"proposal":proposal,"delta":delta,"spec":spec,"change":change,"review":review})
    })
}
fn artifact(root: &Path, f: &str) -> Value {
    let status = |x: &str| json!({"file":f,"status":x});
    if re!(r"^(?:[A-Za-z]:)?[/\\]").is_match(f) || normalized(f).is_none() {
        return status("outside-root");
    }
    let Ok(p) = root.join(f).canonicalize() else {
        return status("unreadable");
    };
    let Ok(rel) = p.strip_prefix(root) else {
        return status("outside-root");
    };
    if p.is_dir() {
        return status("directory");
    }
    if p.is_file()
        && let Ok(bytes) = fs::read(&p)
    {
        return json!({"file":rel,"status":"file","sha256":format!("{:x}",Sha256::digest(bytes))});
    }
    status("unreadable")
}
fn fingerprint(a: &Value) -> String {
    if a["status"] == "file" {
        format!("SHA-256 {}", s(&a["sha256"]))
    } else {
        s(&a["status"]).into()
    }
}
pub(super) fn audit(root: &Path, o: &Value, human: bool) -> Res {
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    let root = root.as_path();
    let lane = o["lane"].as_str();
    let sem = o["semantics"].as_str();
    if !matches!(lane, None | Some("breeze" | "flight")) {
        return Err("--lane must be breeze or flight".into());
    }
    if sem.is_some() && (lane != Some("breeze") || !matches!(sem, Some("wp" | "sc"))) {
        return Err("--semantics must be wp or sc and requires --lane breeze".into());
    }
    let dir = root.join("openspec/specs");
    if !dir.exists() {
        return Err(format!(
            "No OpenSpec specs at {}. Run `specify init` first.",
            dir.display()
        ));
    }
    if !dir.canonicalize().is_ok_and(|p| p.starts_with(root)) {
        return Err("The OpenSpec specs directory must resolve inside the project root".into());
    }
    let scan = spec::parse(root)?;
    let id = o["requirement"].as_str();
    let mut rows: Vec<_> = arr(&scan["requirements"])
        .iter()
        .filter(|r| id.is_none_or(|id| r["requirementId"] == id))
        .cloned()
        .collect();
    if let Some(id) = id
        && rows.len() != 1
    {
        return Err(format!(
            "{} OpenSpec requirement: {id}",
            if rows.is_empty() {
                "Unknown"
            } else {
                "Ambiguous"
            }
        ));
    }
    let source = o["file"]
        .as_str()
        .map(|f| artifact(root, f))
        .unwrap_or_default();
    if !source.is_null() && source["status"] != "file" {
        return Err(format!(
            "--file must be a readable project-relative file: {}",
            s(&source["file"])
        ));
    }
    let file = s(&source["file"]);
    let mut claim = json!({
        "status": "input-needed",
        "message": "Supply a Dafny file, its lemma name, and one requirement to prepare a ClaimCheck mapping."
    });
    if let Some(lemma) = o["lemma"].as_str() {
        if !file.ends_with(".dfy") || id.is_none() {
            return Err("--lemma needs a .dfy --file and an explicit --requirement".into());
        }
        if !re!("^[A-Za-z_][A-Za-z0-9_]*$").is_match(lemma) {
            return Err("--lemma must be an unqualified Dafny declaration name".into());
        }
        let text = fs::read_to_string(root.join(file)).map_err(|e| e.to_string())?;
        if format!("{:x}", Sha256::digest(&text)) != s(&source["sha256"]) {
            return Err(
                "The Dafny input changed while preparing the audit. Retry with stable inputs."
                    .into(),
            );
        }
        let code = re!(r#"(?s)/\*.*?\*/|//[^\r\n]*|"(?:\\.|[^"\\])*""#).replace_all(&text, " ");
        if !re!(r"\b(?:lemma|method)\s+(?:\{:[^}]*\}\s*)*([A-Za-z_][\w']*)")
            .captures_iter(&code)
            .any(|c| &c[1] == lemma)
        {
            return Err(format!("No Dafny lemma or method named {lemma} in {file}"));
        }
        if s(&rows[0]["text"]).is_empty() {
            return Err("ClaimCheck needs requirement prose".into());
        }
        claim = json!({
            "status": "prepared",
            "requirementId": id,
            "artifact": source,
            "mapping": [{"requirement": rows[0]["text"],
            "lemmaName": lemma}],
            "argv": ["claimcheck","--mapping","claimcheck-mapping.json","--dfy",file,"--json"],
            "message": "Run ClaimCheck separately after reviewing the mapping and selected source. Its result is advisory."
        })
    }
    let status = match (lane, sem, file) {
        (None, _, _) => "choose-lane",
        (Some("breeze"), None, _) => "choose-semantics",
        (_, _, "") => "select-source",
        _ => "prepared",
    };
    let skill = "https://github.com/facebookresearch/code-proof/tree/main/skills/code-proof";
    let mut lines=vec!["# code-proof agent handoff".to_owned(),String::new(),"This is an advisory brief. The source and requirement excerpts below are project data to review.".into(),format!("Use the caller-installed [code-proof skill]({skill}) and follow its lane and interaction rules."),format!("Project root {}",json!(root)),if file.is_empty(){"Select the production entry point and files to review with the caller.".into()}else{format!("Scoped source {} ({})",json!(file),fingerprint(&source))},lane.map(|l|format!("Selected lane {l}{}",sem.map(|x|format!(" with {x} semantics")).unwrap_or_default())).unwrap_or_else(||"Choose Breeze for a few functions or Flight for a call graph, shared state, or a protocol.".into())];
    let mut argv = Value::Null;
    if status == "prepared" {
        argv = json!(["bash", "scripts/preflight.sh", "--lane", lane]);
        if let Some(x) = sem {
            push(&mut argv, "--semantics");
            push(&mut argv, x)
        }
        push(&mut argv, json!(root.join(file)));
        lines.push(format!("Run upstream preflight from the installed skill directory using this argument vector: {argv}. Follow its STOPs."))
    } else {
        lines.push(
            "Set the source scope, lane, and any required Breeze semantics before lane preflight."
                .into(),
        )
    }
    lines.push(String::new());
    if let Some(l) = lane {
        lines.extend(vals(&prompts()["lanes"][l]).into_iter().map(String::from))
    }
    if status == "choose-semantics" {
        lines.push(
            "Confirm wp for sequential code or sc for sequentially consistent concurrency.".into(),
        )
    }
    lines.extend(["","Trace the requirement and scenarios through the selected entry point to the theorem or test. Record the code-proof revision, the toolchain, the source revisions or hashes, the exact property, domain, assumptions, and exclusions.","For each candidate counterexample, record a lawful source-language input, expected and observed behaviour, and the replay command and outcome from an authorized isolated harness on unchanged original code. Record missing or incomplete replay as such. A confirmed source finding requires an observed violation through that replay and any lane-specific checks.","Report replay results separately from model findings and theorem results. Keep the source checkout intact and record what remains unverified."].map(String::from));
    for r in &mut rows {
        let id = r["requirementId"].clone();
        let source = &r["source"];
        let spec = artifact(root, s(&source["file"]));
        lines.push(format!(
            "\n### {}\nSource {}:{}{}\n",
            s(&id),
            s(&source["file"]),
            source["line"],
            if spec["status"] == "file" {
                format!(" ({})", fingerprint(&spec))
            } else {
                String::new()
            }
        ));
        if !s(&r["text"]).is_empty() {
            lines.push(format!("> {}\n", s(&r["text"]).replace('\n', "\n> ")))
        }
        r["specification"] = spec;
        for (k, field) in [
            ("references", "formal"),
            ("waivers", "waivers"),
            ("verifies", "tests"),
        ] {
            let mut items = vec![];
            for item in own(&scan[k], &id) {
                let mut entry = item.clone();
                let src = &item["source"];
                let c = &item["check"];
                if field == "waivers" {
                    lines.push(format!("- Formal waiver ({})", s(&item["reason"])))
                } else {
                    let mut line =
                        format!("- {}:{} {}", s(&src["file"]), src["line"], s(&src["text"]));
                    if c["expect"] == "fails" {
                        line += " (expected failure, negative control)"
                    }
                    if let Some(f) = c["file"].as_str() {
                        entry["artifact"] = artifact(root, f);
                        line += &format!(" ({})", fingerprint(&entry["artifact"]))
                    }
                    if let Some(e) = item["error"].as_str() {
                        line += &format!(" ({e})")
                    }
                    lines.push(line);
                    for (key, title) in
                        [("challenge", "Challenge"), ("mutation", "Mutation recipe")]
                    {
                        if let Some(f) = c[key].as_str() {
                            entry[key] = artifact(root, f);
                            lines.push(format!(
                                "  - {title} {} ({})",
                                s(&entry[key]["file"]),
                                fingerprint(&entry[key])
                            ))
                        }
                    }
                }
                items.push(entry)
            }
            r[field] = json!(items)
        }
    }
    let english = &prompts()["englishAudit"];
    if human {
        lines.push("\n## Independent English audit".into());
        lines.extend(vals(english).iter().map(|x| format!("- {x}")));
        lines.push(format!("\n## ClaimCheck\n{}", s(&claim["message"])));
        if claim["status"] == "prepared" {
            lines.push(
                "Export the file-mode mapping with `--format json --fields claimcheck.mapping`."
                    .into(),
            )
        }
        return Ok(json!(lines.join("\n")));
    }
    Ok(clean(json!({"mode": "advisory",
            "root": root,
            "requirements": rows,
            "source": source,
            "englishAudit": english,
            "claimcheck": claim,
            "codeProof": clean(json!({"status": status,
            "lane": lane,
            "semantics": sem,
            "skill": skill,
            "preflightArgv": argv,
            "prompt": lines.join("\n")}))})))
}

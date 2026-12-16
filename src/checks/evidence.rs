use super::*;
pub fn bound(root: &Path, f: &str) -> Result<PathBuf, String> {
    if f.trim().is_empty()
        || f.starts_with('/')
        || f.contains('\\')
        || f.split('/')
            .any(|p| p == ".." || p.eq_ignore_ascii_case(".git"))
        || f.as_bytes().get(1) == Some(&b':')
    {
        return Err(format!("Expected a project-relative path: {f}"));
    }
    let p = root
        .join(f)
        .canonicalize()
        .map_err(|e| format!("{f}: {e}"))?;
    if !p.starts_with(root.canonicalize().map_err(|e| e.to_string())?) {
        return Err(format!("Path resolves outside the project: {f}"));
    }
    if !p.is_file() {
        return Err(format!("Invalid evidence input: {f}"));
    }
    Ok(p)
}
fn digest(root: &Path, f: &str) -> Result<String, String> {
    Ok(sha(fs::read(bound(root, f)?).map_err(|e| e.to_string())?))
}
pub fn binding_hash(root: &Path, f: &str) -> String {
    digest(root, f).unwrap_or_else(|_| "missing".into())
}
pub(super) fn snapshot(root: &Path, reports: &[Value]) -> Result<Value, String> {
    let mut names: BTreeSet<String> = [CONFIG.to_owned(), LOCK.to_owned()].into();
    names.extend(reports.iter().map(|v| s(v).to_owned()));
    let mut hashes = json!({});
    // Validate every directory before traversing it. Read each spec once so that its
    // digest and binding inventory always refer to the same snapshot.
    let canonical = root.canonicalize().map_err(|e| e.to_string())?;
    let directory = |dir: &str| -> Result<PathBuf, String> {
        let base = root.join(dir);
        let resolved = base.canonicalize().map_err(|e| e.to_string())?;
        if !resolved.starts_with(&canonical) {
            return Err(format!("Path resolves outside the project: {dir}"));
        }
        if !resolved.is_dir() {
            return Err(format!("Invalid evidence input: {dir}"));
        }
        Ok(base)
    };
    if root.join("openspec/changes").exists() {
        directory("openspec/changes")?;
    }
    let mut dirs = vec![directory("openspec/specs")?];
    for change in spec::changes(root) {
        dirs.push(directory(&format!("openspec/changes/{change}/specs"))?);
    }
    for base in dirs {
        for p in files(&base, &[])? {
            if !p.ends_with("spec.md") {
                continue;
            }
            let f = p.strip_prefix(root).unwrap().to_string_lossy();
            let text = read(bound(root, &f)?)?;
            hashes[f.as_ref()] = json!(sha(&text));
            let capability = p
                .parent()
                .unwrap()
                .strip_prefix(&base)
                .unwrap()
                .to_string_lossy();
            let scan = spec::scan(&text, &capability, &f);
            for r in arr(&scan["requirements"]) {
                for b in arr(&r["bindings"]) {
                    names.insert(s(&b["file"]).to_owned());
                    if b["kind"] == "Evidence" {
                        names.insert(s(&b["report"]).to_owned());
                    }
                }
            }
        }
    }
    for f in names {
        hashes[&f] = json!(digest(root, &f)?)
    }
    Ok(json!({"version":1,"reports":reports,"files":hashes}))
}
pub fn check_receipt(root: &Path, reports: &[Value]) -> Option<String> {
    fn validate(root: &Path, reports: &[Value]) -> Result<Option<String>, String> {
        if root.join(CONFIG).exists() {
            bound(root, CONFIG)?;
        }
        let cfg = config(root)?;
        let Some(file) = cfg["receipt"].as_str() else {
            return Ok(None);
        };
        let data = read(bound(root, file)?)?;
        let Ok(saved) = parse(&data) else {
            return Ok(Some(format!("Invalid evidence receipt JSON: {file}")));
        };
        let current = snapshot(root, reports)?;
        if saved == current {
            return Ok(None);
        }
        if let Some(files) = saved["files"].as_object() {
            for f in current["files"]
                .as_object()
                .unwrap()
                .keys()
                .chain(files.keys())
            {
                if saved["files"].get(f) != current["files"].get(f) {
                    return Ok(Some(format!("Stale evidence receipt for {f}")));
                }
            }
        }
        Ok(Some(format!(
            "Invalid or stale evidence receipt (version or test report selection): {file}"
        )))
    }
    validate(root, reports).unwrap_or_else(|e| Some(format!("Cannot verify evidence receipt: {e}")))
}
fn cases(text: &str) -> Vec<(String, &'static str)> {
    if text.trim_start().starts_with('<') {
        let name = re(r#"\bname="([^"]*)""#);
        let class = re(r#"\bclassname="([^"]*)""#);
        let fail = re(r"<(failure|error)\b");
        let skip = re(r"<skipped\b");
        let decode = |v: &str| {
            v.replace("&quot;", "\"")
                .replace("&apos;", "'")
                .replace("&lt;", "<")
                .replace("&gt;", ">")
                .replace("&amp;", "&")
        };
        re(r"(?s)<testcase\b([^>]*?)(?:/>|>(.*?)</testcase>)")
            .captures_iter(text)
            .filter_map(|m| {
                let mut n = decode(&name.captures(&m[1])?[1]);
                if let Some(c) = class.captures(&m[1]).filter(|c| !c[1].is_empty()) {
                    n = format!("{} {n}", decode(&c[1]))
                }
                let b = m.get(2).map_or("", |v| v.as_str());
                Some((
                    n,
                    if fail.is_match(b) {
                        "failed"
                    } else if skip.is_match(b) {
                        "skipped"
                    } else {
                        "passed"
                    },
                ))
            })
            .collect()
    } else {
        let line = re(r"^(not )?ok\s*\d*\s*-?\s*(.*?)(?:\s+#\s*(.*))?$");
        let skip = re("(?i)^(skip|todo)");
        text.lines()
            .filter_map(|l| line.captures(l.trim()))
            .map(|m| {
                (
                    m[2].trim().into(),
                    if m.get(3).is_some_and(|v| skip.is_match(v.as_str())) {
                        "skipped"
                    } else if m.get(1).is_some() {
                        "failed"
                    } else {
                        "passed"
                    },
                )
            })
            .collect()
    }
}
pub fn verify(root: &Path, links: &[Value], reports: &[Value]) -> Vec<Value> {
    let mut found = false;
    let mut all = vec![];
    for f in reports {
        if let Ok(t) = read(root.join(s(f))) {
            found = true;
            all.extend(cases(&t))
        }
    }
    links.iter().map(|l|{
let mut v=subset(l,&["requirementId","source","test"]);let test=s(&l["test"]);
let matched:Vec<_>=all.iter().filter(|(name,_)|!test.is_empty()&&name.contains(test)).map(|(_,status)|*status).collect();
let status=if test.is_empty(){"invalid"}else if !found{"no-report"}else if matched.is_empty(){"missing"}else if matched.contains(&"failed"){"failed"}else if !matched.contains(&"passed"){"skipped"}else{"passed"};
v["status"]=json!(status);v["matched"]=json!(matched.len());v["ok"]=json!(status=="passed");
if status!="passed"{v["message"]=match status{"invalid"=>l["error"].clone(),"no-report"=>json!("no test report found; set testReports in formal/specify.json or pass --test-report"),_=>json!(format!("test \"{test}\" is {status}"))}}v
}).collect()
}
pub fn bindings(root: &Path, sections: &[Value], skip: bool) -> Vec<Value> {
    let mut out = vec![];
    for r in sections {
        let id = &r["requirementId"];
        let invalid = |kind: &str, msg: &str| json!({"requirementId":id,"kind":kind,"scope":"binding","valid":false,"detail":msg});
        for e in arr(&r["bindingErrors"]) {
            out.push(invalid("directive", s(e)))
        }
        for b in arr(&r["bindings"]) {
            let kind = opt(b, "tool", s(&b["kind"]));
            let report = &b["report"];
            let file = &b["file"];
            if let Err(e) = bound(root, s(file)) {
                out.push(invalid(kind, &e));
                continue;
            }
            if b["kind"] != "Evidence" || skip {
                continue;
            }
            if let Err(e) = bound(root, s(report)) {
                out.push(invalid(kind, &e));
                continue;
            }
            let opts = json!({"requirement":id,"report":report,"observations":report,"rules":file,"contract":file,"plan":file});
            match actions::run(kind, root, &opts) {
                Err(e) => out.push(invalid(kind, &e)),
                Ok((v, _)) => {
                    let failures = arr(&v["failures"])
                        .iter()
                        .map(|f| {
                            if f.is_string() {
                                s(f).to_owned()
                            } else if f["line"].is_number() {
                                format!("line {}: {}", f["line"], s(&f["message"]))
                            } else {
                                s(&f["message"]).to_owned()
                            }
                        })
                        .collect::<Vec<_>>()
                        .join(", ");
                    let detail = match kind {
                        "mutate" => v["message"]
                            .as_str()
                            .map(str::to_owned)
                            .unwrap_or_else(|| format!("{} killed", arr(&v["results"]).len())),
                        "refine" => format!("{}/{} cases {failures}", v["matched"], v["total"]),
                        _ => format!("{} observations {failures}", v["checked"]),
                    };
                    out.push(json!({"requirementId":id,"kind":kind,"valid":v["valid"],"scope":v["scope"],"detail":detail.trim()}))
                }
            }
        }
    }
    out
}

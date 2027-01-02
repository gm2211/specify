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
/// Full name (with the JUnit class prefix), status and the bare test name.
type Case = (String, &'static str, String);

/// Reads one JUnit XML or TAP report. An error means the run that wrote it did not finish.
fn cases(text: &str) -> Result<Vec<Case>, String> {
    if text.trim().is_empty() {
        Err("the report is empty".into())
    } else if text.trim_start().starts_with('<') {
        junit(text)
    } else {
        tap(text)
    }
}
fn junit(text: &str) -> Result<Vec<Case>, String> {
    // Test output quoted in CDATA or comments must not open or close elements.
    let text = re(r"(?s)<!\[CDATA\[.*?\]\]>|<!--.*?-->").replace_all(text, "");
    if text.contains("<![CDATA[") || text.contains("<!--") {
        return Err("unterminated CDATA section or comment".into());
    }
    let attribute = re(r#"([\w:.-]+)\s*=\s*(?:"([^"]*)"|'([^']*)')"#);
    let testcase = re(r"<testcase\b");
    let fail = re(r"<(failure|error)\b");
    let skip = re(r"<skipped\b");
    let decode = |v: &str| {
        v.replace("&quot;", "\"")
            .replace("&apos;", "'")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&amp;", "&")
    };
    let mut closed = 0;
    let mut out = vec![];
    // Quoted attribute values may hold ">".
    let element = r#"(?s)<testcase\b((?:[^>"']|"[^"]*"|'[^']*')*?)(?:/>|>(.*?)</testcase\s*>)"#;
    for m in re(element).captures_iter(&text) {
        let body = m.get(2).map_or("", |v| v.as_str());
        if testcase.is_match(body) {
            break;
        }
        closed += 1;
        let value = |key: &str| {
            attribute
                .captures_iter(&m[1])
                .find(|a| &a[1] == key)
                .map(|a| decode(a.get(2).or_else(|| a.get(3)).map_or("", |v| v.as_str())))
        };
        let Some(mut name) = value("name") else {
            continue;
        };
        let bare = name.clone();
        if let Some(class) = value("classname").filter(|c| !c.is_empty()) {
            name = format!("{class} {name}")
        }
        let status = if fail.is_match(body) {
            "failed"
        } else if skip.is_match(body) {
            "skipped"
        } else {
            "passed"
        };
        out.push((name, status, bare))
    }
    let end = text.trim_end();
    if closed != testcase.find_iter(&text).count()
        || re(r"<testsuites?\b").is_match(&text)
            && !re(r"(?:</testsuites?\s*>|<testsuites?\b[^<]*/>)$").is_match(end)
    {
        return Err("unterminated testcase or testsuite element".into());
    }
    Ok(out)
}
/// Results and plan of one TAP stream, grouped by the indentation of nested subtests.
#[derive(Default)]
struct Tap {
    versioned: bool,
    planned: bool,
    open: Vec<(usize, Option<usize>, usize)>,
}
impl Tap {
    fn level(&mut self, indent: usize) -> Result<&mut (usize, Option<usize>, usize), String> {
        self.close(indent + 1)?;
        if self.open.last().is_none_or(|l| l.0 < indent) {
            self.open.push((indent, None, 0));
        }
        Ok(self.open.last_mut().unwrap())
    }
    /// Closes every level indented at least `indent`.
    fn close(&mut self, indent: usize) -> Result<(), String> {
        while let Some(&(_, plan, count)) = self.open.last().filter(|l| l.0 >= indent) {
            if let Some(plan) = plan.filter(|p| *p != count) {
                return Err(format!("TAP plan expects {plan} results but found {count}"));
            }
            self.open.pop();
        }
        Ok(())
    }
    fn finish(&mut self) -> Result<(), String> {
        self.close(0)?;
        if self.versioned && !self.planned {
            return Err("the TAP stream ends without its plan".into());
        }
        Ok(())
    }
}
fn tap(text: &str) -> Result<Vec<Case>, String> {
    let line = re(r"^(not )?ok\s*\d*\s*-?\s*(.*?)(?:\s+#\s*(.*))?$");
    let result = re(r"^(?:not )?ok(?:\s|$)");
    let plan = re(r"^1\.\.(\d+)\s*(?:#.*)?$");
    let version = re(r"^TAP version \d+$");
    let skip = re("(?i)^(skip|todo)");
    let mut stream = Tap::default();
    let mut out = vec![];
    // The indentation of the last result, and of the open YAML diagnostic block.
    let (mut after, mut yaml) = (None, None);
    for raw in text.lines() {
        let l = raw.trim();
        let indent = raw.len() - raw.trim_start().len();
        if let Some(fence) = yaml {
            if l == "..." && indent == fence {
                yaml = None;
            }
            continue;
        }
        if l == "---" && after.take().is_some_and(|result| indent > result) {
            yaml = Some(indent);
            continue;
        }
        after = None;
        if l.starts_with("Bail out!") {
            return Err(l.into());
        }
        if version.is_match(l) && indent == 0 {
            stream.finish()?;
            stream = Tap {
                versioned: true,
                ..Tap::default()
            };
        } else if let Some(m) = plan.captures(l) {
            let count = m[1].parse().map_err(|_| format!("invalid TAP plan {l}"))?;
            stream.planned |= indent == 0;
            if stream.level(indent)?.1.replace(count).is_some() {
                return Err(format!("second TAP plan {l}"));
            }
        } else if result.is_match(l)
            && let Some(m) = line.captures(l)
        {
            stream.level(indent)?.2 += 1;
            after = Some(indent);
            let status = if m.get(3).is_some_and(|v| skip.is_match(v.as_str())) {
                "skipped"
            } else if m.get(1).is_some() {
                "failed"
            } else {
                "passed"
            };
            out.push((m[2].trim().into(), status, m[2].trim().into()))
        }
    }
    if yaml.is_some() {
        return Err("unterminated TAP diagnostic block".into());
    }
    stream.finish()?;
    Ok(out)
}
pub fn verify(root: &Path, links: &[Value], reports: &[Value]) -> Vec<Value> {
    let mut found = false;
    let mut incomplete = vec![];
    let mut all = vec![];
    for f in reports {
        let parsed = match fs::read(root.join(s(f))) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => Err(e.to_string()),
            Ok(data) => String::from_utf8(data)
                .map_err(|e| e.to_string())
                .and_then(|t| cases(&t)),
        };
        found = true;
        match parsed {
            Ok(c) => all.extend(c),
            Err(e) => incomplete.push(format!("{}: {e}", s(f))),
        }
    }
    links.iter().map(|l|{
let mut v=subset(l,&["requirementId","source","test"]);let test=s(&l["test"]);
// A selector names one test exactly: the full result name or, for JUnit, the bare test name.
// Without an exact match a substring still counts so existing selectors keep working, but the
// gate reports it (and refuses it for a selector the base lock does not already hold).
let pick=|f:&dyn Fn(&(String,&'static str,String))->bool|all.iter().filter(|c|!test.is_empty()&&f(c)).map(|c|c.1).collect::<Vec<_>>();
let mut matched=pick(&|c|c.0==test||c.2==test);let mut how="exact";
if matched.is_empty(){matched=pick(&|c|c.0.contains(test));how="legacy"}
let status=if test.is_empty(){"invalid"}else if !incomplete.is_empty(){"incomplete-report"}else if !found{"no-report"}else if matched.is_empty(){"missing"}else if matched.contains(&"failed"){"failed"}else if !matched.contains(&"passed"){"skipped"}else{"passed"};
v["status"]=json!(status);v["matched"]=json!(matched.len());if how=="legacy"&&!matched.is_empty(){v["match"]=json!("legacy-substring")}v["ok"]=json!(status=="passed");
if status!="passed"{v["message"]=match status{"invalid"=>l["error"].clone(),"incomplete-report"=>json!(incomplete.join("; ")),"no-report"=>json!("no test report found; set testReports in formal/specify.json or pass --test-report"),_=>json!(format!("test \"{test}\" is {status}"))}}v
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

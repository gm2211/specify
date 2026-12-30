use super::*;
fn short(t: &str) -> String {
    sha(t)[..16].into()
}
fn squash(t: &str) -> String {
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}
fn definition(source: &str, c: &Value) -> Option<String> {
    if c["tool"] == "lean" {
        return Some(source.into());
    }
    if c["tool"] != "quint" {
        return None;
    }
    let mut lines = source.lines();
    if let Some(main) = c["main"].as_str() {
        let module = re(r"^\s*module\s+(\w+)");
        lines.find(|line| module.captures(line).is_some_and(|m| &m[1] == main))?;
    }
    let decl = re(r"^\s*(?:pure\s+)?(?:val|def|temporal)\s+(\w+)");
    let next = re(
        r"^\s*(?:pure\s+)?(?:\}|(?:val|def|temporal|action|var|const|type|import|export|module|run|nondet|assume)\b)",
    );
    let ignore = re(r#""(?:[^"\\]|\\.)*"|//.*$"#);
    let mut depth = 0;
    let mut body = vec![];
    for line in lines.skip_while(|l| !decl.captures(l).is_some_and(|m| c["property"] == m[1])) {
        if !body.is_empty() && depth <= 0 && next.is_match(line) {
            break;
        }
        body.push(line);
        for ch in ignore.replace_all(line, "").chars() {
            match ch {
                '{' | '(' | '[' => depth += 1,
                '}' | ')' | ']' => depth -= 1,
                _ => (),
            }
        }
    }
    while body
        .last()
        .is_some_and(|x| x.trim().is_empty() || x.trim().starts_with("//"))
    {
        body.pop();
    }
    (!body.is_empty()).then(|| squash(&body.join(" ")))
}
/// The files a Quint model imports with `from`, followed through their own imports.
fn imports(root: &Path, model: &str) -> BTreeSet<String> {
    let token = re(r#"//[^\n]*|(?s:/\*.*?\*/)|"(?:[^"\\]|\\.)*"|\w+|\S"#);
    let mut found = BTreeSet::new();
    let mut queue = vec![model.to_owned()];
    while let Some(file) = queue.pop() {
        let Ok(source) = bound(root, &file).and_then(|p| read(&p)) else {
            continue;
        };
        let mut from = false;
        for t in token.find_iter(&source).map(|m| m.as_str()) {
            if t.starts_with("//") || t.starts_with("/*") {
                continue;
            }
            if from && t.starts_with('"') {
                let dep = import_path(&file, t.trim_matches('"'));
                if dep != model && found.insert(dep.clone()) {
                    queue.push(dep);
                }
            }
            from = t == "from";
        }
    }
    found
}
fn import_path(importer: &str, import: &str) -> String {
    let mut parts: Vec<&str> = importer.split('/').collect();
    parts.pop();
    for part in import.split('/') {
        match part {
            "" | "." => (),
            ".." if parts.last().is_some_and(|p| *p != "..") => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    let path = parts.join("/");
    if path.ends_with(".qnt") {
        path
    } else {
        path + ".qnt"
    }
}
fn hash(root: &Path, c: &Value) -> Result<String, String> {
    if c["tool"] == "ael" {
        let dir = root.join(s(&c["file"]));
        let mut tree = vec![];
        for p in files(&dir, &[])? {
            let name = p.strip_prefix(&dir).unwrap().to_string_lossy();
            if !name.starts_with(".gen/") && name != ".gitignore" {
                tree.push(json!([name, short(&read(&p)?)]))
            }
        }
        return Ok(format!("tree:{}", short(&json!(tree).to_string())));
    }
    let mut source = read(root.join(opt(c, "challenge", s(&c["file"]))))?;
    if let Some(recipe) = c["mutation"].as_str() {
        source = json!([source, read(root.join(recipe))?]).to_string()
    }
    Ok(definition(&source, c)
        .map(|d| short(&d))
        .unwrap_or_else(|| format!("file:{}", short(&source))))
}
fn key(c: &Value) -> String {
    let mut k = format!("{} {}", s(&c["tool"]), s(&c["file"]));
    match s(&c["tool"]) {
        "lean" => k += &format!(" {}", s(&c["property"])),
        "quint" => {
            k += &format!(
                " {} {} {}",
                s(&c["property"]),
                s(&c["kind"]),
                if c["mode"] == "simulate" {
                    "simulate"
                } else {
                    s(&c["backend"])
                }
            )
        }
        _ => (),
    }
    for field in ["challenge", "witness", "mutation", "main"] {
        if let Some(v) = c[field].as_str() {
            k += &format!(" {field}={v}")
        }
    }
    k
}
pub fn build_lock(root: &Path, scan: &Value) -> Result<Value, String> {
    let cfg = config(root)?;
    let mut req = json!({});
    let mut review = json!({});
    let mut ids: Vec<_> = arr(&scan["requirementIds"]).iter().collect();
    ids.sort_by_key(|v| s(v).to_lowercase());
    ids.dedup();
    for id in ids {
        let mut bindings = BTreeSet::new();
        let mut intent = vec![];
        for r in own(&scan["requirements"], id) {
            intent.push(squash(s(&r["text"])));
            for b in arr(&r["bindings"]) {
                let f = s(&b["file"]);
                bindings.insert(match s(&b["kind"]) {
                    "Evidence" => format!(
                        "{} {f} {} {}",
                        s(&b["tool"]),
                        s(&b["report"]),
                        binding_hash(root, f)
                    ),
                    "Dependency" => format!("Dependency {f} {}", binding_hash(root, f)),
                    kind => format!("{kind} {f}"),
                });
            }
        }
        let mut tests: Vec<_> = own(&scan["verifies"], id)
            .map(|v| opt(v, "test", s(&v["source"]["text"])).to_owned())
            .collect();
        if !tests.is_empty() {
            tests.extend(
                arr(&cfg["testReports"])
                    .iter()
                    .map(|r| format!("report: {}", s(r))),
            )
        }
        tests.sort();
        if let Some(receipt) = cfg["receipt"]
            .as_str()
            .filter(|_| !bindings.is_empty() || !tests.is_empty())
        {
            bindings.insert(format!("receipt: {receipt}"));
        }
        let mut bounds = vec![];
        let mut models = BTreeSet::new();
        let mut links = vec![];
        for c in own(&scan["references"], id).filter_map(|r| r.get("check")) {
            if c["tool"] == "quint" {
                let f = s(&c["file"]);
                models.insert(format!("{f} {}", binding_hash(root, f)));
                for dep in imports(root, f) {
                    models.insert(format!("{dep} {}", binding_hash(root, &dep)));
                }
                let b = subset(c, &["maxSteps", "samples", "seed"]);
                if b != json!({}) {
                    bounds.push(format!("{} {b}", key(c)))
                }
            }
            links.push(json!({"link":key(c),"expect":c["expect"],"definition":hash(root,c).unwrap_or_else(|_|"missing".into())}))
        }
        bounds.sort();
        links.sort_by_key(|l| s(&l["link"]).to_lowercase());
        review[s(id)] = json!({"intent":short(&json!(intent).to_string()),"tests":tests,"bindings":bindings,"bounds":bounds,"models":models});
        if own(&scan["requirements"], id).any(|r| r["invariant"] == true) {
            review[s(id)]["invariant"] = json!(true);
        }
        if !links.is_empty() {
            req[s(id)] = json!({"links":links})
        } else if let Some(w) = own(&scan["waivers"], id).next() {
            req[s(id)] = json!({"waived":w["reason"]});
            if let Some(exemption) = own(&scan["exemptions"], id).next() {
                req[s(id)]["unverified"] = exemption["reason"].clone();
            }
        }
    }
    Ok(json!({"version":2,"requirements":req,"review":review}))
}
/// Keep only weakenings of requirements this branch changed since it forked.
/// When the target moved on, the target's own spec changes would otherwise read
/// as this branch undoing them, for requirements the branch never touched.
pub fn own_weakenings(weakenings: Vec<Value>, fork: &Value, current: &Value) -> Vec<Value> {
    weakenings
        .into_iter()
        .filter(|w| {
            let id = s(&w["requirementId"]);
            ["requirements", "review"]
                .iter()
                .any(|f| fork[f][id] != current[f][id])
        })
        .collect()
}
pub fn diff_locks(base: &Value, current: &Value, covered: &HashSet<String>) -> Vec<Value> {
    let mut out = vec![];
    for field in ["requirements", "review"] {
        for (id, b) in base[field].as_object().into_iter().flatten() {
            let a = &current[field][id];
            let existing = |kind: &str| {
                out.iter()
                    .any(|w: &Value| w["requirementId"] == *id && w["kind"] == kind)
            };
            if field == "review" && (existing("waived") || existing("requirement-removed")) {
                continue;
            }
            let def = existing("definition-changed");
            let mut add = |kind: &str, detail: &str| {
                out.push(json!({"kind":kind,"requirementId":id,"detail":detail,"covered":covered.contains(id)}))
            };
            if field == "requirements" {
                if !b["links"].is_array() {
                    continue;
                }
                if a.is_null() {
                    add(
                        "requirement-removed",
                        "the requirement and its formal links are gone",
                    );
                    continue;
                }
                if !a["links"].is_array() {
                    add(
                        "waived",
                        &format!(
                            "formal links were replaced by a waiver ({})",
                            s(&a["waived"])
                        ),
                    );
                    continue;
                }
                for l in arr(&b["links"]) {
                    let k = s(&l["link"]);
                    match arr(&a["links"]).iter().find(|x| x["link"] == k) {
                        None => add("link-removed", k),
                        Some(n) if n["expect"] != l["expect"] => add(
                            "expect-flipped",
                            &format!(
                                "{k}: expect={} became expect={}",
                                s(&l["expect"]),
                                s(&n["expect"])
                            ),
                        ),
                        Some(n) if n["definition"] != l["definition"] => add(
                            "definition-changed",
                            &format!("{k}: the property text changed"),
                        ),
                        _ => (),
                    }
                }
            } else {
                if a.is_null() {
                    add("requirement-removed", "requirement removed");
                    continue;
                }
                if a["intent"] != b["intent"] {
                    add("intent-changed", "requirement text or scenario changed")
                }
                if b["invariant"] == true && a["invariant"] != true {
                    add(
                        "invariant-removed",
                        "the Invariant: yes marker was removed, so a test alone now covers it",
                    )
                }
                for k in ["tests", "bindings", "bounds", "models"] {
                    if (k == "models" && def) || a[k] == b[k] {
                        continue;
                    }
                    let delta = |u: &Value, v: &Value| {
                        json!(
                            arr(&u[k])
                                .iter()
                                .filter(|e| !arr(&v[k]).contains(e))
                                .collect::<Vec<_>>()
                        )
                    };
                    add(
                        &format!("{}-changed", if k == "models" { "model" } else { k }),
                        &format!("{k}: removed {}, added {}", delta(b, a), delta(a, b)),
                    )
                }
            }
        }
    }
    out
}

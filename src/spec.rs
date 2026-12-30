//! Read evidence directives without taking ownership of OpenSpec's Markdown format.
use regex::Regex;
use serde_json::{Value as V, json};
use std::{collections::HashSet, fs, path::Path, sync::LazyLock};

fn empty() -> V {
    json!({"requirements":[],"references":[],"requirementIds":[],"removedIds":[],"waivers":[],"verifies":[],"exemptions":[]})
}
fn push(v: &mut V, key: &str, item: V) {
    if v[key].is_null() {
        v[key] = json!([])
    }
    v[key].as_array_mut().unwrap().push(item)
}
fn valid_change(name: &str) -> bool {
    !matches!(name, "archive" | "" | "." | "..")
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}
pub fn changes(root: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(root.join("openspec/changes"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            (valid_change(&name)
                && entry.file_type().ok()?.is_dir()
                && entry.path().join("specs").exists())
            .then_some(name)
        })
        .collect();
    names.sort_by_key(|s| s.to_lowercase());
    names
}
fn directory(root: &Path, base: &Path) -> Result<V, String> {
    fn walk(root: &Path, base: &Path, dir: &Path, out: &mut V) -> std::io::Result<()> {
        let mut entries = fs::read_dir(dir)?.collect::<Result<Vec<_>, _>>()?;
        entries.sort_by_key(|e| e.file_name().to_string_lossy().to_lowercase());
        for entry in entries {
            let p = entry.path();
            let t = entry.file_type()?;
            if t.is_dir() {
                walk(root, base, &p, out)?
            } else if t.is_file() && entry.file_name() == "spec.md" {
                let cap = dir
                    .strip_prefix(base)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                let file = p
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                let mut doc = scan(
                    &fs::read_to_string(p)?,
                    if cap.is_empty() { "." } else { &cap },
                    &file,
                );
                for (k, list) in out.as_object_mut().unwrap() {
                    list.as_array_mut()
                        .unwrap()
                        .append(doc[k].as_array_mut().unwrap())
                }
            }
        }
        Ok(())
    }
    if !base.is_dir() {
        return Err(format!(
            "No OpenSpec specs at {}. Run `specify init` first.",
            base.display()
        ));
    }
    let mut out = empty();
    walk(root, base, base, &mut out).map_err(|e| e.to_string())?;
    Ok(out)
}
pub fn parse(root: &Path) -> Result<V, String> {
    let dir = root.join("openspec/specs");
    if !dir.exists() && root.join("formal/specify.baseline.json").exists() {
        Ok(empty())
    } else {
        directory(root, &dir)
    }
}
/// Verification tools that the specs and active changes link, each with its first requirement.
pub fn linked_tools(root: &Path) -> Result<std::collections::BTreeMap<String, String>, String> {
    let mut tools = std::collections::BTreeMap::new();
    let mut scans = vec![parse(root)?];
    for name in changes(root) {
        scans.push(overlay(root, &name)?)
    }
    for scan in scans {
        for r in scan["references"].as_array().into_iter().flatten() {
            if let Some(t) = r["check"]["tool"].as_str() {
                tools
                    .entry(t.to_owned())
                    .or_insert_with(|| r["requirementId"].as_str().unwrap_or_default().to_owned());
            }
        }
    }
    Ok(tools)
}
pub fn overlay(root: &Path, change: &str) -> Result<V, String> {
    let mut main = parse(root)?;
    if !valid_change(change) {
        return Err(format!("Invalid change name: {change}"));
    }
    let mut delta = directory(
        root,
        &root.join("openspec/changes").join(change).join("specs"),
    )?;
    let replaced: HashSet<String> = ["requirementIds", "removedIds"]
        .iter()
        .flat_map(|k| delta[*k].as_array().unwrap())
        .map(|v| v.as_str().unwrap().into())
        .collect();
    for (k, v) in main.as_object_mut().unwrap() {
        let list = v.as_array_mut().unwrap();
        list.retain(|item| {
            k != "removedIds"
                && !replaced.contains(
                    item.as_str()
                        .unwrap_or_else(|| item["requirementId"].as_str().unwrap()),
                )
        });
        list.append(delta[k].as_array_mut().unwrap());
        if k == "requirementIds" {
            let mut seen = HashSet::new();
            list.retain(|v| seen.insert(v.clone()))
        }
    }
    Ok(main)
}
fn unquote(s: &str) -> &str {
    let s = s.trim();
    s.strip_prefix('`')
        .and_then(|s| s.strip_suffix('`'))
        .unwrap_or(s)
        .trim()
}
fn safe(file: &str) -> bool {
    !file.contains(['\\', ':', '\0']) && file.split('/').all(|s| !matches!(s, "" | "." | ".."))
}
fn binding(kind: &str, body: &str, source: &V) -> Option<Result<V, String>> {
    static PROSE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^([a-zA-Z]+://|([Nn]ode|Express|Next|Vue|Nuxt)\.js$|v?\d+(\.\d+)+$)").unwrap()
    });
    let file = unquote(body).trim_start_matches("./");
    let quoted = body.starts_with('`') && body.ends_with('`');
    let fields: Vec<_> = body.split_whitespace().collect();
    let implementation = matches!(kind, "Implementation" | "Test-source" | "Test-file");
    if kind != "Evidence"
        && !quoted
        && (body
            .split_once("://")
            .is_some_and(|(scheme, _)| scheme.chars().all(|c| c.is_ascii_alphabetic()))
            || (fields.len() > 1 && !body.contains(['/', '.']))
            || (!implementation
                && (!fields.first().is_some_and(|s| s.contains(['/', '.']))
                    || PROSE.is_match(body))))
    {
        return None;
    }
    if kind == "Evidence" {
        if let [tool, file, report] = fields.as_slice()
            && matches!(*tool, "refine" | "mutate" | "conform")
            && safe(file)
            && safe(report)
        {
            return Some(Ok(
                json!({ "kind":kind,"tool":tool,"file":file,"report":report }),
            ));
        }
    } else if implementation || ((quoted || fields.len() == 1) && safe(file)) {
        let kind = if kind == "Test-file" {
            "Test-source"
        } else {
            kind
        };
        return Some(Ok(json!({"kind":kind,"file":file})));
    }
    Some(Err(format!(
        "{}:{}: invalid {kind} binding, use project-relative file paths",
        source["file"].as_str().unwrap(),
        source["line"]
    )))
}
pub fn scan(text: &str, capability: &str, file: &str) -> V {
    static HEADER: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^###\s+Requirement:(.*)$").unwrap());
    static CLOSE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s#+$").unwrap());
    static END: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(#{1,3})\s").unwrap());
    static REMOVED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^##\s+REMOVED\b").unwrap());
    static DIRECTIVE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^([-*+]\s+)?(?:\*\*|__)?(Formal|Verify|Invariant|Implementation|Test-source|Test-file|Dependency|Caller|Decision|Evidence):(?:\*\*|__)?\s*(.*)$").unwrap()
    });
    let mut out = empty();
    let mut section = None::<usize>;
    let mut removed = false;
    let mut fence = None;
    for (i, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        let marker = ["```", "~~~"].into_iter().find(|m| trimmed.starts_with(m));
        let prose = fence.is_some() || marker.is_some();
        if marker.is_some() && (fence.is_none() || fence == marker) {
            fence = if fence.is_some() { None } else { marker }
        }
        if !prose {
            let source = json!({"file":file,"line":i+1,"text":trimmed});
            if let Some(c) = HEADER.captures(line) {
                let name = CLOSE.replace(c[1].trim(), "");
                if !name.trim().is_empty() {
                    let id = format!("{capability}/{}", name.trim());
                    if removed {
                        push(&mut out, "removedIds", json!(id));
                        section = None
                    } else {
                        section = Some(out["requirements"].as_array().unwrap().len());
                        push(&mut out, "requirementIds", json!(id));
                        push(
                            &mut out,
                            "requirements",
                            json!({"requirementId":id,"source":source,"text":""}),
                        );
                    }
                    continue;
                }
            }
            if let Some(c) = END.captures(line) {
                section = None;
                if &c[1] == "##" {
                    removed = REMOVED.is_match(line)
                }
                continue;
            }
            if let Some(c) = DIRECTIVE.captures(trimmed) {
                let (kind, body) = (&c[2], c[3].trim());
                if matches!(kind, "Verify" | "Formal") {
                    let id = section
                        .map(|idx| out["requirements"][idx]["requirementId"].clone())
                        .unwrap_or_else(|| json!(format!("{capability}/(none)")));
                    let mut item = json!({"requirementId":id,"source":source});
                    let raw = unquote(body);
                    let mut words = raw.split_whitespace();
                    let first = words.next();
                    if section.is_none() {
                        item["error"] = json!(format!(
                            "{kind} line is not under a \"### Requirement:\" heading"
                        ))
                    } else if kind == "Verify" && first == Some("none") {
                        if let Some(reason) = raw[4..]
                            .trim()
                            .strip_prefix('(')
                            .and_then(|r| r.strip_suffix(')'))
                            .map(str::trim)
                            .filter(|r| !r.is_empty())
                        {
                            item["reason"] = json!(reason);
                            push(&mut out, "exemptions", item);
                            continue;
                        }
                        item["error"] = json!("Expected Verify: none (reason)")
                    } else if kind == "Verify" {
                        let name = if first == Some("test") {
                            raw[4..].trim()
                        } else {
                            ""
                        };
                        let name = ['\'', '"']
                            .into_iter()
                            .find_map(|q| name.strip_prefix(q)?.strip_suffix(q))
                            .unwrap_or(name)
                            .trim();
                        if name.is_empty() {
                            item["error"] = json!("Expected \"Verify: test <test name>\"")
                        } else {
                            item["test"] = json!(name)
                        }
                    } else if first == Some("none") {
                        let reason = words.collect::<Vec<_>>().join(" ");
                        let reason = reason
                            .strip_prefix('(')
                            .and_then(|s| s.strip_suffix(')'))
                            .unwrap_or(&reason)
                            .trim();
                        if !reason.is_empty() {
                            push(
                                &mut out,
                                "waivers",
                                json!({"requirementId":id,"reason":reason,"source":source}),
                            );
                            continue;
                        }
                        item["error"] = json!(
                            "A waiver needs a reason: \"Formal: none (why this is not modeled)\""
                        )
                    } else {
                        match formal(body) {
                            Ok(check) => item["check"] = check,
                            Err(e) => item["error"] = json!(e),
                        }
                    }
                    push(
                        &mut out,
                        if kind == "Formal" {
                            "references"
                        } else {
                            "verifies"
                        },
                        item,
                    );
                    continue;
                }
                // `Invariant: yes` marks a requirement that needs a formal model: a passing test
                // alone does not cover it. Other values are prose, so a sentence that happens to
                // start with "Invariant:" stays part of the requirement text.
                let answer = unquote(body).trim().to_ascii_lowercase();
                if kind == "Invariant"
                    && let Some(idx) = section
                    && matches!(answer.as_str(), "yes" | "no")
                {
                    if answer == "yes" {
                        let req = &mut out["requirements"][idx];
                        req["invariant"] = json!(true);
                        req["invariantSource"] = source;
                    }
                    continue;
                }
                if let Some(idx) = section
                    && kind != "Invariant"
                    && c.get(1).is_some()
                    && let Some(result) = binding(kind, body, &source)
                {
                    let req = &mut out["requirements"][idx];
                    push(req, "bindingSources", source);
                    match result {
                        Ok(v) => {
                            if !req["bindings"].as_array().is_some_and(|a| a.contains(&v)) {
                                push(req, "bindings", v)
                            }
                        }
                        Err(e) => push(req, "bindingErrors", json!(e)),
                    }
                    continue;
                }
            }
        }
        if let Some(idx) = section
            && let V::String(body) = &mut out["requirements"][idx]["text"]
        {
            body.push_str(line);
            body.push('\n')
        }
    }
    for req in out["requirements"].as_array_mut().unwrap() {
        req["text"] = json!(req["text"].as_str().unwrap().trim())
    }
    out
}
fn project(file: &str, ext: &str) -> bool {
    file.ends_with(ext)
        && !file.starts_with('/')
        && !file.contains('\\')
        && file.as_bytes().get(1) != Some(&b':')
        && !file.split('/').any(|p| p == "..")
}
pub fn formal(line: &str) -> Result<V, String> {
    let body = unquote(line);
    if body.contains("Formal:") {
        return Err("Several Formal: links share one line, often because a Markdown formatter joined them; put each on its own list item".into());
    }
    let mut fields = body.split_whitespace();
    let tool = fields.next().unwrap_or_default();
    let file = fields.next().unwrap_or_default();
    let property = fields.next().unwrap_or_default();
    let mut check = json!({"tool":tool,"file":file,"property":property,"expect":"holds"});
    match tool {
        "ael" => {
            if file != ".ael" || !property.is_empty() {
                return Err("Expected \"Formal: ael .ael\"".into());
            }
            check["property"] = json!("architecture");
            return Ok(check);
        }
        "lemmascript" => {
            if !project(file, ".ts") || !property.is_empty() {
                return Err("Expected \"Formal: lemmascript <project-relative file.ts>\"".into());
            }
            check["property"] = json!("module");
            return Ok(check);
        }
        "verus" => {
            let mutation = property.strip_prefix("mutation=").unwrap_or_default();
            if !project(file, ".rs")
                || fields.next().is_some()
                || (!property.is_empty() && !project(mutation, ".json"))
            {
                return Err(
                    "Expected \"Formal: verus <project-relative file.rs> [mutation=recipe.json]\""
                        .into(),
                );
            }
            check["property"] = json!("crate");
            if !mutation.is_empty() {
                check["expect"] = json!("fails");
                check["mutation"] = json!(mutation)
            }
            return Ok(check);
        }
        _ if property.is_empty() => {
            return Err("Expected a Formal link for quint, lean, lemmascript, verus or ael".into());
        }
        _ => (),
    }
    let mut bare = vec![];
    let mut options = vec![];
    for token in fields {
        if let Some((k, v)) = token.split_once('=') {
            if options.iter().any(|&(key, _)| key == k) {
                return Err(format!("Repeated option {k}"));
            }
            options.push((k, v))
        } else {
            bare.push(token)
        }
    }
    let get = |key: &str| options.iter().find(|(k, _)| *k == key).map(|(_, v)| *v);
    let (label, allowed) = match tool {
        "lean" => ("Lean", &["expect", "challenge", "witness"][..]),
        "quint" => (
            "Quint",
            &[
                "expect",
                "backend",
                "mode",
                "main",
                "max-steps",
                "samples",
                "seed",
            ][..],
        ),
        _ => {
            return Err(format!(
                "Unknown formal tool {tool}; use quint, lean, lemmascript, verus or ael"
            ));
        }
    };
    if tool == "lean" && !bare.is_empty() {
        return Err(format!("Unknown Lean option {}", bare[0]));
    }
    for (key, _) in &options {
        if !allowed.contains(key) {
            return Err(format!("Unknown {label} option {key}"));
        }
    }
    if tool == "lean" {
        if get("expect").unwrap_or("holds") != "holds" {
            return Err(
                "Lean links support expect=holds only; a theorem cannot be expected to fail".into(),
            );
        }
        if let Some(w) = get("witness")
            && (w.is_empty() || w == property || get("challenge").unwrap_or("").is_empty())
        {
            return Err("A distinct witness theorem requires a Lean challenge".into());
        }
        if let Some(c) = get("challenge") {
            if !project(file, ".lean")
                || !project(c, ".lean")
                || Path::new(file)
                    .components()
                    .filter(|v| !matches!(v, std::path::Component::CurDir))
                    .eq(Path::new(c)
                        .components()
                        .filter(|v| !matches!(v, std::path::Component::CurDir)))
            {
                return Err(
                    "Expected distinct project-relative Lean sources for solution and challenge"
                        .into(),
                );
            }
            check["challenge"] = json!(c);
            if let Some(w) = get("witness") {
                check["witness"] = json!(w)
            }
        }
        return Ok(check);
    }
    if bare.len() > 1 {
        return Err(format!("Unexpected tokens: {}", bare.join(" ")));
    }
    let kind = bare.first().copied().unwrap_or("invariant");
    if !matches!(kind, "invariant" | "temporal") {
        return Err(format!(
            "Unknown property kind {kind}; use invariant or temporal"
        ));
    }
    let choice = |key: &str, default: &'static str, other: &'static str| {
        let value = get(key).unwrap_or(default);
        if value == default || value == other {
            Ok(value)
        } else {
            Err(format!(
                "{key} must be one of {default}, {other}; got {value}"
            ))
        }
    };
    let expect = choice("expect", "holds", "fails")?;
    let mode = choice("mode", "verify", "simulate")?;
    let number = |k: &str| {
        get(k)
            .map(|n| {
                n.parse::<u64>()
                    .ok()
                    .filter(|_| n.bytes().all(|b| b.is_ascii_digit()))
                    .ok_or_else(|| format!("{k} must be a nonnegative integer"))
            })
            .transpose()
    };
    let (steps, samples, seed) = (number("max-steps")?, number("samples")?, number("seed")?);
    let mut result = json!({"tool":tool,"file":file,"property":property,"kind":kind,"mode":mode,"backend":"typescript","expect":expect});
    if mode == "simulate" {
        if get("backend").is_some() {
            return Err("backend applies to mode=verify only".into());
        }
        if kind == "temporal" {
            return Err("Temporal properties need mode=verify".into());
        }
        if steps.is_none() || samples.is_none() || seed.is_none() {
            return Err("mode=simulate requires max-steps, samples and seed".into());
        }
        result["maxSteps"] = json!(steps);
        result["samples"] = json!(samples);
        result["seed"] = json!(seed);
    } else {
        if samples.is_some() || seed.is_some() {
            return Err("samples and seed apply to mode=simulate only".into());
        }
        let backend = choice("backend", "tlc", "apalache")?;
        if backend == "tlc" && steps.is_some() {
            return Err(
                "TLC explores every reachable state; max-steps applies to apalache only".into(),
            );
        }
        result["backend"] = json!(backend);
        if backend == "apalache" {
            result["maxSteps"] = json!(steps.unwrap_or(10))
        }
    }
    if let Some(main) = get("main").filter(|s| !s.is_empty()) {
        result["main"] = json!(main)
    }
    Ok(result)
}

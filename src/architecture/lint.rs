//! Export the forbidden dependencies that AEL compiles into rules for each language's own linter,
//! so editors and lint runs report a boundary break before the gate does. AEL stays the source of
//! truth: the exported rules are derived from `ael map --json` and checked for drift.
use crate::{
    checks,
    common::{LINTERS, arr, err, s},
};
use regex::Regex;
use serde_json::{Value, json};
use std::{fs, path::Path};

const BEGIN: &str = "specify:begin:boundaries";
const END: &str = "specify:end:boundaries";

fn languages(linter: &str) -> &'static [&'static str] {
    match linter {
        "eslint" => &["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"],
        "depguard" => &["go"],
        _ => &["py"],
    }
}

/// Ask AEL for each component's owned globs and forbidden components.
pub(crate) fn map(root: &Path, bin: &str, ms: u64) -> Result<Value, String> {
    if !crate::workflow::local(root, ".ael/kcl.mod") {
        return Err(
            "Missing .ael/kcl.mod. Model components and forbidden dependencies first.".into(),
        );
    }
    let cache = tempfile::tempdir().map_err(err)?;
    let cache_dir = cache.path().to_string_lossy();
    let run = checks::with_env(
        root,
        bin,
        &["map", "--root", ".", "--no-daemon", "--json"],
        ms,
        &[("XDG_CACHE_HOME", &cache_dir)],
    );
    if run["exitCode"] != 0 || run["outputLimit"] == true || run["timedOut"] == true {
        return Err("AEL map failed. Check AEL installation and the .ael model.".into());
    }
    let map: Value = serde_json::from_str(s(&run["stdout"])).map_err(|_| "Invalid AEL map")?;
    if map["corpus_status"] != "complete" || !map["components"].is_array() {
        return Err("Incomplete AEL map".into());
    }
    Ok(map)
}

pub(crate) fn glob(pattern: &str) -> Regex {
    let mut out = String::from("^");
    let mut chars = pattern.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '*' if chars.peek() == Some(&'*') => {
                chars.next();
                if chars.peek() == Some(&'/') {
                    chars.next();
                    out.push_str("(?:.*/)?");
                } else {
                    out.push_str(".*");
                }
            }
            '*' => out.push_str("[^/]*"),
            '?' => out.push_str("[^/]"),
            c => out.push_str(&regex::escape(&c.to_string())),
        }
    }
    out.push('$');
    Regex::new(&out).expect("escaped glob")
}

/// Directory and file segments before the first wildcard, with whether the whole glob is literal.
fn literal_prefix(pattern: &str) -> (Vec<&str>, bool) {
    let parts: Vec<&str> = pattern.split('/').collect();
    let n = parts
        .iter()
        .position(|p| p.contains(['*', '?', '[', '{']))
        .unwrap_or(parts.len());
    (parts[..n].to_vec(), n == parts.len())
}

struct Rule<'a> {
    component: &'a str,
    owns: Vec<&'a str>,
    forbidden: Vec<(&'a str, Vec<&'a str>)>,
}

/// Owned globs that match at least one production source in this linter's languages.
fn rules<'a>(map: &'a Value, sources: &[String], linter: &str) -> Vec<Rule<'a>> {
    let exts = languages(linter);
    let relevant = |g: &str| {
        let re = glob(g);
        sources.iter().any(|f| {
            exts.contains(
                &Path::new(f)
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or(""),
            ) && re.is_match(f)
        })
    };
    let owns = |id: &str| -> Vec<&'a str> {
        arr(&map["components"])
            .iter()
            .find(|c| c["id"] == id)
            .map(|c| {
                arr(&c["owns"])
                    .iter()
                    .map(s)
                    .filter(|g| relevant(g))
                    .collect()
            })
            .unwrap_or_default()
    };
    arr(&map["components"])
        .iter()
        .filter_map(|c| {
            let rule = Rule {
                component: s(&c["id"]),
                owns: owns(s(&c["id"])),
                forbidden: arr(&c["forbids"])
                    .iter()
                    .map(|f| (s(f), owns(s(f))))
                    .filter(|(_, g)| !g.is_empty())
                    .collect(),
            };
            (!rule.owns.is_empty() && !rule.forbidden.is_empty()).then_some(rule)
        })
        .collect()
}

fn why(from: &str, to: &str) -> String {
    format!("component.{from} must not depend on component.{to} (.ael). Run ael contract <file>.")
}

fn eslint(rules: &[Rule]) -> String {
    let zones: Vec<Value> = rules
        .iter()
        .flat_map(|r| {
            r.forbidden.iter().map(|(to, from)| {
                json!({"target": r.owns, "from": from, "message": why(r.component, to)})
            })
        })
        .collect();
    serde_json::to_string_pretty(&json!({"zones": zones})).unwrap() + "\n"
}

fn go_module(root: &Path) -> Option<String> {
    let text = fs::read_to_string(root.join("go.mod")).ok()?;
    text.lines()
        .find_map(|l| l.trim().strip_prefix("module "))
        .map(|m| m.trim().trim_matches('"').to_owned())
}

fn go_package(module: &str, pattern: &str) -> Option<String> {
    let (mut dirs, literal) = literal_prefix(pattern);
    if literal {
        dirs.pop();
    }
    // An empty prefix would deny the root package and, by prefix, every package.
    (!dirs.is_empty()).then(|| format!("{module}/{}", dirs.join("/")))
}

fn depguard(root: &Path, rules: &[Rule], skipped: &mut Vec<String>) -> String {
    let Some(module) = go_module(root) else {
        if !rules.is_empty() {
            skipped.push("Go: no module path in go.mod at the project root".into());
        }
        return "rules: {}\n".into();
    };
    let q = |v: &str| serde_json::to_string(v).unwrap();
    let mut out = String::from("rules:\n");
    for r in rules {
        let mut deny = vec![];
        for (to, globs) in &r.forbidden {
            for g in globs {
                match go_package(&module, g) {
                    Some(pkg) if !deny.iter().any(|(p, _)| p == &pkg) => {
                        deny.push((pkg, why(r.component, to)))
                    }
                    Some(_) => {}
                    None => skipped.push(format!("Go: {g} in component.{to} has no package path")),
                }
            }
        }
        if deny.is_empty() {
            continue;
        }
        out.push_str(&format!("  ael-{}:\n    files:\n", r.component));
        for g in &r.owns {
            out.push_str(&format!("      - {}\n", q(&format!("**/{g}"))));
        }
        out.push_str("    deny:\n");
        for (pkg, desc) in deny {
            out.push_str(&format!(
                "      - pkg: {}\n        desc: {}\n",
                q(&pkg),
                q(&desc)
            ));
        }
    }
    if out == "rules:\n" {
        out = "rules: {}\n".into();
    }
    out
}

fn py_module(root: &Path, pattern: &str) -> Option<String> {
    let (mut parts, literal) = literal_prefix(pattern);
    if literal {
        let last = parts.pop()?.strip_suffix(".py")?;
        if last != "__init__" {
            parts.push(last);
        }
    }
    if parts.first() == Some(&"src") && !root.join("src/__init__.py").exists() {
        parts.remove(0);
    }
    (!parts.is_empty()).then(|| parts.join("."))
}

fn import_linter(root: &Path, rules: &[Rule], skipped: &mut Vec<String>) -> String {
    let mut module = |g: &str| {
        let m = py_module(root, g);
        if m.is_none() {
            skipped.push(format!("Python: {g} has no module path"));
        }
        m
    };
    let mut contracts = vec![];
    let mut roots: Vec<String> = vec![];
    for r in rules {
        let source: Vec<String> = r.owns.iter().filter_map(|g| module(g)).collect();
        for (to, globs) in &r.forbidden {
            let forbidden: Vec<String> = globs.iter().filter_map(|g| module(g)).collect();
            if source.is_empty() || forbidden.is_empty() {
                continue;
            }
            for m in source.iter().chain(&forbidden) {
                let top = m.split('.').next().unwrap().to_owned();
                if !roots.contains(&top) {
                    roots.push(top);
                }
            }
            let list = |v: &[String]| v.iter().map(|m| format!("\n    {m}")).collect::<String>();
            contracts.push(format!(
                "[importlinter:contract:ael-{}-{to}]\nname = {}\ntype = forbidden\nallow_indirect_imports = True\nsource_modules ={}\nforbidden_modules ={}\n",
                r.component,
                why(r.component, to),
                list(&source),
                list(&forbidden)
            ));
        }
    }
    if contracts.is_empty() {
        return String::new();
    }
    roots.sort();
    let roots: String = roots.iter().map(|m| format!("\n    {m}")).collect();
    format!(
        "[importlinter]\nroot_packages ={roots}\n\n{}",
        contracts.join("\n")
    )
}

/// Render the rules for one linter from an AEL map. Rust is never exported: Clippy configuration
/// cannot express module boundaries inside a crate, so AEL alone enforces them.
pub(crate) fn render(root: &Path, map: &Value, sources: &[String], linter: &str) -> Value {
    let rules = rules(map, sources, linter);
    let mut skipped = vec![];
    let config = match linter {
        "eslint" => eslint(&rules),
        "depguard" => depguard(root, &rules, &mut skipped),
        _ => import_linter(root, &rules, &mut skipped),
    };
    skipped.dedup();
    let pairs: usize = rules.iter().map(|r| r.forbidden.len()).sum();
    let rust = sources.iter().any(|f| f.ends_with(".rs"));
    json!({
        "linter": linter,
        "boundaries": pairs,
        "config": config,
        "skipped": skipped,
        "rust": if rust { json!("Rust boundaries stay on AEL: Clippy cannot express module boundaries") } else { Value::Null },
    })
}

/// The file with the exported rules in place. JSON files are owned whole; any other file keeps
/// its text outside a `# specify:begin:boundaries` region, whose indentation is preserved.
pub(crate) fn apply(path: &str, current: Option<&str>, config: &str) -> Result<String, String> {
    if path.ends_with(".json") {
        return Ok(config.to_owned());
    }
    let Some(text) = current else {
        return Ok(format!("# {BEGIN}\n{config}# {END}\n"));
    };
    let find = |m: &str| {
        let hits: Vec<usize> = text
            .match_indices(&format!("# {m}"))
            .map(|(i, _)| i)
            .collect();
        (hits.len() == 1).then(|| hits[0])
    };
    let (Some(i), Some(j)) = (find(BEGIN), find(END)) else {
        return Err(format!(
            "Add one `# {BEGIN}` and one `# {END}` line to {path} where the rules belong"
        ));
    };
    if j < i {
        return Err(format!("Malformed boundary markers in {path}"));
    }
    let line_start = text[..i].rfind('\n').map_or(0, |n| n + 1);
    let indent = &text[line_start..i];
    if !indent.trim().is_empty() {
        return Err(format!(
            "Put the boundary markers in {path} on their own lines"
        ));
    }
    let body_start = text[i..].find('\n').map_or(text.len(), |n| i + n + 1);
    let end_line = text[..j].rfind('\n').map_or(0, |n| n + 1);
    let body: String = config
        .lines()
        .map(|l| {
            if l.is_empty() {
                "\n".into()
            } else {
                format!("{indent}{l}\n")
            }
        })
        .collect();
    Ok(format!(
        "{}{body}{}",
        &text[..body_start],
        &text[end_line..]
    ))
}

/// `specify boundaries`: print, write or check the native lint rules derived from `.ael`.
pub(crate) fn run(root: &Path, o: &Value) -> Result<(Value, i32), String> {
    let linter = o["linter"]
        .as_str()
        .ok_or("Choose --linter eslint, depguard or import-linter")?;
    if !LINTERS.contains(&linter) {
        return Err(format!(
            "Unknown linter: {linter}. Use eslint, depguard or import-linter"
        ));
    }
    let bin = o["ael-bin"].as_str().unwrap_or("ael");
    let map = map(root, bin, 30_000)?;
    let mut out = render(root, &map, &super::sources(root)?, linter);
    let target = o["write"].as_str().or(o["check"].as_str());
    let mut code = 0;
    if let Some(path) = target {
        let file = root.join(path);
        let current = fs::read_to_string(&file).ok();
        let wanted = apply(path, current.as_deref(), s(&out["config"]))?;
        let fresh = current.as_deref() == Some(wanted.as_str());
        out["path"] = json!(path);
        out["status"] = json!(if fresh {
            "current"
        } else if o["write"].is_string() {
            "written"
        } else {
            "stale"
        });
        if !fresh {
            if o["write"].is_string() {
                fs::write(&file, wanted).map_err(err)?;
            } else {
                code = 1;
            }
        }
    }
    if matches!(s(&o["format"]), "text" | "markdown") && o["fields"].is_null() && target.is_none() {
        return Ok((json!(s(&out["config"]).trim_end()), code));
    }
    Ok((out, code))
}

/// Gate problems for each `architecture.lintExports` entry whose file no longer matches `.ael`.
pub(crate) fn stale(root: &Path, cfg: &Value, bin: &str, ms: u64) -> Vec<String> {
    let exports = arr(&cfg["architecture"]["lintExports"]);
    if exports.is_empty() {
        return vec![];
    }
    let (map, sources) = match map(root, bin, ms).and_then(|m| Ok((m, super::sources(root)?))) {
        Ok(v) => v,
        Err(e) => return vec![format!("Architecture: lint exports not checked: {e}")],
    };
    exports
        .iter()
        .filter_map(|e| {
            let (linter, path) = (s(&e["linter"]), s(&e["path"]));
            if !LINTERS.contains(&linter) || path.is_empty() {
                return Some(format!("Architecture: lintExports entries need a linter ({}) and a path", LINTERS.join(", ")));
            }
            let current = fs::read_to_string(root.join(path)).ok();
            let config = render(root, &map, &sources, linter);
            match apply(path, current.as_deref(), s(&config["config"])) {
                Ok(w) if current.as_deref() == Some(w.as_str()) => None,
                Ok(_) => Some(format!("Architecture: {path} is out of date with .ael. Run specify boundaries --linter {linter} --write {path}")),
                Err(e) => Some(format!("Architecture: {e}")),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (Value, Vec<String>) {
        let map = json!({"corpus_status":"complete","components":[
            {"id":"api","owns":["internal/api/**","web/api/**","app/api/**"],"forbids":["db"]},
            {"id":"daemon","owns":["internal/daemon/*.go","app/daemon.py"],"forbids":["db","api"]},
            {"id":"store","owns":["internal/store/**","web/store/**","app/store/**"]},
            {"id":"db","owns":["internal/db/**","web/db/**","app/db/**","src/db.rs"]}
        ]});
        let sources = [
            "internal/api/h.go",
            "internal/daemon/d.go",
            "internal/store/s.go",
            "internal/db/q.go",
            "web/api/h.ts",
            "web/store/s.ts",
            "web/db/q.ts",
            "app/api/__init__.py",
            "app/daemon.py",
            "app/store/s.py",
            "app/db/__init__.py",
            "src/db.rs",
        ];
        (map, sources.iter().map(|s| s.to_string()).collect())
    }

    #[test]
    fn boundary_lint_export() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::write(root.join("go.mod"), "module example.com/hab\n\ngo 1.23\n").unwrap();
        let (map, sources) = fixture();

        // ESLint: only TypeScript globs appear; the store gateway stays allowed.
        let es = render(root, &map, &sources, "eslint");
        let zones: Value = serde_json::from_str(s(&es["config"])).unwrap();
        assert_eq!(zones["zones"].as_array().unwrap().len(), 1);
        assert_eq!(zones["zones"][0]["target"], json!(["web/api/**"]));
        assert_eq!(zones["zones"][0]["from"], json!(["web/db/**"]));
        assert!(es["rust"].is_string());

        // depguard: package paths come from go.mod; the daemon may reach neither db nor api.
        let go = render(root, &map, &sources, "depguard");
        let cfg = s(&go["config"]);
        assert!(cfg.contains("  ael-api:\n    files:\n      - \"**/internal/api/**\""));
        assert!(cfg.contains("pkg: \"example.com/hab/internal/db\""));
        assert!(cfg.contains("  ael-daemon:\n    files:\n      - \"**/internal/daemon/*.go\""));
        assert!(cfg.contains("pkg: \"example.com/hab/internal/api\""));
        assert!(!cfg.contains("internal/store"));
        let parsed: Value = serde_yaml::from_str(cfg).unwrap();
        assert_eq!(
            parsed["rules"]["ael-daemon"]["deny"]
                .as_array()
                .unwrap()
                .len(),
            2
        );

        // import-linter: module names, with a literal module file and a package directory.
        let py = render(root, &map, &sources, "import-linter");
        let ini = s(&py["config"]);
        assert!(ini.starts_with("[importlinter]\nroot_packages =\n    app\n"));
        assert!(ini.contains("type = forbidden\nallow_indirect_imports = True\nsource_modules =\n    app.daemon\nforbidden_modules =\n    app.db\n"));
        assert!(ini.contains("[importlinter:contract:ael-api-db]"));
        assert_eq!(ini.matches("[importlinter:contract:").count(), 3);

        // Without go.mod the Go rules are skipped with a reason, never guessed.
        fs::remove_file(root.join("go.mod")).unwrap();
        let go = render(root, &map, &sources, "depguard");
        assert_eq!(go["config"], "rules: {}\n");
        assert_eq!(
            go["skipped"][0],
            "Go: no module path in go.mod at the project root"
        );
    }

    #[test]
    fn boundary_region_update() {
        let yaml = "version: \"2\"\nlinters:\n  settings:\n    depguard:\n      # specify:begin:boundaries\n      rules: {}\n      # specify:end:boundaries\n";
        let out = apply(".golangci.yml", Some(yaml), "rules:\n  a:\n    files: []\n").unwrap();
        assert_eq!(
            out,
            "version: \"2\"\nlinters:\n  settings:\n    depguard:\n      # specify:begin:boundaries\n      rules:\n        a:\n          files: []\n      # specify:end:boundaries\n"
        );
        assert_eq!(
            apply(".golangci.yml", Some(&out), "rules:\n  a:\n    files: []\n").unwrap(),
            out
        );
        assert!(
            apply(".golangci.yml", Some("linters: {}\n"), "x\n")
                .unwrap_err()
                .contains("Add one")
        );
        assert_eq!(
            apply(".importlinter", None, "x\n").unwrap(),
            "# specify:begin:boundaries\nx\n# specify:end:boundaries\n"
        );
        assert_eq!(apply("b.json", Some("old"), "{}\n").unwrap(), "{}\n");
        assert!(glob("src/**").is_match("src/a/b.ts"));
        assert!(glob("src/**/x.ts").is_match("src/x.ts"));
        assert!(!glob("src/*.ts").is_match("src/a/b.ts"));
    }

    #[test]
    fn lint_exports_config_accepted() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("formal")).unwrap();
        let load = |exports: Value| {
            let cfg = json!({"architecture":{"required":true,"lintExports":exports}});
            fs::write(root.join("formal/specify.json"), cfg.to_string()).unwrap();
            crate::common::config(root)
        };
        assert!(load(json!([])).is_ok());
        let entry = json!([{"linter":"eslint","path":".ael/boundaries.eslint.json"}]);
        assert_eq!(
            load(entry.clone()).unwrap()["architecture"]["lintExports"],
            entry
        );
        assert!(load(json!([{"linter":"depguard","path":".golangci.yml"}])).is_ok());
        for bad in [
            json!({}),
            json!([{"linter":"clippy","path":"x"}]),
            json!([{"linter":"eslint"}]),
            json!([{"linter":"eslint","path":"../x.json"}]),
            json!([{"linter":"eslint","path":"x.json","extra":1}]),
        ] {
            assert!(load(bad).unwrap_err().contains("lintExports"));
        }
    }

    #[cfg(unix)]
    #[test]
    fn boundary_exports_in_gate() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join(".ael")).unwrap();
        fs::write(root.join(".ael/kcl.mod"), "[package]").unwrap();
        for f in ["web/api/h.ts", "web/db/q.ts"] {
            fs::create_dir_all(root.join(f).parent().unwrap()).unwrap();
            fs::write(root.join(f), "").unwrap();
        }
        let bin = root.join("ael-stub");
        let (map, _) = fixture();
        fs::write(&bin, format!("#!/bin/sh\necho '{map}'\n")).unwrap();
        fs::set_permissions(&bin, fs::Permissions::from_mode(0o755)).unwrap();
        let bin = bin.to_str().unwrap();
        let cfg = json!({"architecture":{"lintExports":[{"linter":"eslint","path":"b.json"}]}});
        assert!(stale(root, &json!({}), bin, 5000).is_empty());
        assert!(stale(root, &cfg, bin, 5000)[0].contains("b.json is out of date with .ael"));
        let o = json!({"linter":"eslint","write":"b.json","ael-bin":bin,"format":"json"});
        assert_eq!(run(root, &o).unwrap().0["status"], "written");
        assert!(stale(root, &cfg, bin, 5000).is_empty());
        let o = json!({"linter":"eslint","check":"b.json","ael-bin":bin,"format":"json"});
        assert_eq!(run(root, &o).unwrap().1, 0);
        fs::write(root.join("b.json"), "{}").unwrap();
        assert_eq!(run(root, &o).unwrap().1, 1);
        let bad = json!({"architecture":{"lintExports":[{"linter":"clippy","path":"x"}]}});
        assert!(stale(root, &bad, bin, 5000)[0].contains("need a linter"));
        let broken = json!({"corpus_status":"partial","components":[]});
        fs::write(
            root.join("ael-stub"),
            format!("#!/bin/sh\necho '{broken}'\n"),
        )
        .unwrap();
        assert!(stale(root, &cfg, bin, 5000)[0].contains("Incomplete AEL map"));
    }
}

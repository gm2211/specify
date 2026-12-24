//! Ask the AEL compiler for ownership. Parsing KCL as text would count comments,
//! ignored paths, and inactive declarations as enforced boundaries.
pub(crate) mod lint;
use crate::{checks, workflow};
use serde_json::{Value, json};
use std::{path::Path, time::Instant};

fn extension(path: &str) -> &str {
    Path::new(path)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
}

// AEL 0.3, "ael doc languages".
pub(crate) fn supported(path: &str) -> bool {
    [
        "rs", "c", "h", "ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs", "go", "py",
    ]
    .contains(&extension(path))
}

pub(crate) fn inventory(root: &Path) -> Result<(Vec<String>, Vec<String>), String> {
    // Production inventory also includes templates, data and build inputs.
    // Keep the unsupported-language list explicit rather than waiving those.
    const OTHER: &[&str] = &[
        "cpp", "cc", "cxx", "hh", "hpp", "hxx", "m", "mm", "swift", "java", "kt", "kts", "scala",
        "cs", "fs", "vb", "php", "rb", "ex", "exs", "erl", "hs", "ml", "lua", "dart", "zig", "jl",
        "r", "R", "clj", "pl", "vue", "svelte", "sol", "cr", "nim", "groovy", "cob", "f90", "pas",
        "elm", "d", "odin", "hx", "sql",
    ];
    Ok(workflow::production_files(root, true)?
        .into_iter()
        .filter(|f| !f.starts_with("examples/"))
        .filter(|f| {
            supported(f)
                || OTHER.contains(&extension(f))
                || (!f.starts_with("scripts/") && matches!(extension(f), "sh" | "bash" | "ps1"))
        })
        .partition(|f| supported(f)))
}

pub(crate) fn sources(root: &Path) -> Result<Vec<String>, String> {
    inventory(root).map(|(sources, _)| sources)
}

pub(crate) fn inspect(root: &Path) -> Value {
    inspect_with(root, root, "ael", 30_000)
}

pub(crate) fn inspect_with(root: &Path, model_root: &Path, bin: &str, ms: u64) -> Value {
    let mut result =
        json!({"sources":[], "unsupported":[], "uncovered":[], "restricted":false, "error":null});
    match inventory(root) {
        Err(e) => result["error"] = json!(e),
        Ok((sources, unsupported)) => {
            result["unsupported"] = json!(unsupported);
            if !sources.is_empty() {
                match contracts(model_root, bin, ms, &sources) {
                    Ok((uncovered, restricted)) => {
                        result["uncovered"] = json!(uncovered);
                        result["restricted"] = json!(restricted);
                    }
                    Err(e) => {
                        result["error"] = json!(e);
                        result["uncovered"] = json!(sources);
                    }
                }
            }
            result["sources"] = json!(sources);
        }
    }
    result
}

fn contracts<'a>(
    root: &Path,
    bin: &str,
    ms: u64,
    sources: &'a [String],
) -> Result<(Vec<&'a str>, bool), String> {
    if !workflow::local(root, ".ael/kcl.mod") {
        return Err(
            "Missing .ael/kcl.mod. Model production components and forbidden dependencies.".into(),
        );
    }
    // AEL also maintains a per-user cache outside the project. Keep read-only
    // assessments isolated from the pinned launcher cache and other checkouts.
    let cache = tempfile::tempdir().map_err(crate::common::err)?;
    let cache_dir = cache.path().to_string_lossy();
    let start = Instant::now();
    let mut uncovered = vec![];
    let mut restricted = false;
    // Bound both argv and captured output. Share the timeout across batches.
    for batch in sources.chunks(128) {
        let mut args = vec!["contract", "--root", ".", "--no-daemon", "--json", "--"];
        args.extend(batch.iter().map(String::as_str));
        let remaining = ms.saturating_sub(start.elapsed().as_millis() as u64);
        if remaining == 0 {
            return Err("AEL contract timed out".into());
        }
        let run = checks::with_env(
            root,
            bin,
            &args,
            remaining,
            &[("XDG_CACHE_HOME", &cache_dir)],
        );
        if run["exitCode"] != 0 || run["outputLimit"] == true || run["timedOut"] == true {
            return Err("AEL contract failed. Check AEL installation and .ael model.".into());
        }
        let report: Value = serde_json::from_str(run["stdout"].as_str().unwrap_or_default())
            .map_err(|_| "Invalid AEL contract report")?;
        let items = report["items"]
            .as_array()
            .filter(|items| report["corpus_status"] == "complete" && items.len() == batch.len())
            .ok_or("Incomplete AEL contract report")?;
        for (file, item) in batch.iter().zip(items) {
            if item["status"] != "ok" || item["file"] != *file {
                return Err(format!("Missing AEL contract for {file}"));
            }
            let c = &item["contract"];
            if c["kind"] != "source"
                || c["ownership"] != "owned"
                || c["exists"] != true
                || c["boundaries_enforced"] != true
                || c["owners"].as_array().is_none_or(|o| o.is_empty())
            {
                uncovered.push(file.as_str());
                continue;
            }
            restricted |= c["forbids"].as_array().is_some_and(|rules| {
                rules.iter().any(|r| {
                    r["target"]
                        .as_str()
                        .is_some_and(|s| s.starts_with("component."))
                })
            });
        }
    }
    Ok((uncovered, restricted))
}

#[cfg(all(test, unix))]
#[test]
fn contract_coverage() {
    use std::{fs, os::unix::fs::PermissionsExt};
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::create_dir(root.join(".ael")).unwrap();
    fs::write(root.join(".ael/kcl.mod"), "[package]").unwrap();
    for path in ["a.go", "b.go", "c_test.go", "d.swift"] {
        fs::write(root.join(path), "").unwrap();
    }
    let bin = root.join("stub");
    let write = |items: &[Value]| {
        let report = json!({"corpus_status":"complete","items":items});
        fs::write(&bin, format!("#!/bin/sh\necho '{report}'\n")).unwrap();
        fs::set_permissions(&bin, fs::Permissions::from_mode(0o755)).unwrap();
    };
    let inspect = || inspect_with(root, root, bin.to_str().unwrap(), 5000);
    let owned = json!({"file":"a.go","status":"ok","contract":{"kind":"source","exists":true,
        "ownership":"owned","owners":[{"entity":"component.a"}],"boundaries_enforced":true,
        "forbids":[{"target":"component.b"}]}});
    write(std::slice::from_ref(&owned));
    assert!(inspect()["error"].is_string());
    write(&[
        owned,
        json!({"file":"b.go","status":"ok","contract":{"kind":"source","exists":true,
        "ownership":"ignored","boundaries_enforced":false}}),
    ]);
    let result = inspect();
    assert_eq!(result["restricted"], true);
    assert_eq!(result["sources"], json!(["a.go", "b.go"]));
    assert_eq!(result["uncovered"], json!(["b.go"]));
    assert_eq!(result["unsupported"], json!(["d.swift"]));
}

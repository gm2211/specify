use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, io::Write, path::Path};
type R<T> = Result<T, String>;
const CONFIG: &str = "formal/specify.json";
pub(crate) fn sha(s: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(s))
}
pub(crate) fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
pub(crate) fn arr(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
pub(crate) fn s(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
pub(crate) fn human(o: &Value) -> bool {
    matches!(s(&o["format"]), "text" | "markdown") && o["fields"].is_null()
}
pub(crate) fn create(p: &Path, text: &str) -> R<()> {
    fs::create_dir_all(p.parent().unwrap()).map_err(err)?;
    fs::File::create_new(p)
        .and_then(|mut f| f.write_all(text.as_bytes()))
        .map_err(err)
}
pub(crate) fn pretty(v: &Value) -> String {
    serde_json::to_string_pretty(v).unwrap() + "\n"
}
pub fn config(root: &Path) -> Result<Value, String> {
    let mut cfg = json!({"policy":"warn","testReports":[]});
    if !root.join(CONFIG).exists() {
        return Ok(cfg);
    }
    let raw = serde_json::from_str::<Value>(&fs::read_to_string(root.join(CONFIG)).map_err(err)?)
        .map_err(|e| format!("{CONFIG} is not valid JSON: {e}"))?;
    let obj = raw
        .as_object()
        .ok_or_else(|| format!("{CONFIG} must be a JSON object"))?;
    if obj.get("schemaVersion").is_some_and(|v| v != 1) {
        return Err(format!(
            "Unsupported {CONFIG} schema. Review migration before upgrading."
        ));
    }
    validate_gaps(&raw)?;
    let mut extra = vec![];
    for (k, v) in obj {
        match k.as_str() {
            "schemaVersion" => (),
            "policy" | "testReports" | "receipt" | "knownGaps" => cfg[k] = v.clone(),
            _ => extra.push(k.as_str()),
        }
    }
    if !extra.is_empty() {
        return Err(format!("{CONFIG} has unknown keys: {}", extra.join(", ")));
    }
    if !matches!(s(&cfg["policy"]), "strict" | "warn" | "incremental") {
        return Err(format!(
            "{CONFIG}: policy must be \"strict\", \"incremental\" or \"warn\""
        ));
    }
    if !cfg["testReports"].is_array() || arr(&cfg["testReports"]).iter().any(|v| !v.is_string()) {
        return Err(format!(
            "{CONFIG}: testReports must be a list of file paths"
        ));
    }
    if let Some(v) = cfg.get("receipt") {
        let f = s(v);
        if f.trim().is_empty()
            || f.starts_with('/')
            || f.contains('\\')
            || f.split('/').any(|p| p == "..")
            || regex::Regex::new("^[A-Za-z]:").unwrap().is_match(f)
        {
            return Err(format!(
                "{CONFIG}: receipt must be a project-relative file path"
            ));
        }
    }
    Ok(cfg)
}

pub(crate) fn validate_gaps(cfg: &Value) -> Result<(), String> {
    let Some(gaps) = cfg.get("knownGaps") else {
        return Ok(());
    };
    let mut seen = std::collections::HashSet::new();
    for gap in gaps.as_array().ok_or("knownGaps must be an array")? {
        let issue = s(&gap["issue"]);
        if !issue
            .strip_prefix('#')
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
            || !seen.insert(issue)
            || s(&gap["summary"]).trim().is_empty()
            || arr(&gap["paths"]).is_empty()
            || arr(&gap["paths"]).iter().any(|v| {
                let path = s(v);
                path.contains(['\\', ':', '\0'])
                    || path.split('/').any(|part| {
                        matches!(part, "" | "." | "..") || part.eq_ignore_ascii_case(".git")
                    })
            })
        {
            return Err("knownGaps requires unique #issue numbers, summaries and exact project-relative paths".into());
        }
    }
    Ok(())
}

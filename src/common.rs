use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, io::Write, path::Path};
type R<T> = Result<T, String>;
const CONFIG: &str = "formal/specify.json";
/// Linters that `specify boundaries` can export rules for.
pub(crate) const LINTERS: &[&str] = &["eslint", "depguard", "import-linter"];
/// Managed installer for verification tools.
pub(crate) const TOOLS_SCRIPT: &str = "formal/install-tools.sh";
/// Project-local tool folder that the installer fills and the CLI puts on PATH.
pub(crate) const TOOLS_BIN: &str = ".specify/tools/bin";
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
    let mut extra = vec![];
    for (k, v) in obj {
        match k.as_str() {
            "schemaVersion" => (),
            "changeReview" if v.is_boolean() => cfg[k] = v.clone(),
            "changeReview" => return Err(format!("{CONFIG}: changeReview must be boolean")),
            "reviewRecords"
                if v.as_str().is_some_and(|f| {
                    !f.trim_matches('/').is_empty()
                        && !f.starts_with('/')
                        && !f.contains('\\')
                        && f.split('/')
                            .all(|p| p != ".." && !p.eq_ignore_ascii_case(".git"))
                }) =>
            {
                cfg[k] = v.clone()
            }
            "reviewRecords" => {
                return Err(format!(
                    "{CONFIG}: reviewRecords must be a project-relative folder"
                ));
            }
            "ratchet"
                if v.as_object().is_some_and(|o| {
                    o.len() == 1 && matches!(o["floor"].as_str(), Some("incremental" | "strict"))
                }) =>
            {
                cfg[k] = v.clone()
            }
            "ratchet" => {
                return Err(format!(
                    "{CONFIG}: ratchet takes floor \"incremental\" or \"strict\""
                ));
            }
            "policy" | "testReports" | "receipt" | "architecture" => cfg[k] = v.clone(),
            "gate"
                if v.as_object().is_some_and(|o| {
                    o.iter().all(|(k, x)| {
                        matches!(k.as_str(), "record" | "pushRecords") && x.is_boolean()
                    })
                }) =>
            {
                cfg[k] = v.clone()
            }
            "gate" => {
                return Err(format!(
                    "{CONFIG}: gate takes record and pushRecords booleans"
                ));
            }
            "waivers" => {
                validate_waivers(v)?;
                cfg[k] = v.clone()
            }
            "linters" => {
                validate_linters(v)?;
                cfg[k] = v.clone()
            }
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
    if let Some(v) = cfg.get("receipt")
        && !relative_file(s(v))
    {
        return Err(format!(
            "{CONFIG}: receipt must be a project-relative file path"
        ));
    }
    if let Some(policy) = cfg.get("architecture") {
        let fields = policy.as_object().ok_or("architecture must be an object")?;
        for (key, value) in fields {
            let valid = match key.as_str() {
                "required" | "requireNegativeControl" => value == true,
                "tool" => value == "ael",
                "allowCoverageRegression" => value == false,
                "lintExports" => {
                    let entries = value.as_array().ok_or_else(|| {
                        format!("{CONFIG}: architecture.lintExports must be a list")
                    })?;
                    for e in entries {
                        let linters = LINTERS;
                        let ok = e.as_object().is_some_and(|o| {
                            o.len() == 2
                                && linters.contains(&s(&e["linter"]))
                                && relative_file(s(&e["path"]))
                        });
                        if !ok {
                            return Err(format!(
                                "{CONFIG}: architecture.lintExports entries take linter ({}) and path, a project-relative file",
                                linters.join(", ")
                            ));
                        }
                    }
                    true
                }
                "waiver" => value.as_object().is_some_and(|w| {
                    w.len() == 2
                        && ["reason", "reviewedBy"]
                            .iter()
                            .all(|k| !s(&value[k]).trim().is_empty())
                }),
                _ => false,
            };
            if !valid {
                return Err(format!(
                    "{CONFIG}: invalid architecture.{key}. Require AEL and its negative control, disallow coverage regression. Unsupported languages need waiver.reason and waiver.reviewedBy."
                ));
            }
        }
    }
    Ok(cfg)
}

/// A nonempty project-relative file path: not absolute, no `..` and no backslashes.
fn relative_file(f: &str) -> bool {
    !(f.trim().is_empty()
        || f.starts_with('/')
        || f.contains('\\')
        || f.split('/').any(|p| p == "..")
        || regex::Regex::new("^[A-Za-z]:").unwrap().is_match(f))
}

/// Validates the `waivers` section of formal/specify.json.
fn validate_waivers(v: &Value) -> Result<(), String> {
    let ok = v.as_object().is_some_and(|o| {
        o.len() == 1
            && o.get("approvers")
                .and_then(Value::as_array)
                .is_some_and(|a| !a.is_empty() && a.iter().all(|x| !s(x).trim().is_empty()))
    });
    ok.then_some(()).ok_or_else(|| {
        "formal/specify.json: waivers takes approvers, a nonempty list of GitHub logins".into()
    })
}

/// Validates the `linters` section of formal/specify.json.
fn validate_linters(v: &Value) -> Result<(), String> {
    let bad = || {
        Err("formal/specify.json: linters takes required (boolean) and waivers, each with language, reason and reviewedBy".to_owned())
    };
    let Some(obj) = v.as_object() else {
        return bad();
    };
    for (k, x) in obj {
        let ok = match k.as_str() {
            "required" => x.is_boolean(),
            "waivers" => x.as_array().is_some_and(|ws| {
                ws.iter().all(|w| {
                    w.as_object().is_some_and(|o| o.len() == 3)
                        && ["language", "reason", "reviewedBy"]
                            .iter()
                            .all(|f| !s(&w[*f]).trim().is_empty())
                })
            }),
            _ => false,
        };
        if !ok {
            return bad();
        }
    }
    Ok(())
}
/// Baseline format. Version 1 keyed recorded gaps by `[requirement, rule, message]`, so rewording
/// a message looked like a new gap. Version 2 keys them by stable identity.
pub(crate) const BASELINE_VERSION: u64 = 2;
/// A recorded gap's stable identity: requirement, rule and, for a per-property rule, the property.
pub(crate) fn baseline_identity(id: &str, rule: &str, property: Option<&str>) -> String {
    match property {
        Some(p) => json!([id, rule, p]),
        None => json!([id, rule]),
    }
    .to_string()
}
/// The identity of a version 1 key. A `no-before` message starts with the property name.
fn legacy_identity(k: &str) -> Option<String> {
    let parts: Vec<String> = serde_json::from_str(k).ok()?;
    let [id, rule, message] = parts.as_slice() else {
        return None;
    };
    let property = if rule == "no-before" {
        Some(message.split_once(" has no expect=fails link")?.0)
    } else {
        None
    };
    Some(baseline_identity(id, rule, property))
}
/// Reads a baseline ledger, translating version 1 keys to stable identities in place. Translation
/// keeps every hash, so it never adds a gap or changes a recorded one. The flag is true for
/// version 1. The architecture ledger is optional; the others are required.
pub(crate) fn read_baseline(text: &str) -> Option<(Value, bool)> {
    let hex = |x: &Value| {
        x.as_str().is_some_and(|h| {
            h.len() == 64 && h.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        })
    };
    let mut d: Value = serde_json::from_str(text).ok()?;
    let legacy = d["version"] == 1;
    if !(legacy || d["version"] == BASELINE_VERSION)
        || !["sources", "findings", "architecture"]
            .into_iter()
            .filter(|&k| k != "architecture" || d.get(k).is_some())
            .all(|k| d[k].as_object().is_some_and(|o| o.values().all(hex)))
    {
        return None;
    }
    if legacy {
        let mut findings = serde_json::Map::new();
        for (k, hash) in d["findings"].as_object()? {
            let id = legacy_identity(k)?;
            if findings.get(&id).is_some_and(|h| h != hash) {
                return None;
            }
            findings.insert(id, hash.clone());
        }
        d["findings"] = Value::Object(findings);
        d["version"] = json!(BASELINE_VERSION);
    }
    Some((d, legacy))
}
/// A version 1 baseline rewritten as version 2, for `upgrade` and `converge` to write in place.
/// The gate accepts the rewrite because identities and hashes are unchanged.
pub(crate) fn migrated_baseline(text: &str) -> Option<String> {
    let (d, legacy) = read_baseline(text)?;
    legacy.then(|| format!("{d:#}\n"))
}

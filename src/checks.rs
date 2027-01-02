use crate::{actions, spec, workflow};
use regex::Regex;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

use crate::verdict;
mod adapters;
mod control;
mod evidence;
mod lock;
pub(crate) mod records;
mod report;
mod runner;
pub(crate) mod shadow;
pub(crate) mod waivers;
pub use evidence::*;
pub use lock::*;
pub use runner::process;
pub(crate) use runner::with_env;
fn s(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
fn arr(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn re(r: &str) -> Regex {
    Regex::new(r).unwrap()
}
fn read(p: impl AsRef<Path>) -> Result<String, String> {
    fs::read_to_string(p.as_ref()).map_err(|e| format!("{}: {e}", p.as_ref().display()))
}
fn parse(t: &str) -> Result<Value, String> {
    serde_json::from_str(t).map_err(|e| e.to_string())
}
fn sha(t: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(t))
}
fn opt<'a>(o: &'a Value, key: &str, default: &'a str) -> &'a str {
    o[key].as_str().unwrap_or(default)
}
fn integer(o: &Value, k: &str, fallback: u64, max: u64) -> Result<u64, String> {
    if o.get(k).is_none() {
        return Ok(fallback);
    }
    let t = s(&o[k]);
    t.parse::<u64>()
        .ok()
        .filter(|i| t.bytes().all(|b| b.is_ascii_digit()) && *i >= 1 && *i <= max)
        .ok_or_else(|| format!("--{k} must be an integer between 1 and {max}"))
}
/// Concurrent checks when `--jobs` is absent: one per available core, at most eight.
pub(crate) fn default_jobs() -> u64 {
    thread::available_parallelism().map_or(1, |n| n.get().min(8) as u64)
}
fn own<'a>(v: &'a Value, id: &'a Value) -> impl Iterator<Item = &'a Value> {
    arr(v).iter().filter(move |x| x["requirementId"] == *id)
}
fn subset(v: &Value, keys: &[&str]) -> Value {
    Value::Object(
        keys.iter()
            .filter_map(|&k| v.get(k).map(|x| (k.into(), x.clone())))
            .collect(),
    )
}
fn files(dir: &Path, skip: &[&str]) -> Result<Vec<PathBuf>, String> {
    let mut out = vec![];
    for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
        let e = entry.map_err(|e| e.to_string())?;
        let t = e.file_type().map_err(|e| e.to_string())?;
        if t.is_file() {
            out.push(e.path())
        } else if t.is_dir() && !skip.contains(&e.file_name().to_string_lossy().as_ref()) {
            out.extend(files(&e.path(), skip)?)
        }
    }
    out.sort();
    Ok(out)
}
const CONFIG: &str = "formal/specify.json";
const LOCK: &str = "formal/specify.lock";
pub use crate::common::config;
pub fn policy(scan: &Value) -> Vec<Value> {
    let mut out = vec![];
    for id in arr(&scan["requirementIds"]) {
        // A per-property rule records its property: with the rule and requirement it is the gap's
        // baseline identity. The message is display text only.
        let mut add = |rule: &str, message: &str, property: Option<&str>| {
            let mut f = json!({"rule":rule,"requirementId":id,"message":message});
            if let Some(p) = property {
                f["property"] = json!(p)
            }
            out.push(f)
        };
        let mut refs = own(&scan["references"], id).peekable();
        let waived = own(&scan["waivers"], id).next().is_some();
        let exempt = own(&scan["exemptions"], id).count();
        let verified = own(&scan["verifies"], id).next().is_some();
        if exempt > 0 && (!waived || verified || exempt > 1 || refs.peek().is_some()) {
            add(
                "invalid-exemption",
                "Verify: none requires one modeling waiver and no test or formal links",
                None,
            );
        }
        if refs.peek().is_none() {
            if waived && !verified && exempt == 0 {
                add(
                    "no-verify",
                    "Formal: none waives modeling only. Add Verify: test <test name>",
                    None,
                );
            }
            let invariant = is_invariant(scan, id);
            if verdict::coverage_gap(invariant, false, verified, waived) {
                add(
                    "unlinked",
                    if invariant {
                        "is marked Invariant: yes, so it needs a Formal link or a reviewed \"Formal: none (reason)\" waiver"
                    } else {
                        "no Verify test, no Formal link and no waiver; add \"Verify: test <test name>\" or a Formal link"
                    },
                    None,
                )
            }
            continue;
        }
        if waived {
            add(
                "waived-with-links",
                "has both a waiver and Formal links; remove one",
                None,
            )
        }
        let checks: Vec<_> = refs.filter_map(|r| r.get("check")).collect();
        let mut seen = HashSet::new();
        for c in &checks {
            let p = s(&c["property"]);
            if c["tool"] == "quint"
                && c["expect"] == "holds"
                && seen.insert(p)
                && !checks
                    .iter()
                    .any(|v| v["tool"] == "quint" && v["property"] == p && v["expect"] == "fails")
            {
                add(
                    "no-before",
                    &format!(
                        "{p} has no expect=fails link, so nothing shows it can fail; link a before model or mutation"
                    ),
                    Some(p),
                )
            }
        }
        if !checks.is_empty() && !verified {
            add(
                "no-verify",
                "no Verify line ties its checks to a test; add \"Verify: test <test name>\"",
                None,
            )
        }
    }
    out
}
fn is_invariant(scan: &Value, id: &Value) -> bool {
    own(&scan["requirements"], id).any(|r| r["invariant"] == true)
}
/// `Formal: none` waivers that a `Verify: test` link already makes unnecessary: the requirement is
/// not an invariant and has no Formal link. They can be deleted.
pub fn redundant_waivers(scan: &Value) -> Vec<Value> {
    let mut out = vec![];
    for id in arr(&scan["requirementIds"]) {
        let formal = own(&scan["references"], id).next().is_some();
        let tested = own(&scan["verifies"], id).next().is_some();
        let exempt = own(&scan["exemptions"], id).next().is_some();
        for w in own(&scan["waivers"], id) {
            if !exempt && verdict::redundant_waiver(is_invariant(scan, id), formal, tested, true) {
                out.push(json!({"requirementId":id,"reason":w["reason"],"source":w["source"]}))
            }
        }
    }
    out
}
fn serialize(v: &Value) -> String {
    serde_json::to_string_pretty(v).unwrap() + "\n"
}
fn from_change(v: &Value) -> bool {
    s(&v["source"]["file"]).starts_with("openspec/changes/")
}
fn filtered(v: &Value, opts: &Value) -> bool {
    opts["tool"].is_null() || v["check"].is_null() || v["check"]["tool"] == opts["tool"]
}
fn scope(results: &[Value]) -> &'static str {
    if results
        .iter()
        .any(|v| matches!(s(&v["check"]["tool"]), "verus" | "ael" | "lemmascript"))
    {
        "linked-checks-only"
    } else {
        "formal-models-only"
    }
}
/// A `specify gate` invocation: the verdict, then a record of the run.
pub fn recorded_gate(root: &Path, opts: &Value) -> Result<(Value, i32), String> {
    let start = Instant::now();
    let mut summary = Value::Null;
    let out = run_with("gate", root, opts, &mut summary);
    match &out {
        Err(_) => records::record(root, opts, Err(()), start.elapsed()),
        // A repeated stop hook returns early without running the gate.
        Ok(_) if summary.is_null() => (),
        Ok(_) => records::record(root, opts, Ok(&summary), start.elapsed()),
    }
    out
}
pub fn run(cmd: &str, root: &Path, opts: &Value) -> Result<(Value, i32), String> {
    run_with(cmd, root, opts, &mut Value::Null)
}
fn run_with(
    cmd: &str,
    root: &Path,
    opts: &Value,
    verdict_out: &mut Value,
) -> Result<(Value, i32), String> {
    use std::io::{IsTerminal, stdin};
    if let Some(t) = opts["tool"].as_str()
        && !matches!(t, "quint" | "lean" | "verus" | "lemmascript" | "ael")
    {
        return Err("--tool must be one of quint, lean, lemmascript, verus, ael".into());
    }
    if let Some(t) = opts["policy"].as_str()
        && !matches!(t, "strict" | "warn" | "incremental")
    {
        return Err("--policy must be strict, incremental or warn".into());
    }
    let hook = opt(opts, "hook", "");
    if !matches!(hook, "" | "stop" | "pre-push") {
        return Err("--hook must be stop or pre-push".into());
    }
    if !re(r"^[\w./@^~-]+$").is_match(opt(opts, "base", "HEAD")) {
        return Err("--base must be a git ref".into());
    }
    if hook == "stop"
        && !stdin().is_terminal()
        && serde_json::from_reader::<_, Value>(stdin()).is_ok_and(|v| v["stop_hook_active"] == true)
    {
        return Ok((Value::Null, 0));
    }
    let ms = integer(opts, "timeout-ms", 60000, 600000)?;
    let jobs = integer(opts, "jobs", default_jobs(), 64)? as usize;
    if cmd == "receipt" {
        let cfg = config(root)?;
        if cfg["receipt"].is_null() {
            return Err("Configure receipt in formal/specify.json first".into());
        }
        bound(root, CONFIG)?;
        return Ok((snapshot(root, arr(&cfg["testReports"]))?, 0));
    }
    let scan = if let Some(change) = opts["change"].as_str() {
        spec::overlay(root, change)?
    } else {
        spec::parse(root)?
    };
    let summary = match cmd {
        "trace export" => return adapters::export(root, opts, &scan),
        "lock" => {
            let v = build_lock(root, &scan)?;
            let file = root.join(LOCK);
            let text = serialize(&v);
            let changed = read(&file).ok().as_ref() != Some(&text);
            if changed {
                fs::create_dir_all(file.parent().unwrap())
                    .and_then(|_| fs::write(&file, text))
                    .map_err(|e| e.to_string())?
            }
            return Ok((
                json!({"file":file,"requirements":v["requirements"].as_object().unwrap().len(),"changed":changed}),
                0,
            ));
        }
        "gate" => gate(root, opts, &scan, ms, jobs)?,
        "formal check" => {
            let refs = arr(&scan["references"])
                .iter()
                .filter(|r| filtered(r, opts))
                .cloned()
                .collect::<Vec<_>>();
            let results = runner::execute(root, opts, &refs, &HashSet::new(), ms, 1, false);
            let flags = results.iter().map(|r| r["ok"] == true).collect::<Vec<_>>();
            let ok = flags.iter().filter(|&&v| v).count();
            let unlinked = arr(&scan["requirementIds"])
                .iter()
                .filter(|id| {
                    ["references", "waivers"]
                        .iter()
                        .all(|&k| own(&scan[k], id).next().is_none())
                })
                .collect::<Vec<_>>();
            json!({"valid":verdict::valid(&flags),"scope":scope(&results),"root":root,"results":results,"unlinkedRequirementIds":unlinked,"waivers":scan["waivers"],"totals":{"checks":results.len(),"ok":ok,"notOk":results.len()-ok}})
        }
        _ => return Err(format!("Unknown command: {cmd}")),
    };
    if cmd == "gate" {
        verdict_out.clone_from(&summary);
        if let Some(path) = std::env::var_os(waivers::SUMMARY_ENV)
            && let Err(e) = fs::write(path, waivers::markdown(arr(&summary["waiverApprovals"])))
        {
            eprintln!("Waiver summary not written: {e}");
        }
    }
    let code = (summary["valid"] != true) as i32;
    if !hook.is_empty() {
        if code != 0 {
            eprintln!(
                "{}\n\nFix the failures above, then finish. Do not weaken a property, flip expect, or remove a link to pass.",
                report::format(&summary)
            )
        }
        return Ok((Value::Null, if hook == "stop" { 2 * code } else { code }));
    }
    if matches!(s(&opts["format"]), "text" | "markdown") && opts["fields"].is_null() {
        return Ok((json!(report::format(&summary)), code));
    }
    Ok((summary, code))
}
pub(crate) fn preview_architecture(root: &Path, cfg: &Value) -> Result<Value, String> {
    // Even contract inspection materializes .ael/.gen. Resolve ownership in a
    // disposable tree while enumerating the real checkout with its Git ignores.
    if !workflow::local(root, ".ael/kcl.mod") {
        return Ok(assessment(root, cfg, crate::architecture::inspect(root)));
    }
    let copy = tempfile::tempdir().map_err(crate::common::err)?;
    control::snapshot(root, copy.path())?;
    Ok(assessment(
        root,
        cfg,
        crate::architecture::inspect_with(root, copy.path(), "ael", 30000),
    ))
}
fn assessment(root: &Path, cfg: &Value, mut a: Value) -> Value {
    let mut gaps = Vec::new();
    if let Some(e) = a["error"].as_str() {
        gaps.push(e.to_owned());
    } else if !arr(&a["sources"]).is_empty() {
        if arr(&a["sources"]).len() == arr(&a["uncovered"]).len() {
            gaps.push("Bind at least one production file in .ael/".into());
        }
        if a["restricted"] != true {
            gaps.push("Declare a forbidden component dependency in .ael/".into());
        }
        if !workflow::local(root, ".ael/control.json") {
            gaps.push("Add .ael/control.json with a production source and forbidden import".into());
        }
    }
    if !arr(&a["unsupported"]).is_empty() {
        if let Some(w) = cfg["architecture"].get("waiver") {
            a["waiver"] = w.clone();
        } else {
            gaps.push(format!("Unsupported sources including {} require architecture.waiver with reason and reviewedBy",s(&a["unsupported"][0])));
        }
    }
    a["gaps"] = json!(gaps);
    a["check"] = json!("not run");
    a["negativeControl"] = json!("not run");
    a
}
pub(crate) fn architecture_summary(a: &Value) -> String {
    let total = arr(&a["sources"]).len();
    let unbound = arr(&a["uncovered"]).len();
    let mut msg = format!(
        "Architecture (AEL) — {}/{} supported files bound, {} unsupported. Check {}, negative control {}.",
        total.saturating_sub(unbound),
        total,
        arr(&a["unsupported"]).len(),
        s(&a["check"]),
        s(&a["negativeControl"])
    );
    if let Some(w) = a.get("waiver") {
        msg.push_str(&format!(
            " Unsupported sources waived by {} ({})",
            s(&w["reviewedBy"]),
            s(&w["reason"])
        ));
    }
    for gap in arr(&a["gaps"]) {
        msg.push_str(&format!("\n- {}", s(gap)));
    }
    for f in arr(&a["uncovered"]).iter().take(10) {
        msg.push_str(&format!("\n- Unbound {}", s(f)));
    }
    msg
}
fn check_code(outcome: &Value) -> &'static str {
    match s(&outcome["status"]) {
        "violated" => "check:violated",
        "holds" => "check:unexpected-pass",
        "timeout" => "check:timeout",
        _ => "check:error",
    }
}
fn verify_code(status: &str) -> &'static str {
    match status {
        "missing" => "verify:missing",
        "failed" => "verify:failed",
        "skipped" => "verify:skipped",
        "inexact" => "verify:inexact",
        "no-report" => "verify:no-report",
        "incomplete-report" => "verify:incomplete-report",
        _ => "verify:invalid",
    }
}
fn coverage_code(rule: &str) -> &'static str {
    match rule {
        "unlinked" => "coverage:unlinked",
        "no-before" => "coverage:no-before",
        "no-verify" => "coverage:no-verify",
        "waived-with-links" => "coverage:waived-with-links",
        "invalid-exemption" => "coverage:invalid-exemption",
        _ => "coverage:other",
    }
}
fn gate(root: &Path, opts: &Value, scan: &Value, ms: u64, jobs: usize) -> Result<Value, String> {
    let cfg = config(root)?;
    let mode = opt(opts, "policy", s(&cfg["policy"]));
    let strict = mode != "warn";
    let incremental = mode == "incremental";
    let base = opt(opts, "base", "HEAD");
    let changed = workflow::changed(root, base);
    if changed.is_none() {
        if workflow::revision(root, base).is_some() {
            return Err("Cannot enumerate changed files".into());
        }
        if opts["base"].is_string() {
            return Err(format!("Cannot resolve Git base {base}"));
        }
    }
    let skip = opts["skip-verify"] == true;
    let mut pending = arr(&scan["references"]).to_vec();
    let mut findings = policy(scan);
    let mut exemptions = arr(&scan["exemptions"]).to_vec();
    let mut sections = arr(&scan["requirements"]).to_vec();
    let mut links = arr(&scan["verifies"]).to_vec();
    let mut waived = arr(&scan["waivers"]).to_vec();
    for change in spec::changes(root) {
        let overlay = spec::overlay(root, &change)?;
        exemptions.extend(
            arr(&overlay["exemptions"])
                .iter()
                .filter(|x| from_change(x))
                .cloned(),
        );
        waived.extend(
            arr(&overlay["waivers"])
                .iter()
                .filter(|x| from_change(x))
                .cloned(),
        );
        for r in arr(&overlay["references"])
            .iter()
            .filter(|x| from_change(x))
        {
            let mut r = r.clone();
            r["change"] = json!(change);
            pending.push(r)
        }
        for (k, dest) in [("requirements", &mut sections), ("verifies", &mut links)] {
            dest.extend(arr(&overlay[k]).iter().filter(|x| from_change(x)).cloned())
        }
        let known: HashSet<_> = findings
            .iter()
            .map(|v| (v["rule"].clone(), v["requirementId"].clone()))
            .collect();
        for mut f in policy(&overlay) {
            if incremental && own(&overlay["requirements"], &f["requirementId"]).any(from_change)
                || !known.contains(&(f["rule"].clone(), f["requirementId"].clone()))
            {
                f["change"] = json!(change);
                findings.push(f)
            }
        }
    }
    let touched = |file: &str| {
        changed.as_ref().is_none_or(|set| {
            set.contains(file)
                || root.join(file).canonicalize().ok().is_some_and(|p| {
                    p.strip_prefix(root)
                        .is_ok_and(|rel| set.contains(rel.to_string_lossy().as_ref()))
                })
        })
    };
    let mut affected = HashSet::new();
    let mut deps = HashSet::new();
    for r in &sections {
        let id = s(&r["requirementId"]);
        for b in arr(&r["bindings"]) {
            if touched(s(&b["file"])) {
                affected.insert(id);
            }
            if b["kind"] == "Dependency" {
                deps.insert(id.to_string());
            }
        }
    }
    let selected: Vec<_> = pending
        .iter()
        .filter(|r| {
            opts["changed"] != true
                || matches!(s(&r["check"]["tool"]), "ael" | "verus" | "lemmascript")
                || r["check"]["challenge"].is_string()
                || affected.contains(s(&r["requirementId"]))
                || touched(s(&r["source"]["file"]))
                || touched(s(&r["check"]["file"]))
        })
        .collect();
    let refs = selected
        .iter()
        .copied()
        .filter(|r| filtered(r, opts))
        .cloned()
        .collect::<Vec<_>>();
    let results = runner::execute(root, opts, &refs, &deps, ms, jobs, true);
    let reports = opts["test-report"]
        .as_str()
        .map(|t| json!(t.split(',').filter(|x| !x.is_empty()).collect::<Vec<_>>()))
        .unwrap_or_else(|| cfg["testReports"].clone());
    let mut verify = verify(root, &links, arr(&reports));
    let current = build_lock(root, scan)?;
    let path = root.join(LOCK);
    let mut status = if !path.exists() {
        if current["requirements"] == json!({}) {
            "ok"
        } else {
            "missing"
        }
    } else if read(path)? != serialize(&current) {
        "stale"
    } else {
        "ok"
    };
    let mut weakenings = vec![];
    let mut base_lock = Value::Null;
    if let Some(files) = &changed
        && let Some(old) = workflow::file_at(root, base, LOCK)
    {
        match parse(&old) {
            Ok(v)
                if v["requirements"].is_object()
                    && (v["version"] == 1 || v["version"] == 2 && v["review"].is_object()) =>
            {
                weakenings = diff_locks(&v, &current, &workflow::covered(root, files));
                if let Some(fork) = workflow::fork_point(root, base)
                    .and_then(|f| workflow::file_at(root, &f, LOCK))
                    .and_then(|t| parse(&t).ok())
                {
                    weakenings = own_weakenings(weakenings, &fork, &current);
                }
                base_lock = v;
            }
            _ => status = "invalid",
        }
    }
    // A substring selector is tolerated only while the base lock already holds it. A new or
    // retargeted selector must name one test exactly, so it cannot borrow an unrelated result.
    for v in verify
        .iter_mut()
        .filter(|v| v["match"] == "legacy-substring")
    {
        let held = arr(&base_lock["review"][s(&v["requirementId"])]["tests"])
            .iter()
            .any(|t| t == &v["test"]);
        let test = s(&v["test"]).to_owned();
        if base_lock["version"] == 2 && !held {
            v["status"] = json!("inexact");
            v["ok"] = json!(false);
            v["message"] = json!(format!(
                "test \"{test}\" only matches part of a result name; a new or changed Verify selector must be the full test name"
            ));
        } else {
            v["message"] = json!(format!(
                "test \"{test}\" is a substring selector; replace it with the full test name"
            ));
            v["legacy"] = json!(true);
        }
    }
    let extra = sections
        .iter()
        .skip(arr(&scan["requirements"]).len())
        .filter(|r| {
            !findings
                .iter()
                .any(|f| f["change"].is_string() && f["requirementId"] == r["requirementId"])
        })
        .cloned()
        .collect::<Vec<_>>();
    let bin = opt(opts, "ael-bin", "ael");
    let mut architecture = assessment(
        root,
        &cfg,
        crate::architecture::inspect_with(root, root, bin, ms),
    );
    let baseline = workflow::assess_baseline(
        root,
        scan,
        base,
        incremental,
        !strict,
        &extra,
        &architecture,
    );
    let list = |k: &str| {
        arr(&baseline[k])
            .iter()
            .map(|v| s(v).to_owned())
            .collect::<Vec<_>>()
    };
    let mut failures = list("errors");
    // Stable codes and requirement ids for run records. Messages stay out of them.
    let mut codes: Vec<(&str, String)> = failures
        .iter()
        .map(|_| ("baseline", String::new()))
        .collect();
    let review = crate::review::enforce(root, base, &cfg, opts)?;
    codes.extend(review.iter().map(|_| ("review", String::new())));
    failures.extend(review);
    let mut warnings = list("warnings");
    macro_rules! problem {
        ($code:expr, $id:expr, $msg:expr) => {
            if strict {
                codes.push(($code, $id.to_string()));
                failures.push($msg)
            } else {
                warnings.push($msg)
            }
        };
    }
    for gap in arr(&architecture["gaps"]) {
        problem!("architecture", "", format!("Architecture: {}", s(gap)));
    }
    if !incremental
        && architecture["error"].is_null()
        && let Some(path) = arr(&architecture["uncovered"]).first()
    {
        problem!(
            "architecture:uncovered",
            "",
            format!(
                "Architecture: {} uncovered production files including {}",
                arr(&architecture["uncovered"]).len(),
                s(path)
            )
        );
    }
    if !arr(&architecture["sources"]).is_empty() && architecture["error"].is_null() {
        let check = results
            .iter()
            .find(|r| r["check"]["tool"] == "ael")
            .map(|r| r["outcome"].clone())
            .unwrap_or_else(|| adapters::ael(root, bin, ms));
        architecture["check"] = check["status"].clone();
        if check["status"] != "holds" {
            problem!(
                "architecture:check",
                "",
                format!("Architecture: {}", s(&check["message"]))
            );
        } else if architecture["restricted"] == true && workflow::local(root, ".ael/control.json") {
            match control::verify(root, bin, ms) {
                Ok(()) => architecture["negativeControl"] = json!("rejected forbidden import"),
                Err(e) => {
                    architecture["negativeControl"] = json!("failed");
                    problem!("architecture:control", "", format!("Architecture: {e}"));
                }
            }
        }
    }
    for p in crate::architecture::lint::stale(root, &cfg, bin, ms) {
        problem!("lint-export", "", p);
    }
    let (linters, lint_problems) = workflow::required_linters(root, &cfg, base);
    for p in lint_problems {
        problem!("linter", "", p);
    }
    // Without a commit to compare with there is no target branch and nothing to approve against.
    let reviews = waivers::reviews();
    let approvals = if changed.is_some() {
        waivers::assess(
            root,
            base,
            &waived,
            reviews.as_ref().unwrap_or(&Value::Null),
        )?
    } else {
        vec![]
    };
    let unapproved: Vec<_> = approvals
        .iter()
        .filter(|w| w["approval"] == "needs-approval")
        .collect();
    if !unapproved.is_empty() {
        let next = waivers::next_step(&waivers::approvers(root, base), base, reviews.as_ref());
        for w in unapproved {
            let id = s(&w["requirementId"]);
            let message = format!(
                "{id}: the {} waiver \"Formal: none ({})\" needs approval. {next}",
                s(&w["change"]),
                s(&w["reason"])
            );
            // Hooks run before there is a pull request to approve, so they must not block it.
            if opts["hook"].is_string() {
                warnings.push(message)
            } else {
                problem!("waiver:unapproved", id, message)
            }
        }
    }
    // Approval comes only from the target, never the proposed lock or a matching delta.
    for exemption in &exemptions {
        let id = s(&exemption["requirementId"]);
        if from_change(exemption)
            || base_lock["version"] != 2
            || base_lock["requirements"][id] != current["requirements"][id]
            || base_lock["review"][id] != current["review"][id]
        {
            problem!(
                "exemption",
                id,
                format!(
                    "{id}: Verify: none is not approved for this requirement at {base}. Add Verify: test <test name>"
                )
            )
        }
    }
    let mut evidence = bindings(root, &sections, skip);
    if !skip && cfg["receipt"].is_string() {
        let problem = check_receipt(root, arr(&reports));
        evidence.push(json!({"requirementId":"project","kind":"receipt","scope":"declared-files","valid":problem.is_none(),"detail":problem.as_deref().unwrap_or(s(&cfg["receipt"]))}))
    }
    for e in &evidence {
        if e["valid"] != true {
            let code = if e["kind"] == "receipt" {
                "evidence:receipt"
            } else {
                "evidence"
            };
            problem!(
                code,
                s(&e["requirementId"]),
                format!(
                    "{}: {} {}",
                    s(&e["requirementId"]),
                    s(&e["kind"]),
                    s(&e["detail"])
                )
            )
        }
    }
    for r in &results {
        if r["ok"] == true {
            continue;
        }
        let o = &r["outcome"];
        let label = format!(
            "{}: {}",
            s(&r["requirementId"]),
            opt(o, "message", s(&o["status"]))
        );
        if opts["hook"].is_string() && o["status"] == "unavailable" {
            warnings.push(format!(
                "{label} (run `bash {}`, then the full gate locally)",
                crate::common::TOOLS_SCRIPT
            ))
        } else if o["status"] == "unavailable" {
            codes.push(("check:unavailable", s(&r["requirementId"]).into()));
            failures.push(format!(
                "{label}. Run `bash {}` to install pinned tools into .specify/tools. If the install is blocked, keep the requirement and report it; the Specify CI workflow installs the same tools.",
                crate::common::TOOLS_SCRIPT
            ))
        } else {
            codes.push((check_code(o), s(&r["requirementId"]).into()));
            failures.push(label)
        }
    }
    for f in &findings {
        let id = &f["requirementId"];
        let change = f["change"]
            .as_str()
            .map(|c| format!(" (change {c})"))
            .unwrap_or_default();
        let msg = format!("{}{change}: {}", s(id), s(&f["message"]));
        if verdict::allow_coverage_gap(
            incremental,
            arr(&baseline["grandfathered"]).contains(id),
            !change.is_empty(),
        ) {
            warnings.push(format!("Baseline gap: {msg}"))
        } else {
            problem!(coverage_code(s(&f["rule"])), s(id), msg)
        }
    }
    let redundant = redundant_waivers(scan);
    if !redundant.is_empty() {
        let shown: Vec<_> = redundant
            .iter()
            .take(5)
            .map(|w| format!("{}:{}", s(&w["source"]["file"]), w["source"]["line"]))
            .collect();
        warnings.push(format!(
            "{} \"Formal: none\" waivers are redundant because a Verify test covers each requirement; delete those lines ({}{}). The JSON report lists them under redundantWaivers.",
            redundant.len(),
            shown.join(", "),
            if redundant.len() > shown.len() { ", ..." } else { "" }
        ))
    }
    for v in &verify {
        if v["legacy"] == true {
            warnings.push(format!("{}: {}", s(&v["requirementId"]), s(&v["message"])));
        }
        if v["ok"] == true {
            continue;
        }
        let label = format!(
            "{}: {}",
            s(&v["requirementId"]),
            opt(v, "message", s(&v["status"]))
        );
        if verdict::verify_failure_blocks_gate(strict, v["status"] == "invalid", skip) {
            codes.push((verify_code(s(&v["status"])), s(&v["requirementId"]).into()));
            failures.push(label)
        } else if !skip {
            warnings.push(label)
        }
    }
    if base_lock["version"] == 1 {
        warnings.push(format!(
            "{LOCK} at {base} is version 1, so changes to model files, bounds, tests and intent cannot be compared. Review them by hand; comparisons start once a version 2 lock is on the base."
        ))
    }
    match status {
        "missing" => problem!(
            "lock:missing",
            "",
            format!("{LOCK} is missing; run \"specify lock\" and commit it")
        ),
        "stale" => problem!(
            "lock:stale",
            "",
            format!("{LOCK} does not match the specs; run \"specify lock\" and commit it")
        ),
        "invalid" => problem!(
            "lock:invalid",
            "",
            format!("{LOCK} at {base} is not a readable lock")
        ),
        _ => (),
    }
    for w in &weakenings {
        if w["covered"] != true {
            problem!(
                "lock:weakening",
                s(&w["requirementId"]),
                format!(
                    "{}: {} without an OpenSpec change proposal ({})",
                    s(&w["requirementId"]),
                    s(&w["kind"]),
                    s(&w["detail"])
                )
            )
        }
    }
    let matrix = report::matrix(scan, &results, &verify);
    let count = matrix.len();
    if count > 0
        && !incremental
        && results.is_empty()
        && arr(&scan["waivers"]).is_empty()
        && arr(&scan["verifies"]).is_empty()
        && pending.is_empty()
    {
        codes.push(("coverage:none", String::new()));
        failures
            .push("No Verify, Formal or waiver lines found under any OpenSpec requirement".into())
    }
    let ok = results.iter().filter(|r| r["ok"] == true).count();
    codes.sort();
    codes.dedup();
    let failure_codes: Vec<_> = codes
        .into_iter()
        .map(|(code, id)| {
            if id.is_empty() {
                json!({"code":code})
            } else {
                json!({"code":code,"id":id})
            }
        })
        .collect();
    Ok(
        json!({"failureCodes":failure_codes,"valid":failures.is_empty(),"scope":if results.is_empty()&&!verify.is_empty(){"test-reports-only"}else{scope(&results)},"root":root,"architecture":architecture,"linters":linters,"policy":mode,"results":results,"skippedChecks":pending.len()-selected.len(),"cachedChecks":results.iter().filter(|r|r["cached"]==true).count(),"waivers":scan["waivers"],"waiverApprovals":approvals,"redundantWaivers":redundant,"unverified":exemptions,"findings":findings,"verify":verify,"evidence":evidence,"lock":{"status":status,"weakenings":weakenings},"matrix":matrix,"failures":failures,"warnings":warnings,"totals":{"requirements":count,"unverified":exemptions.len(),"checks":results.len(),"ok":ok,"notOk":results.len()-ok}}),
    )
}
#[cfg(test)]
mod tests;

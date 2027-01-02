use super::*;
use std::net::TcpListener;
mod proofs;
fn pending(evidence: &str) -> Value {
    json!({"status":"error","evidence":evidence,"stdout":"","stderr":"","durationMs":0,"exitCode":null})
}
fn outcome(mut v: Value, status: &str, msg: impl AsRef<str>) -> Value {
    v["status"] = json!(status);
    if !msg.as_ref().is_empty() {
        v["message"] = json!(msg.as_ref())
    }
    v
}
/// The tool's own error on one line: from its first error line on, or the end of its output.
fn detail(root: &Path, p: &Value) -> String {
    let text = format!("{}\n{}", s(&p["stderr"]), s(&p["stdout"]));
    let text = re(r"\x1b\[[0-9;]*[A-Za-z]").replace_all(&text, "");
    let text = text.replace(&format!("{}/", root.display()), "");
    let marks = re(r"^[\s^~|]*$");
    let lines: Vec<_> = text
        .lines()
        .map(str::trim)
        .filter(|l| !marks.is_match(l))
        .collect();
    let start = lines
        .iter()
        .position(|l| re(r"(?i)\berror\b|\bQNT\d+").is_match(l))
        .unwrap_or(lines.len().saturating_sub(4));
    let line = lines[start..]
        .iter()
        .take(4)
        .copied()
        .collect::<Vec<_>>()
        .join(" ");
    if line.chars().count() > 600 {
        format!("{}…", line.chars().take(600).collect::<String>())
    } else {
        line
    }
}
/// `what`, how the tool exited and the tool's own error.
fn explain(root: &Path, p: &Value, what: &str) -> String {
    let exit = p["exitCode"]
        .as_i64()
        .map_or("stopped by a signal".into(), |n| format!("exit {n}"));
    let detail = detail(root, p);
    if detail.is_empty() {
        format!("{what} ({exit}, no output)")
    } else {
        format!("{what} ({exit}): {detail}")
    }
}
/// A message when the tool itself never ran: the shell could not execute it, the system refused to
/// start it, or Node could not load its files. Says nothing about the checked source.
fn broken(root: &Path, p: &Value, tool: &str) -> Option<String> {
    let refused = p["exitCode"].is_null() && p["timedOut"] != true && p["message"].is_string();
    let reason = if refused {
        s(&p["message"]).to_owned()
    } else if matches!(p["exitCode"].as_i64(), Some(126 | 127))
        || p["exitCode"] != 0 && s(&p["stderr"]).contains("MODULE_NOT_FOUND")
    {
        explain(root, p, "the executable failed to start")
    } else {
        return None;
    };
    Some(format!(
        "{tool} is broken, so nothing was checked: {reason}. Repair it with `bash {} {}`",
        crate::common::TOOLS_SCRIPT,
        tool.to_lowercase()
    ))
}
fn capture(root: &Path, mut v: Value, p: &Value, tool: &str) -> Result<Value, Value> {
    for k in ["stdout", "stderr", "durationMs", "exitCode"] {
        v[k] = p[k].clone()
    }
    if p["unavailable"] == true {
        return Err(outcome(
            v,
            "unavailable",
            match tool {
                "LemmaScript" => "LemmaScript lsc is unavailable",
                "AEL" => "AEL executable is unavailable.",
                _ => s(&p["message"]),
            },
        ));
    }
    if p["outputLimit"] == true {
        return Err(outcome(
            v,
            "error",
            format!("{tool} output exceeded the 1 MiB limit"),
        ));
    }
    if p["timedOut"] == true {
        return Err(outcome(v, "timeout", format!("{tool} check timed out")));
    }
    if let Some(message) = broken(root, p, tool) {
        return Err(outcome(v, "error", message));
    }
    Ok(v)
}
pub(super) fn check(root: &Path, r: &Value, opts: &Value, ms: u64) -> Value {
    let c = &r["check"];
    let tool = s(&c["tool"]);
    let file = s(&c["file"]);
    let full = root.join(file);
    let bin = opt(
        opts,
        &format!("{tool}-bin"),
        if tool == "lemmascript" { "lsc" } else { tool },
    );
    match tool {
        "ael" => ael(root, bin, ms),
        "lemmascript" => proofs::lemma(root, file, bin, ms).unwrap_or_else(|e| {
            outcome(
                pending("typescript-verification"),
                "error",
                format!("Could not check LemmaScript source {file}: {e}"),
            )
        }),
        "verus" => {
            if let Some(recipe) = c["mutation"].as_str() {
                proofs::mutation(root, file, recipe, bin, ms).unwrap_or_else(|e| {
                    outcome(
                        pending("mutation"),
                        "error",
                        format!("Invalid mutation input: {e}"),
                    )
                })
            } else {
                proofs::verus(root, file, bin, ms)
            }
        }
        "lean" if c["challenge"].is_string() => actions::compare_lean(
            root,
            c,
            s(&c["challenge"]),
            opt(opts, "lake-bin", "lake"),
            ms,
        ),
        "lean" | "quint" => {
            let mut v = pending(if tool == "lean" {
                "proof"
            } else if c["mode"] == "simulate" {
                "simulation"
            } else if c["backend"] == "tlc" {
                "exhaustive-model-check"
            } else {
                "bounded-model-check"
            });
            v["statement"] = c["property"].clone();
            if tool == "quint" {
                v["scope"] = subset(
                    c,
                    &["mode", "backend", "kind", "maxSteps", "samples", "seed"],
                )
            }
            if !full.is_file() {
                return outcome(
                    v,
                    "error",
                    format!("Formal source file not found: {}", full.display()),
                );
            }
            if tool == "quint" {
                quint(root, &full, c, bin, ms, v)
            } else {
                proofs::lean(root, &full, c, bin, ms)
                    .unwrap_or_else(|e| outcome(pending("proof"), "error", e))
            }
        }
        _ => outcome(
            pending("proof"),
            "error",
            format!("Invalid Formal line: {}", opt(r, "error", "unparsed")),
        ),
    }
}
/// Local ports handed to Quint runs that are still in progress. Each run starts its own Apalache
/// server on its port, and Quint connects to any server already listening there, so two
/// concurrent runs must never share one.
static PORTS: std::sync::Mutex<BTreeSet<u16>> = std::sync::Mutex::new(BTreeSet::new());
pub(super) fn reserve_port() -> std::io::Result<std::net::SocketAddr> {
    for _ in 0..64 {
        let a = TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr())?;
        if PORTS.lock().unwrap().insert(a.port()) {
            return Ok(a);
        }
    }
    Err(std::io::Error::other("no unused local port"))
}
pub(super) fn release_port(port: u16) {
    PORTS.lock().unwrap().remove(&port);
}
fn quint(root: &Path, file: &Path, c: &Value, bin: &str, ms: u64, v: Value) -> Value {
    let mut held = None;
    let v = quint_with_endpoint(root, file, c, bin, ms, v, || {
        let a = reserve_port()?;
        held = Some(a.port());
        Ok(a)
    });
    if let Some(port) = held {
        release_port(port)
    }
    v
}
pub(super) fn quint_with_endpoint(
    root: &Path,
    file: &Path,
    c: &Value,
    bin: &str,
    ms: u64,
    v: Value,
    allocate: impl FnOnce() -> std::io::Result<std::net::SocketAddr>,
) -> Value {
    let sim = c["mode"] == "simulate";
    let prop = s(&c["property"]);
    let kind = format!("--{}", s(&c["kind"]));
    let steps = c
        .get("maxSteps")
        .map(Value::to_string)
        .unwrap_or_else(|| "10".into());
    let samples = c["samples"].to_string();
    let seed = c["seed"].to_string();
    let mut args = vec![
        if sim { "run" } else { "verify" },
        file.to_str().unwrap(),
        "--backend",
        s(&c["backend"]),
        &kind,
        prop,
    ];
    if sim || c["backend"] == "apalache" {
        args.extend(["--max-steps", &steps])
    }
    if sim {
        args.extend(["--max-samples", &samples, "--seed", &seed])
    }
    args.extend(["--verbosity", "3"]);
    if let Some(main) = c["main"].as_str() {
        args.extend(["--main", main])
    }
    let endpoint;
    if !sim {
        endpoint = match allocate() {
            Ok(a) => a.to_string(),
            Err(e) => {
                return outcome(
                    v,
                    "error",
                    format!("Could not allocate a local Apalache endpoint: {e}"),
                );
            }
        };
        args.extend(["--server-endpoint", &endpoint])
    }
    let p = process(root, bin, &args, ms);
    let mut v = match capture(root, v, &p, "Quint") {
        Ok(v) => v,
        Err(v) => return v,
    };
    let text = format!("{}\n{}", s(&p["stdout"]), s(&p["stderr"]));
    let success = text.contains("[ok] No violation found");
    let fails = text.contains("[violation] Found an issue")
        || text.contains("error: found a counterexample");
    if success && fails {
        return outcome(
            v,
            "error",
            "Quint emitted contradictory success and counterexample markers",
        );
    }
    if success && p["exitCode"] == 0 {
        return outcome(v, "holds", "");
    }
    if fails && p["exitCode"] != 0 {
        let start = re(r"^(State \d+:|\[State \d+\])");
        let end = re(
            r"^(\d+ states generated|Finished |Trace exploration|\[violation\]|\[ok\]|error:|Use --)",
        );
        let lines = text
            .lines()
            .skip_while(|l| !start.is_match(l.trim()))
            .take_while(|l| !end.is_match(l.trim()))
            .map(str::trim_end)
            .collect::<Vec<_>>()
            .join("\n");
        let trace: Vec<_> = lines.trim_end().lines().collect();
        if !trace.is_empty() {
            v["trace"] = json!(if trace.len() > 60 {
                format!(
                    "{}\n… {} more lines",
                    trace[..60].join("\n"),
                    trace.len() - 60
                )
            } else {
                trace.join("\n")
            })
        }
        return outcome(
            v,
            "fails",
            format!("Quint found a counterexample for {prop}"),
        );
    }
    outcome(
        v,
        "error",
        explain(
            root,
            &p,
            &format!("Quint did not report a result for {prop}"),
        ),
    )
}
pub(super) fn ael(root: &Path, bin: &str, ms: u64) -> Value {
    let v = pending("architecture");
    if !root
        .join(".ael")
        .symlink_metadata()
        .is_ok_and(|m| m.is_dir())
        || !root
            .join(".ael/kcl.mod")
            .symlink_metadata()
            .is_ok_and(|m| m.is_file() && m.len() > 0)
    {
        return outcome(
            v,
            "error",
            "AEL requires a nonempty .ael/kcl.mod in the project root.",
        );
    }
    let p = process(
        root,
        bin,
        &[
            "check",
            "--root",
            ".",
            "--no-daemon",
            "--strict",
            "--json",
            "--allow-spec-edit",
        ],
        ms,
    );
    let v = match capture(root, v, &p, "AEL") {
        Ok(v) => v,
        Err(v) => return v,
    };
    let Ok(d) = parse(s(&p["stdout"])) else {
        return outcome(v, "error", "AEL did not emit a valid JSON check report.");
    };
    let ds = arr(&d["diagnostics"]);
    if d["status"] != "evaluated"
        || d["strict"] != true
        || !d["diagnostics"].is_array()
        || ds.iter().any(|x| {
            !matches!(s(&x["severity"]), "info" | "warning" | "error")
                || s(&x["rule"]).is_empty()
                || s(&x["message"]).is_empty()
        })
    {
        return outcome(
            v,
            "error",
            "AEL did not emit a strict, evaluated check report.",
        );
    }
    let complete = d["entities"]
        .as_u64()
        .is_some_and(|n| n > 0 && n <= 9007199254740991)
        && [
            "spec_compile",
            "static_graph",
            "code_boundaries",
            "drift_and_pins",
        ]
        .iter()
        .all(|&k| d["phases"][k] == "ran");
    let failure = ds.iter().find(|x| x["severity"] != "info");
    if let Some(x) = failure.filter(|_| p["exitCode"] == 1) {
        return outcome(
            v,
            if complete { "fails" } else { "error" },
            format!("{} – {}", s(&x["rule"]), s(&x["message"])),
        );
    }
    if failure.is_some() || p["exitCode"] != 0 {
        return outcome(
            v,
            "error",
            "AEL did not complete a successful strict check.",
        );
    }
    if !complete {
        return outcome(
            v,
            "error",
            "AEL did not evaluate a nonempty model against source.",
        );
    }
    outcome(
        v,
        "holds",
        "AEL accepted the declared static architecture checks.",
    )
}
pub(super) fn export(root: &Path, opts: &Value, scan: &Value) -> Result<(Value, i32), String> {
    let count = integer(opts, "traces", 10, 1000)?.to_string();
    let steps = integer(opts, "max-steps", 20, 10000)?.to_string();
    let seed = opt(opts, "seed", "1");
    if seed.is_empty() || !seed.bytes().all(|b| b.is_ascii_digit()) {
        return Err("--seed must be a nonnegative integer".into());
    }
    let mut seen = HashSet::new();
    let mut models = vec![];
    let pattern = re(r"^trace-(\d+)\.itf\.json$");
    for r in arr(&scan["references"]) {
        let c = &r["check"];
        let file = s(&c["file"]);
        if c["tool"] != "quint" || c["expect"] != "holds" || !seen.insert((file, s(&c["main"]))) {
            continue;
        }
        let name = opt(
            c,
            "main",
            file.rsplit('/').next().unwrap().trim_end_matches(".qnt"),
        );
        let dir = root.join(opt(opts, "out", "formal/traces")).join(name);
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let list = || -> Result<Vec<PathBuf>, String> {
            let mut paths: Vec<_> = fs::read_dir(&dir)
                .map_err(|e| e.to_string())?
                .flatten()
                .filter(|e| pattern.is_match(&e.file_name().to_string_lossy()))
                .map(|e| e.path())
                .collect();
            paths.sort_by_key(|p| (p.as_os_str().len(), p.clone()));
            Ok(paths)
        };
        for path in list()? {
            fs::remove_file(path).map_err(|e| e.to_string())?
        }
        let source = root.join(file);
        let output = dir.join("trace-{seq}.itf.json");
        let mut args = vec![
            "run",
            source.to_str().unwrap(),
            "--backend",
            "typescript",
            "--max-samples",
            &count,
            "--n-traces",
            &count,
            "--max-steps",
            &steps,
            "--seed",
            seed,
            "--out-itf",
            output.to_str().unwrap(),
        ];
        if let Some(main) = c["main"].as_str() {
            args.extend(["--main", main])
        }
        let p = process(root, opt(opts, "quint-bin", "quint"), &args, 120000);
        let mut traces = vec![];
        for path in list()? {
            let mut itf = parse(&read(&path)?)?;
            itf["#meta"] = json!({"format":"ITF","source":file});
            fs::write(&path, format!("{itf}\n")).map_err(|e| e.to_string())?;
            traces.push(path.strip_prefix(root).unwrap_or(&path).to_owned())
        }
        let mut result = subset(c, &["file", "main"]);
        result["directory"] = json!(dir.strip_prefix(root).unwrap_or(&dir));
        result["traces"] = json!(traces);
        if p["exitCode"] != 0 || traces.is_empty() {
            let err = s(&p["stderr"]).trim();
            result["error"] = json!(opt(
                &p,
                "message",
                if err.is_empty() {
                    "Quint wrote no traces"
                } else {
                    err
                }
            ))
        }
        models.push(result)
    }
    let failed = models.is_empty() || models.iter().any(|m| m.get("error").is_some());
    Ok((json!({"models":models}), failed as i32))
}

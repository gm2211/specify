use super::*;
use proc_macro2::{Delimiter, TokenStream, TokenTree};
type ResultV = Result<Value, String>;
fn rust_problem(source: &str) -> Option<String> {
    let mut text = source.trim_start_matches('\u{feff}');
    if let Some(tail) = text.strip_prefix("#!")
        && !matches!(tail.parse::<TokenStream>().ok().and_then(|ts| ts.into_iter().next()), Some(TokenTree::Group(g)) if g.delimiter()==Delimiter::Bracket)
    {
        text = text.split_once('\n').map_or("", |(_, tail)| tail)
    }
    let Ok(tokens) = text.parse::<TokenStream>() else {
        return Some("Verus could not tokenize Rust source".into());
    };
    fn inspect(stream: TokenStream, attribute: bool, verifier: bool) -> Option<String> {
        let trees: Vec<_> = stream.into_iter().collect();
        let values: Vec<_> = trees
            .iter()
            .map(|t| match t {
                TokenTree::Ident(id) => id.to_string().trim_start_matches("r#").to_owned(),
                TokenTree::Punct(p) => p.to_string(),
                _ => String::new(),
            })
            .collect();
        let at = |i: usize| values.get(i).map_or("", String::as_str);
        for (i, t) in trees.iter().enumerate() {
            let word = at(i);
            let prev = if i == 0 { "" } else { at(i - 1) };
            if let TokenTree::Group(g) = t {
                let attr = attribute
                    || g.delimiter() == Delimiter::Bracket
                        && (prev == "#" || (prev == "!" && i >= 2 && at(i - 2) == "#"));
                if let Some(problem) = inspect(
                    g.stream(),
                    attr,
                    verifier || (attr && matches!(prev, "verus" | "verifier")),
                ) {
                    return Some(problem);
                }
            }
            if word == "mod" && !at(i + 1).is_empty() && at(i + 2) == ";" {
                return Some(format!(
                    "Verus requires standalone Rust source; out-of-line module {}",
                    at(i + 1)
                ));
            }
            if matches!(word, "include" | "include_str" | "include_bytes")
                && matches!(at(i + 1), "!" | "as")
            {
                return Some(format!(
                    "Verus requires standalone Rust source; {word}! is unsupported"
                ));
            }
            if attribute && word == "path" && (i == 0 || prev == ",") {
                return Some(
                    "Verus requires standalone Rust source; path attributes are unsupported".into(),
                );
            }
            if attribute && (word.starts_with("external") || matches!(word, "trusted" | "internal"))
            {
                if i >= 3
                    && prev == ":"
                    && at(i - 2) == ":"
                    && matches!(at(i - 3), "verifier" | "verus")
                {
                    return Some(format!("Verus source declares {}::{word}", at(i - 3)));
                }
                if verifier {
                    return Some(format!("Verus source declares verifier({word})"));
                }
            }
        }
        None
    }
    inspect(tokens, false, false)
}
pub(super) fn verus(root: &Path, file: &str, bin: &str, ms: u64) -> Value {
    let path = root.join(file);
    let v = pending("rust-verification");
    let Ok(text) = read(&path) else {
        return outcome(v, "error", format!("Could not read Verus source: {file}"));
    };
    if let Some(problem) = rust_problem(&text) {
        return outcome(v, "error", problem);
    }
    let p = process(
        root,
        bin,
        &[
            path.to_str().unwrap(),
            "--crate-type=lib",
            "--no-cheating",
            "--output-json",
        ],
        ms,
    );
    let v = match capture(root, v, &p, "Verus") {
        Ok(v) => v,
        Err(v) => return v,
    };
    let data = parse(s(&p["stdout"])).unwrap_or_default();
    let d = &data["verification-results"];
    if !p["exitCode"].is_null()
        && d["is-verifying-entire-crate"] == true
        && d["encountered-vir-error"] == false
        && ["verified", "errors"]
            .iter()
            .all(|&k| d[k].as_u64().is_some_and(|n| n <= 9007199254740991))
    {
        if p["exitCode"] == 0
            && d["success"] == true
            && d["encountered-error"] == false
            && d["errors"] == 0
        {
            return if d["verified"] == 0 {
                outcome(v, "error", "Verus verified no functions")
            } else {
                outcome(v, "holds", "")
            };
        }
        if p["exitCode"] != 0
            && d["success"] == false
            && d["encountered-error"] == true
            && d["errors"] != 0
        {
            return outcome(v, "fails", "Verus reported failed verification conditions");
        }
    }
    outcome(
        v,
        "error",
        "Verus did not report a valid whole-crate verification result",
    )
}
fn temp() -> Result<tempfile::TempDir, String> {
    tempfile::tempdir().map_err(|e| e.to_string())
}
fn write(p: &Path, text: &str) -> Result<(), String> {
    fs::write(p, text).map_err(|e| e.to_string())
}
pub(super) fn mutation(root: &Path, file: &str, recipe: &str, bin: &str, ms: u64) -> ResultV {
    let start = Instant::now();
    let source = read(root.join(file))?;
    let r = parse(&read(root.join(recipe))?)?;
    let from = s(&r["from"]);
    let to = s(&r["to"]);
    if from.is_empty()
        || !r["to"].is_string()
        || from == to
        || !source.contains(from)
        || source.find(from) != source.rfind(from)
    {
        return Ok(outcome(
            pending("mutation"),
            "error",
            "Mutation must change exactly one occurrence",
        ));
    }
    let dir = temp()?;
    let path = dir.path().join("subject.rs");
    write(&path, &source)?;
    let mut v = verus(root, path.to_str().unwrap(), bin, ms);
    v["evidence"] = json!("mutation");
    if v["status"] != "holds" {
        v["message"] = json!(format!(
            "Original did not verify: {}",
            opt(&v, "message", s(&v["status"]))
        ));
        if v["status"] == "fails" {
            v["status"] = json!("error")
        }
        return Ok(v);
    }
    write(&path, &source.replacen(from, to, 1))?;
    let remaining = ms.saturating_sub(start.elapsed().as_millis() as u64);
    if remaining == 0 {
        return Ok(outcome(
            pending("mutation"),
            "timeout",
            "Mutation check timed out",
        ));
    }
    let mut v = verus(root, path.to_str().unwrap(), bin, remaining);
    v["evidence"] = json!("mutation");
    v["durationMs"] = json!(start.elapsed().as_millis());
    if v["status"] == "holds" {
        v["message"] = json!("Verus accepted the mutant")
    }
    Ok(v)
}
pub(super) fn lean(root: &Path, file: &Path, c: &Value, bin: &str, ms: u64) -> ResultV {
    let start = Instant::now();
    let dir = temp()?;
    let d = dir.path();
    let suffix = sha(d.to_string_lossy().as_bytes());
    let module = format!("SpecifyProof{suffix}");
    let marker = format!("SPECIFY_PROOF_{suffix}:");
    let source = d.join(format!("{module}.lean"));
    let output = d.join(format!("{module}.olean"));
    let wrapper = d.join("SpecifyInspect.lean");
    fs::copy(file, &source).map_err(|e| e.to_string())?;
    write(
        &wrapper,
        &format!(
            r#"import Lean
import {module}
run_elab do
  let name := {}.toName
  let info ← Lean.getConstInfo name
  unless info.isTheorem do
    throwError "Specify target is not a theorem"
  let axioms ← Lean.collectAxioms name
  let statement ← Lean.Meta.MetaM.run' (Lean.Meta.ppExpr info.type)
  let certificate := Lean.Json.mkObj [
    ("theorem", Lean.toJson name.toString),
    ("statement", Lean.toJson statement.pretty),
    ("axioms", Lean.toJson (axioms.map Lean.Name.toString))]
  Lean.logInfo m!"{marker}{{certificate.compress}}"
"#,
            c["property"]
        ),
    )?;
    let mut path = d.display().to_string();
    if let Ok(value) = std::env::var("LEAN_PATH") {
        path.push(':');
        path.push_str(&value)
    }
    let mut v = pending("proof");
    let mut proof = String::new();
    for args in [
        vec![
            "--json",
            "-R",
            d.to_str().unwrap(),
            "-o",
            output.to_str().unwrap(),
            source.to_str().unwrap(),
        ],
        vec!["--json", wrapper.to_str().unwrap()],
    ] {
        let remaining = ms.saturating_sub(start.elapsed().as_millis() as u64);
        if remaining == 0 {
            return Ok(outcome(
                v,
                "timeout",
                "Lean check exceeded its total time limit.",
            ));
        }
        let p = runner::with_env(root, bin, &args, remaining, &[("LEAN_PATH", &path)]);
        for k in ["stdout", "stderr"] {
            v[k] = json!(format!("{}{}", s(&v[k]), s(&p[k])))
        }
        v["durationMs"] = json!(start.elapsed().as_millis());
        v["exitCode"] = p["exitCode"].clone();
        if p["outputLimit"] == true {
            return Ok(outcome(
                v,
                "error",
                "Lean output exceeded the capture limit; no proof result accepted.",
            ));
        }
        if p["unavailable"] != true
            && let Some(message) = broken(root, &p, "Lean")
        {
            return Ok(outcome(v, "error", message));
        }
        if p["exitCode"] != 0 || p["timedOut"] == true {
            return Ok(outcome(
                v,
                if p["unavailable"] == true {
                    "unavailable"
                } else if p["timedOut"] == true {
                    "timeout"
                } else {
                    "fails"
                },
                "Lean could not complete theorem validation.",
            ));
        }
        proof = s(&p["stdout"]).to_owned();
    }
    let mut certs = vec![];
    for line in proof.lines().filter(|l| !l.trim().is_empty()) {
        let diagnostic = parse(line)?;
        if diagnostic["severity"] == "error" {
            return Ok(outcome(
                v,
                "error",
                "Lean reported an error despite a zero exit code.",
            ));
        }
        if let Some(t) = s(&diagnostic["data"]).strip_prefix(&marker) {
            certs.push(parse(t)?)
        }
    }
    let [cert] = certs.as_slice() else {
        return Ok(outcome(
            v,
            "error",
            "Lean did not emit exactly one theorem certificate.",
        ));
    };
    if cert["theorem"] != c["property"]
        || s(&cert["statement"]).trim().is_empty()
        || !cert["axioms"].is_array()
        || arr(&cert["axioms"]).iter().any(|x| s(x).is_empty())
    {
        return Ok(outcome(
            v,
            "error",
            "Lean emitted an invalid theorem certificate.",
        ));
    }
    v["axioms"] = cert["axioms"].clone();
    v["statement"] = cert["statement"].clone();
    let extra: Vec<_> = arr(&cert["axioms"])
        .iter()
        .map(s)
        .filter(|x| !matches!(*x, "propext" | "Classical.choice" | "Quot.sound"))
        .collect();
    Ok(if extra.is_empty() {
        outcome(
            v,
            "holds",
            "Lean accepted the theorem using only standard axioms.",
        )
    } else {
        outcome(
            v,
            "fails",
            format!("Theorem relies on unaccepted axioms: {}.", extra.join(", ")),
        )
    })
}
fn class_head(text: &str) -> bool {
    let esc = re(r"\\u(?:([\da-fA-F]{4})|\{([\da-fA-F]+)\})");
    let decoded = esc.replace_all(text, |m: &regex::Captures| {
        u32::from_str_radix(m.get(1).or(m.get(2)).unwrap().as_str(), 16)
            .ok()
            .and_then(char::from_u32)
            .filter(char::is_ascii_lowercase)
            .map_or_else(|| m[0].to_string(), |c| c.to_string())
    });
    let stripped = re(r"(?s)/\*.*?\*/|//[^\r\n\u2028\u2029]*").replace_all(&decoded, " ");
    re(r"(?-u:\bclass\b)\s*(?:[\p{ID_Continue}$\u200C\u200D]+\s*)?(?:[<{]|(?:extends|implements)\b)").is_match(&stripped)
}
pub(super) fn lemma(root: &Path, file: &str, bin: &str, ms: u64) -> ResultV {
    let start = Instant::now();
    let mut v = pending("typescript-verification");
    if !file.ends_with(".ts") || Path::new(file).is_absolute() || file.split('/').any(|p| p == "..")
    {
        return Ok(outcome(
            v,
            "error",
            "LemmaScript requires a project-relative .ts file",
        ));
    }
    let Ok(path) = bound(root, file) else {
        return Ok(outcome(
            v,
            "error",
            "LemmaScript requires a file inside the project",
        ));
    };
    let text = read(path)?;
    if let Some(m) =
        re(r"//@\s+(assume|extern|skip|havoc|autohavoc|type|declare-type)\b").find(&text)
    {
        return Ok(outcome(
            v,
            "error",
            format!("LemmaScript source declares {}", m.as_str()),
        ));
    }
    if re(r"//@\s+verify\b").is_match(&text) {
        return Ok(outcome(
            v,
            "error",
            "LemmaScript does not allow selective //@ verify",
        ));
    }
    if class_head(&text) {
        return Ok(outcome(
            v,
            "error",
            "LemmaScript does not check class declarations",
        ));
    }
    let dir = temp()?;
    let d = dir.path();
    let snapshot = d.join(Path::new(file).file_name().unwrap());
    let config = d.join("lemmascript.json");
    write(&snapshot, &text)?;
    write(&config, r#"{"run-log":false,"unread-annotations":"error"}"#)?;
    write(
        &d.join("tsconfig.json"),
        r#"{"compilerOptions":{"noResolve":true}}"#,
    )?;
    let exe = if bin.contains('/') {
        root.join(bin)
    } else {
        bin.into()
    };
    let flag = format!("--config={}", config.display());
    let file = snapshot.to_str().unwrap();
    let mut unreported = String::new();
    for mut args in [
        vec!["info", "--typed", "--axioms"],
        vec!["check", "--backend=dafny", "--extra-flags=--json-output"],
    ] {
        let remaining = ms.saturating_sub(start.elapsed().as_millis() as u64);
        if remaining == 0 {
            return Ok(outcome(v, "timeout", "LemmaScript check timed out"));
        }
        args.extend([&flag, file]);
        let p = runner::with_env(
            d,
            exe.to_str().unwrap(),
            &args,
            remaining,
            &[("LSC_RUN_LOG", "false")],
        );
        v = match capture(d, v, &p, "LemmaScript") {
            Ok(v) => v,
            Err(v) => return Ok(v),
        };
        v["durationMs"] = json!(start.elapsed().as_millis());
        if args[0] == "info" {
            if p["exitCode"] != 0 {
                return Ok(outcome(
                    v,
                    "error",
                    explain(d, &p, "LemmaScript could not inspect the linked source"),
                ));
            }
            let i = parse(s(&p["stdout"])).unwrap_or_default();
            let empty = [
                &i["externs"],
                &i["dafny"]["axioms"],
                &i["dafny"]["unprobedAxioms"],
            ];
            if i["schema"] != 1
                || i["file"] != file
                || i["options"]["unread-annotations"] != "error"
                || !i["classes"].is_array()
                || !i["functions"].is_array()
                || empty.iter().any(|x| !x.is_array())
            {
                return Ok(outcome(
                    v,
                    "error",
                    "LemmaScript did not report strict typed Dafny metadata",
                ));
            }
            if empty.iter().any(|x| !arr(x).is_empty()) {
                return Ok(outcome(
                    v,
                    "error",
                    "LemmaScript reported external declarations or Dafny axioms",
                ));
            }
            if !arr(&i["classes"]).is_empty() {
                return Ok(outcome(
                    v,
                    "error",
                    "LemmaScript requires a standalone function module",
                ));
            }
            if !arr(&i["functions"])
                .iter()
                .any(|f| !arr(&f["ensures"]).is_empty())
            {
                return Ok(outcome(
                    v,
                    "error",
                    "LemmaScript selected no declaration with a postcondition",
                ));
            }
        } else {
            if p["exitCode"] == 1
                && re(r"(?m)^ERROR: `dafny` not found on PATH\b").is_match(s(&p["stderr"]))
            {
                return Ok(outcome(v, "unavailable", "Dafny is unavailable on PATH"));
            }
            unreported = explain(
                d,
                &p,
                "LemmaScript did not report a valid Dafny verification result",
            );
            let events = s(&p["stdout"])
                .lines()
                .filter(|l| l.starts_with('{'))
                .map(parse)
                .collect::<Result<Vec<_>, _>>()
                .unwrap_or_default();
            let statuses: Vec<_> = events.iter().filter(|e| e["type"] == "status").collect();
            let diagnostics: Vec<_> = events
                .iter()
                .filter(|e| e["type"] == "diagnostic")
                .map(|e| &e["value"])
                .collect();
            if let [status] = statuses.as_slice()
                && let Some(m) =
                    re(r"^Dafny program verifier finished with (\d+) verified, (\d+) errors?$")
                        .captures(s(&status["value"]).trim())
            {
                let count = |i: usize| m[i].parse::<u64>().ok().filter(|n| *n <= 9007199254740991);
                if p["exitCode"] == 0 && count(2) == Some(0) && diagnostics.is_empty() {
                    return Ok(if count(1).unwrap_or(0) > 0 {
                        outcome(v, "holds", "")
                    } else {
                        outcome(v, "error", "Dafny verified no declarations")
                    });
                }
                if p["exitCode"] == 1
                    && count(2).unwrap_or(0) > 0
                    && diagnostics
                        .iter()
                        .any(|d| d["severity"] == 1 && d["source"] == "Verifier")
                {
                    return Ok(outcome(
                        v,
                        "fails",
                        "Dafny reported failed verification conditions",
                    ));
                }
            }
        }
    }
    Ok(outcome(v, "error", unreported))
}

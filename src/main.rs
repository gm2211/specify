mod actions;
mod architecture;
mod checks;
mod common;
#[path = "actions/converge.rs"]
mod converge;
mod feedback;
mod guide;
#[path = "actions/install.rs"]
mod install;
mod review;
mod spec;
#[cfg(test)]
mod tests;
mod verdict;
mod workflow;

use serde_json::{Value as V, json};
use std::{
    env,
    io::{self, IsTerminal, Write},
    path::Path,
};

fn parse(args: &[String]) -> Result<(String, V, Option<String>), String> {
    let mut opts = json!({});
    let mut rest = vec![];
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        let flag = matches!(arg.as_str(), "--quiet" | "-q" | "--json");
        if flag || matches!(arg.as_str(), "--format" | "--output-format" | "--fields") {
            let key = arg.trim_start_matches('-');
            if opts.get(key).is_some() {
                return Err(format!("Repeated option: {arg}"));
            }
            opts[key] = if flag {
                json!(true)
            } else {
                value(iter.next(), arg)?
            };
        } else {
            rest.push(arg)
        }
    }
    let format = opts["format"]
        .as_str()
        .or(opts["output-format"].as_str())
        .unwrap_or(if opts["json"] == true || !io::stdout().is_terminal() {
            "json"
        } else {
            "text"
        });
    if !matches!(format, "json" | "ndjson" | "text" | "markdown") {
        return Err(format!("Unknown output format: {format}"));
    }
    opts["format"] = json!(format);
    if opts["q"] == true {
        opts["quiet"] = json!(true)
    }
    let mut iter = rest.into_iter().peekable();
    let mut name = iter.next().cloned().unwrap_or_else(|| "undefined".into());
    if matches!(name.as_str(), "formal" | "trace") {
        name.push(' ');
        name.push_str(iter.next().map(String::as_str).unwrap_or(""))
    }
    let entry = guide::commands()
        .iter()
        .find(|v| v["name"] == name)
        .ok_or_else(|| format!("Unknown or removed command: {name}. See docs/migration-0.8.md"))?;
    let topic = if matches!(name.as_str(), "guide" | "start")
        && iter.peek().is_some_and(|s| !s.starts_with('-'))
    {
        iter.next().cloned()
    } else {
        None
    };
    while let Some(arg) = iter.next() {
        let key = arg.trim_start_matches('-');
        let param = entry["parameters"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| arg.starts_with("--") && p["name"] == *arg)
            .ok_or_else(|| format!("Unknown option: {arg}"))?;
        if opts.get(key).is_some() {
            return Err(format!("Repeated option: {arg}"));
        }
        opts[key] = if param["type"] == "boolean" {
            json!(true)
        } else {
            value(iter.next(), arg)?
        };
    }
    if topic.is_some() && !opts["workflow"].is_null() {
        return Err("Choose either a guide topic or --workflow.".into());
    }
    Ok((name, opts, topic))
}
fn value(v: Option<&String>, arg: &str) -> Result<V, String> {
    v.filter(|s| !s.is_empty() && (!s.starts_with('-') || *s == "-"))
        .map(|s| json!(s))
        .ok_or_else(|| format!("Missing value for {arg}"))
}
fn field(mut v: &V, path: &str) -> Option<V> {
    for key in path.split(['.', '[', ']']).filter(|s| !s.is_empty()) {
        if v.is_array() && key == "length" {
            return Some(json!(v.as_array()?.len()));
        }
        v = if v.is_array() {
            v.get(key.parse::<usize>().ok()?)?
        } else {
            v.get(key)?
        };
    }
    Some(v.clone())
}
fn format_output(data: V, opts: &V) -> String {
    let v = match opts["fields"].as_str() {
        Some(keys) if keys.contains(',') => V::Object(
            keys.split(',')
                .filter_map(|k| Some((k.into(), field(&data, k)?)))
                .collect(),
        ),
        Some(key) => match field(&data, key) {
            Some(v) => v,
            None => return "undefined".into(),
        },
        None => data,
    };
    match opts["format"].as_str() {
        Some("ndjson") => {
            if let Some(items) = v.as_array() {
                items
                    .iter()
                    .map(V::to_string)
                    .collect::<Vec<_>>()
                    .join("\n")
            } else {
                v.to_string()
            }
        }
        Some("text" | "markdown") if v.is_string() => v.as_str().unwrap().into(),
        _ => serde_json::to_string_pretty(&v).unwrap(),
    }
}
fn execute(name: &str, root: &Path, o: &V, topic: Option<&str>) -> Result<(V, i32), String> {
    match name {
        "shadow" => checks::shadow::run(o),
        "start" | "review" => review::run(name, root, o, topic),
        "audit"
            if ["last", "commits", "base", "spec"]
                .iter()
                .any(|k| o.get(k).is_some()) =>
        {
            review::run(name, root, o, topic)
        }
        "feedback" => feedback::run(o),
        "boundaries" => architecture::lint::run(root, o),
        "capabilities" => Ok((guide::capabilities(o), 0)),
        "guide" if topic.is_some() || o.get("workflow").is_some() || o.get("root").is_some() => {
            Ok((guide::report(root, o, topic)?, 0))
        }
        "pr-spec" => Ok((V::String(workflow::pr_spec::preview(root, o)?), 0)),
        "init" => workflow::reports::run("start", root, o),
        "discover" if o.get("observations").is_some() => {
            if ["base", "changed", "deep", "area"]
                .iter()
                .any(|k| o.get(k).is_some())
            {
                return Err("Use inventory flags separately from --observations".into());
            }
            actions::run(name, root, o)
        }
        "discover" if o.get("requirement").is_some() => {
            Err("--requirement needs --observations for discovery".into())
        }
        "converge" => {
            let (v, code) = converge::run(root, o)?;
            let human =
                o["fields"].is_null() && matches!(o["format"].as_str(), Some("text" | "markdown"));
            Ok((
                if human {
                    json!(converge::render(&v))
                } else {
                    v
                },
                code,
            ))
        }
        "doctor" | "upgrade" => install::run(name, root, o, setup_inputs(root)?),
        "design" | "conform" | "refine" | "mutate" => actions::run(name, root, o),
        "gate" | "verify" => checks::recorded_gate(root, o),
        "gate-stats" => checks::records::stats(root, o),
        "formal check" | "lock" | "receipt" | "trace export" => checks::run(name, root, o),
        _ => workflow::reports::run(name, root, o),
    }
}
/// Setup reads verification state through the CLI so the two stay independent.
pub(crate) fn setup_inputs(root: &Path) -> Result<install::Inputs, String> {
    // The gate reports malformed specs. Setup reads the tools of whatever parses.
    let linked = spec::linked_tools(root).unwrap_or_default();
    Ok(install::Inputs::new(architecture::inventory(root)?, linked))
}
/// Put tools from `formal/install-tools.sh` first on PATH so checks find them.
fn local_tools(root: &Path) {
    let bin = root.join(common::TOOLS_BIN);
    if !bin.is_dir() {
        return;
    }
    let path = env::var_os("PATH").unwrap_or_default();
    if env::split_paths(&path).any(|p| p == bin) {
        return;
    }
    if let Ok(joined) = env::join_paths(std::iter::once(bin).chain(env::split_paths(&path))) {
        // SAFETY: called once from the main thread before any other thread starts.
        unsafe { env::set_var("PATH", joined) }
    }
}
fn cli(args: &[String]) -> Result<(String, i32), String> {
    if args
        .iter()
        .any(|s| matches!(s.as_str(), "--version" | "-V"))
    {
        return Ok((env!("CARGO_PKG_VERSION").into(), 0));
    }
    if args.is_empty() {
        return Ok((guide::registry().to_string(), 0));
    }
    if args.iter().any(|s| matches!(s.as_str(), "--help" | "-h")) {
        return Ok((guide::help(), 0));
    }
    let (name, o, topic) = parse(args)?;
    let root = std::path::absolute(o["root"].as_str().unwrap_or(".")).map_err(|e| e.to_string())?;
    let root = root.canonicalize().unwrap_or(root);
    local_tools(&root);
    let (data, code) = execute(&name, &root, &o, topic.as_deref())?;
    Ok((
        if o["quiet"] == true || data.is_null() {
            String::new()
        } else {
            format_output(data, &o)
        },
        code,
    ))
}
fn main() {
    let (out, code) = cli(&env::args().skip(1).collect::<Vec<_>>()).unwrap_or_else(|e| {
        eprintln!("{e}");
        (json!({"error":"invalid_input","message":e}).to_string(), 10)
    });
    if !out.is_empty() {
        let _ = writeln!(io::stdout(), "{out}");
    }
    std::process::exit(code)
}

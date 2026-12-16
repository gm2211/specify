use serde_json::{Value as V, json};
use std::{path::Path, sync::LazyLock};

static MANIFEST: LazyLock<V> =
    LazyLock::new(|| serde_json::from_str(include_str!("commands.json")).unwrap());
fn s(v: &V) -> &str {
    v.as_str().unwrap()
}
fn list(v: &V) -> &[V] {
    v.as_array().unwrap()
}
pub fn commands() -> &'static [V] {
    list(&MANIFEST["commands"])
}
pub fn registry() -> V {
    let topics: Vec<_> = list(&MANIFEST["topics"])
        .iter()
        .map(|t| json!({"topic":t["topic"],"purpose":t["purpose"]}))
        .collect();
    json!({"version":env!("CARGO_PKG_VERSION"),"topics":topics,"workflows":MANIFEST["workflows"],"commands":MANIFEST["commands"],"global_options":MANIFEST["global_options"],"exit_codes":MANIFEST["exit_codes"],"backends":MANIFEST["backends"]})
}
pub fn help() -> String {
    let mut out =
        "Specify — a spec-driven development gate for OpenSpec requirements\n\n".to_string();
    for c in commands() {
        out += &format!("  {:15} {}\n", s(&c["name"]), s(&c["description"]))
    }
    out + "\nGlobal options: --format json|text|markdown|ndjson, --fields paths, --quiet\nRun without arguments for the JSON command manifest. Migration: docs/migration-0.8.md"
}
pub fn topic(name: &str) -> Result<V, String> {
    let topics = list(&MANIFEST["topics"]);
    let flow = topics.iter().find(|t| t["topic"] == name).ok_or_else(|| {
        format!(
            "Unknown guide topic. Choose {}",
            topics
                .iter()
                .map(|t| s(&t["topic"]))
                .collect::<Vec<_>>()
                .join(", ")
        )
    })?;
    let mut out = json!({"version":env!("CARGO_PKG_VERSION")});
    out.as_object_mut()
        .unwrap()
        .extend(flow.as_object().unwrap().clone());
    out["topics"] = registry()["topics"].clone();
    if name == "verify" {
        out["backends"] = MANIFEST["backends"].clone()
    }
    Ok(out)
}
fn inline(items: &V, prefix: &str, sep: &str) -> String {
    list(items)
        .iter()
        .map(|v| format!("`{prefix}{}`", s(v)))
        .collect::<Vec<_>>()
        .join(sep)
}
pub fn render(flow: &V) -> String {
    let mut out = format!("## {}\n", s(&flow["purpose"]));
    for (i, step) in list(&flow["steps"]).iter().enumerate() {
        out += &format!("\n{}. {}", i + 1, s(step))
    }
    out + &format!(
        "\n\nRelated commands include {}.",
        inline(&flow["commands"], "specify ", ", ")
    )
}
fn instructions(info: &V) -> String {
    format!(
        "{}\n\n- **When** {}\n- **Prerequisites** {}\n- **Examples** {}\n- **Evidence** {}\n- **Limits** {}\n- **On failure** {}",
        s(&info["description"]),
        s(&info["when"]),
        s(&info["prerequisites"]),
        inline(&info["examples"], "", " "),
        s(&info["evidence"]),
        s(&info["limits"]),
        s(&info["failure"])
    )
}
fn backends() -> String {
    let mut text="## Formal tools\n\nUse these links under the corresponding OpenSpec requirement. Adapt paths and identifiers to your project.".to_string();
    for (k, info) in MANIFEST["backends"].as_object().unwrap() {
        text += &format!("\n\n### {k}\n\n{}", instructions(info))
    }
    text
}
fn human(o: &V) -> bool {
    (o["format"] == "text" || o["format"] == "markdown") && o["fields"].is_null()
}
pub fn capabilities(o: &V) -> V {
    if !human(o) {
        return registry();
    }
    let mut out = format!(
        "# Specify {}\n\n## Guide topics\n",
        env!("CARGO_PKG_VERSION")
    );
    for t in list(&MANIFEST["topics"]) {
        out += &format!(
            "\n- `specify guide {}` — {}",
            s(&t["topic"]),
            s(&t["purpose"])
        )
    }
    out += "\n\n## Project workflows\n\nChoose one workflow for instructions with a read-only inventory of the project.\n";
    for w in list(&MANIFEST["workflows"]) {
        out += &format!("\n- `specify guide --workflow {}`", s(w))
    }
    out += &format!(
        "\n\n## Commands\n\nGlobal options include {}.",
        inline(&MANIFEST["global_options"], "", ", ")
    );
    for c in commands() {
        out += &format!("\n\n### specify {}\n\n{}", s(&c["name"]), instructions(c));
        for p in list(&c["parameters"]) {
            out += &format!("\n- `{}` — {}", s(&p["name"]), s(&p["description"]))
        }
    }
    json!(out + "\n\n" + &backends())
}
pub fn report(root: &Path, o: &V, name: Option<&str>) -> Result<V, String> {
    if let Some(name) = name {
        let flow = topic(name)?;
        return Ok(if human(o) {
            let mut out = render(&flow);
            if name == "verify" {
                out += &format!("\n\n{}", backends())
            }
            json!(out)
        } else {
            flow
        });
    }
    let w = o["workflow"].as_str().unwrap_or("adopt");
    let guidance = MANIFEST["guidance"]
        .get(w)
        .ok_or_else(|| format!("Unknown workflow: {w}"))?;
    let mut files = vec![];
    let status = if root.is_dir() {
        let discovery = crate::workflow::discover(root, &json!({}))?;
        files.extend(
            list(&discovery["files"])
                .iter()
                .take(80)
                .map(|f| f["path"].clone()),
        );
        "bounded read-only signals; contents and check results are not validated"
    } else {
        "unknown: root is unavailable"
    };
    if human(o) {
        let mut out = format!(
            "# Specify agent guide: {w}\nRoot: {}\n\n## Guidance",
            root.display()
        );
        for line in list(guidance) {
            out += &format!("\n- {}", s(line))
        }
        out += &format!("\n\n## Read-only inventory\n{status}");
        if files.is_empty() {
            out += "\n- No recognizable signals found."
        }
        for f in files {
            out += &format!("\n- {}", s(&f))
        }
        Ok(json!(out))
    } else {
        Ok(
            json!({"root":root,"workflow":w,"workflows":MANIFEST["workflows"],"inventory":files,"inventoryStatus":status,"guidance":guidance}),
        )
    }
}

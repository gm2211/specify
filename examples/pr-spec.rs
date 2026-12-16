//! Render committed OpenSpec changes for the reusable PR workflow.
#[allow(dead_code)]
#[path = "../src/spec.rs"]
mod spec;
use std::{collections::BTreeMap, fmt::Write, process::Command};

#[derive(Default, PartialEq)]
struct Requirement {
    text: String,
    example: Option<String>,
    checks: Vec<String>,
    bindings: Vec<String>,
}
type Specs = BTreeMap<(String, String), Option<Requirement>>;
fn read_doc(out: &mut Specs, file: &str, text: &str) {
    let (proposal, area) = if let Some(path) = file.strip_prefix("openspec/specs/") {
        ("", path)
    } else if let Some((name, path)) = file
        .strip_prefix("openspec/changes/")
        .and_then(|p| p.split_once("/specs/"))
    {
        if name == "archive" || name.contains('/') {
            return;
        }
        (name, path)
    } else {
        return;
    };
    let Some(area) = area.strip_suffix("/spec.md") else {
        return;
    };
    let scan = spec::scan(text, area, file);
    for r in scan["requirements"].as_array().unwrap() {
        let id = &r["requirementId"];
        let checks = ["references", "waivers", "verifies"]
            .iter()
            .flat_map(|k| scan[*k].as_array().unwrap())
            .filter(|x| x["requirementId"] == *id)
            .map(|x| {
                x["source"]["text"]
                    .as_str()
                    .unwrap()
                    .trim_start_matches("- ")
                    .to_owned()
            })
            .collect();
        let bindings = r["bindingSources"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|x| x["text"].as_str().unwrap().to_owned())
            .collect();
        out.insert(
            (proposal.into(), id.as_str().unwrap().into()),
            Some(Requirement {
                example: r["text"]
                    .as_str()
                    .unwrap()
                    .split_once("```")
                    .and_then(|(_, block)| {
                        block
                            .lines()
                            .skip(1)
                            .map(str::trim)
                            .find(|s| !s.is_empty() && !s.starts_with("```"))
                    })
                    .map(str::to_owned),
                text: r["text"]
                    .as_str()
                    .unwrap()
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" "),
                checks,
                bindings,
            }),
        );
    }
    for id in scan["removedIds"].as_array().unwrap() {
        out.insert((proposal.into(), id.as_str().unwrap().into()), None);
    }
}
fn git(args: &[&str]) -> Result<String, String> {
    let result = Command::new("git")
        .args(args)
        .output()
        .map_err(|e| e.to_string())?;
    if !result.status.success() {
        return Err(String::from_utf8_lossy(&result.stderr).into_owned());
    }
    String::from_utf8(result.stdout).map_err(|e| e.to_string())
}
fn snapshot(rev: &str) -> Result<Specs, String> {
    let mut out = Specs::new();
    let sha = git(&[
        "rev-parse",
        "--verify",
        "--end-of-options",
        &format!("{rev}^{{commit}}"),
    ])?;
    let files = git(&[
        "ls-tree",
        "-rz",
        sha.trim(),
        "--",
        "openspec/specs",
        "openspec/changes",
    ])?;
    for entry in files.split_terminator('\0') {
        let (meta, file) = entry.split_once('\t').unwrap();
        if meta.starts_with("100")
            && file.ends_with("/spec.md")
            && !file.starts_with("openspec/changes/archive/")
        {
            read_doc(
                &mut out,
                file,
                &git(&["cat-file", "blob", meta.split_whitespace().last().unwrap()])?,
            );
        }
    }
    Ok(out)
}
// Keep author-supplied Markdown, mentions and HTML inert inside a single inline code span.
fn span(value: &str, limit: usize) -> String {
    let mut s = value
        .chars()
        .take(limit)
        .collect::<String>()
        .replace('`', "′")
        .replace('@', "＠");
    if value.chars().count() > limit {
        s.push('…')
    }
    format!("` {s} `")
}
fn excerpt(text: &str, other: &str) -> String {
    let lead = text.split_once(" ```").map_or(text, |(lead, _)| lead);
    let text = if other.is_empty() || text == other {
        [" #### Scenario:", " Source (", " ```"]
            .iter()
            .fold(text, |body, sep| {
                body.split_once(sep).map_or(body, |(lead, _)| lead)
            })
    } else if !other.starts_with(lead) || other == lead {
        lead
    } else {
        text
    };
    let same = text
        .chars()
        .zip(other.chars())
        .take_while(|(a, b)| a == b)
        .count();
    let start = if text == other {
        0
    } else {
        same.saturating_sub(42)
    };
    let slice = text.chars().skip(start).collect::<String>();
    let mut prose = String::new();
    if start > 0 {
        prose.push('…')
    }
    for ch in slice.chars().take(220) {
        match ch {
            '@' => prose.push('＠'),
            c if c.is_ascii_punctuation() => {
                prose.push('\\');
                prose.push(c)
            }
            c => prose.push(c),
        }
    }
    if slice.chars().count() > 220 {
        prose.push('…')
    }
    prose
}
fn details(old: Option<&Requirement>, new: Option<&Requirement>) -> String {
    let empty = Requirement::default();
    let (a, b) = (old.unwrap_or(&empty), new.unwrap_or(&empty));
    let mut out = String::new();
    if old.is_some() && (new.is_none() || a.text != b.text) {
        writeln!(out, "- **Before** {}", excerpt(&a.text, &b.text)).unwrap();
    }
    if new.is_some() {
        writeln!(
            out,
            "- **{}** {}",
            if old.is_some() && a.text != b.text {
                "After"
            } else {
                "Behavior"
            },
            excerpt(&b.text, &a.text)
        )
        .unwrap();
    }
    for (label, x, y) in [
        ("Check", &a.checks, &b.checks),
        ("Binding", &a.bindings, &b.bindings),
    ] {
        if label == "Binding" && (old.is_none() || new.is_none()) {
            continue;
        }
        for (prefix, items, other) in [("−", x, y), ("+", y, x)] {
            for item in items.iter().filter(|i| !other.contains(i)).take(2) {
                writeln!(out, "- **{label} {prefix}** {}", span(item, 150)).unwrap();
            }
        }
    }
    if a.checks == b.checks
        && let Some(c) = b.checks.first()
    {
        writeln!(out, "- **Declared** {}", span(c, 150)).unwrap();
    }
    if let Some(code) = new
        .or(old)
        .and_then(|r| {
            r.example.as_deref().or_else(|| {
                r.text
                    .split_once('`')?
                    .1
                    .split_once('`')
                    .map(|(code, _)| code)
            })
        })
        .filter(|s| !s.is_empty())
    {
        writeln!(out, "- Example {}", span(code, 90)).unwrap();
    }
    out
}
fn render(before: &Specs, after: &Specs) -> String {
    let mut counts = [0usize; 3];
    let mut body = String::new();
    let mut shown = 0;
    // A proposal overrides the base requirement. Archiving it must not count as deleting it.
    let removed = before
        .keys()
        .filter(|k| k.0.is_empty() && !after.contains_key(*k));
    for key in after.keys().chain(removed) {
        let (proposal, id) = key;
        let old = before
            .get(key)
            .or_else(|| before.get(&(String::new(), id.clone())))
            .and_then(Option::as_ref);
        let new = after.get(key).and_then(Option::as_ref);
        if old == new {
            continue;
        }
        let kind = if old.is_none() {
            0
        } else if new.is_none() {
            2
        } else {
            1
        };
        counts[kind] += 1;
        if shown >= 6 {
            continue;
        }
        let scope = if proposal.is_empty() {
            String::new()
        } else {
            format!(" · proposal {}", span(proposal, 50))
        };
        let block = format!(
            "\n**{}** {}{scope}\n\n{}",
            ["Added", "Changed", "Removed"][kind],
            span(id, 110),
            details(old, new)
        );
        if body.len() + block.len() < 28000 {
            body.push_str(&block);
            shown += 1;
        }
    }
    let mut out = "## Spec changes\n\n".to_string();
    let total = counts.iter().sum::<usize>();
    if total == 0 {
        return out + "No requirement changes detected.\n";
    }
    for (name, n) in ["Added", "Changed", "Removed"].iter().zip(counts) {
        writeln!(
            out,
            "{name} **{n}** {}  ",
            "▰".repeat((10 * n).div_ceil(total))
        )
        .unwrap();
    }
    out.push_str("\nChecks below are declarations. See gate results for outcomes.\n");
    out.push_str(&body);
    if total > shown {
        writeln!(
            out,
            "\n{} more changes in the OpenSpec diff.",
            total - shown
        )
        .unwrap()
    }
    out
}
fn main() -> Result<(), String> {
    let base = std::env::args().nth(1).ok_or("Expected base revision")?;
    print!("{}", render(&snapshot(&base)?, &snapshot("HEAD")?));
    Ok(())
}

#[test]
fn pr_spec_preview() {
    let mut old = Specs::new();
    let mut new = Specs::new();
    let main = "openspec/specs/orders/spec.md";
    let original = "### Requirement: Limit\nOrders SHALL cost less than 50.\n- Verify: test small\n### Requirement: Obsolete\nOld rule";
    read_doc(&mut old, main, original);
    read_doc(
        &mut new,
        main,
        "### Requirement: Limit\nOrders SHALL cost less than 50.\n- Verify: test small\n### Requirement: Add\nUse `buy()` @reviewer",
    );
    read_doc(
        &mut new,
        "openspec/changes/raise/specs/orders/spec.md",
        "## MODIFIED Requirements\n### Requirement: Limit\nOrders SHALL cost less than 80.\n- Verify: test large",
    );
    read_doc(
        &mut new,
        "openspec/changes/archive/old/specs/orders/spec.md",
        original,
    );
    let result = render(&old, &new);
    for part in [
        "Added **1**",
        "Changed **1**",
        "Removed **1**",
        "Before",
        "50",
        "After",
        "80",
        "test small",
        "test large",
        "buy()",
        "raise",
        "Obsolete",
    ] {
        assert!(result.contains(part), "{part}: {result}");
    }
    assert!(!result.contains("@reviewer"));
    assert!(render(&new, &new).contains("No requirement changes"));
    let mut fenced = Specs::new();
    read_doc(
        &mut fenced,
        main,
        "### Requirement: Call\nPlace an order.\n```rust\nbuy(2);\n```",
    );
    assert!(render(&Specs::new(), &fenced).contains("Example ` buy(2); `"));
    let mut prior = Specs::new();
    read_doc(&mut prior, main, "### Requirement: Call\nRequest a quote.");
    let edit = render(&prior, &fenced);
    assert!(!edit.contains("rust"), "{edit}");
    assert!(edit.contains("Example ` buy(2); `"));
    let mut property = Specs::new();
    read_doc(
        &mut property,
        main,
        &original.replace("test small", "test tiny"),
    );
    assert!(render(&old, &property).contains("test tiny"));
}

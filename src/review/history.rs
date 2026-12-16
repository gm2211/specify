use super::*;

fn model(path: &str) -> bool {
    matches!(
        path.rsplit('.').next(),
        Some("lean" | "qnt" | "dfy" | "tla" | "als" | "ls" | "ql" | "v")
    )
}
pub(super) fn production(path: &str) -> bool {
    signals::relevant(path) || model(path)
}

fn commits(root: &Path, o: &V) -> Result<Vec<String>, String> {
    if ["requirement", "file", "lane", "semantics", "lemma"]
        .iter()
        .any(|k| o.get(k).is_some())
    {
        return Err("Choose history or proof review, not both".into());
    }
    match (o["last"].as_str(), o["commits"].as_str()) {
        (Some(n), None) => {
            let count = n
                .parse::<usize>()
                .ok()
                .filter(|n| (1..=10000).contains(n))
                .ok_or("Expected --last 1..10000")?;
            let head = revision(root, o["base"].as_str().unwrap_or("HEAD"))?;
            let list = git(
                root,
                &["rev-list", "--first-parent", &format!("-{count}"), &head],
            )
            .ok_or("Cannot read history")?;
            Ok(list.lines().map(str::to_owned).collect())
        }
        (None, Some(file)) if o.get("base").is_none() => {
            let ids = read(root, file)?;
            let list: Vec<_> = ids
                .lines()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect();
            if list.is_empty()
                || list.len() > 10000
                || list.iter().collect::<BTreeSet<_>>().len() != list.len()
                || list.iter().any(|id| {
                    !matches!(id.len(), 40 | 64) || !id.bytes().all(|c| c.is_ascii_hexdigit())
                })
            {
                return Err("Expected 1..10000 distinct full commit hashes".into());
            }
            Ok(list)
        }
        _ => Err("Use --last N [--base ref] or --commits file".into()),
    }
}
struct CommitChanges {
    date: String,
    parent: Option<String>,
    paths: Option<String>,
}

fn first_parent_changes(root: &Path, commit: &str) -> Result<CommitChanges, String> {
    // Read the stored parent even when Git traversal treats a shallow boundary as a root.
    let object = git(root, &["cat-file", "commit", commit])
        .ok_or_else(|| format!("Cannot read commit {commit}"))?;
    let parent = object
        .lines()
        .take_while(|line| !line.is_empty())
        .find_map(|line| line.strip_prefix("parent "))
        .map(str::to_owned);
    let date = git(root, &["show", "--no-patch", "--format=%cI", commit])
        .ok_or_else(|| format!("Cannot read date for {commit}"))?
        .trim()
        .to_owned();

    let mut args = vec![
        "diff-tree",
        "--root",
        "--no-commit-id",
        "--no-renames",
        "--name-only",
        "--relative",
        "-r",
        "-z",
    ];
    if let Some(parent) = &parent {
        args.push(parent);
    }
    args.extend([commit, "--", "."]);
    let paths = git(root, &args);
    if paths.is_none()
        && parent.as_deref().is_none_or(|id| {
            git(
                root,
                &[
                    "rev-parse",
                    "--verify",
                    "--quiet",
                    &format!("{id}^{{commit}}"),
                ],
            )
            .is_some()
        })
    {
        return Err(format!("Cannot compare {commit}"));
    }
    Ok(CommitChanges {
        date,
        parent,
        paths,
    })
}

const CATEGORIES: [&str; 4] = ["specEdited", "modelOnly", "needsReview", "other"];

fn category_counts() -> BTreeMap<&'static str, usize> {
    CATEGORIES
        .into_iter()
        .map(|category| (category, 0))
        .collect()
}

#[derive(Default)]
struct Month {
    categories: BTreeMap<&'static str, usize>,
    unavailable: usize,
    decision_records: usize,
    spec_docs: usize,
}

pub(super) fn audit(root: &Path, o: &V) -> Result<V, String> {
    let legacy = o["spec"].as_str();
    let list = commits(root, o)?;
    let first = list.first().ok_or("Empty history")?;
    let catalog = catalog::load(root, Some(first), legacy)?;
    if catalog.is_empty() {
        return Err("No requirements at starting revision. Check --spec.".into());
    }
    let prefix = format!(
        "{}/",
        legacy
            .unwrap_or("openspec/specs")
            .trim_start_matches("./")
            .trim_end_matches('/')
    );
    let mut rows = Vec::new();
    let mut totals = category_counts();
    let mut recurring = BTreeMap::<String, usize>::new();
    let mut months = BTreeMap::<String, Month>::new();
    let mut unavailable = 0;

    for commit in list {
        let CommitChanges {
            date,
            parent,
            paths,
        } = first_parent_changes(root, &commit)?;
        let month_key = date.get(..7).ok_or("Invalid Git commit date")?;
        let month = months.entry(month_key.to_owned()).or_insert_with(|| Month {
            categories: category_counts(),
            ..Month::default()
        });
        let decision_records = decision_records(root, &commit)?;
        month.decision_records += usize::from(!decision_records.is_empty());
        let Some(raw) = paths else {
            unavailable += 1;
            month.unavailable += 1;
            rows.push(json!({
                "commit": commit, "date": date, "firstParent": parent, "category": null,
                "comparison": "missingFirstParent", "specs": [], "models": [], "sources": [],
                "specDocs": [], "decisionRecords": decision_records
            }));
            continue;
        };

        let mut specs = Vec::new();
        let mut spec_docs = Vec::new();
        let mut models = Vec::new();
        let mut sources = Vec::new();
        for path in raw.split_terminator('\0') {
            let active = legacy.is_none()
                && path
                    .strip_prefix("openspec/changes/")
                    .is_some_and(|p| !p.starts_with("archive/") && p.contains("/specs/"));
            if (path.starts_with(&prefix) || active)
                && if legacy.is_some() {
                    path.ends_with(".yaml") || path.ends_with(".yml")
                } else {
                    path.ends_with("/spec.md")
                }
            {
                specs.push(path);
            } else if path.eq_ignore_ascii_case("spec/README.md") {
                spec_docs.push(path);
            } else if model(path)
                || path.starts_with("spec/lean/")
                || path.starts_with("spec/quint/")
            {
                models.push(path);
            } else if production(path) {
                sources.push(path);
            }
        }

        month.spec_docs += usize::from(!spec_docs.is_empty());
        let kind = if !specs.is_empty() {
            "specEdited"
        } else if !models.is_empty() {
            "modelOnly"
        } else if !sources.is_empty() {
            "needsReview"
        } else {
            "other"
        };
        if kind == "needsReview" {
            for path in &sources {
                *recurring.entry((*path).to_owned()).or_default() += 1;
            }
        }
        *totals.entry(kind).or_default() += 1;
        *month.categories.entry(kind).or_default() += 1;
        rows.push(json!({
            "commit": commit, "date": date, "firstParent": parent, "category": kind,
            "comparison": "available", "specs": specs, "models": models, "sources": sources,
            "specDocs": spec_docs, "decisionRecords": decision_records
        }));
    }

    recurring.retain(|_, count| *count > 1);
    let timeline: Vec<_> = months
        .into_iter()
        .map(|(month, bucket)| {
            json!({
                "month": month,
                "totals": bucket.categories,
                "unavailable": bucket.unavailable,
                "commitsWithDecisionRecords": bucket.decision_records,
                "commitsWithSpecDocs": bucket.spec_docs
            })
        })
        .collect();
    Ok(json!({
        "scope": "First-parent file changes and decision record presence. Counts describe observed paths and do not establish semantic compliance.",
        "count": rows.len(), "totals": totals, "unavailable": unavailable,
        "timeline": timeline, "recurring": recurring, "commits": rows
    }))
}

fn decision_records(root: &Path, commit: &str) -> Result<Vec<String>, String> {
    let paths = git(
        root,
        &[
            "ls-tree",
            "--name-only",
            "-r",
            "-z",
            commit,
            "--",
            "formal/review.json",
        ],
    )
    .ok_or_else(|| format!("Cannot list decision record paths at {commit}"))?;
    Ok(paths.split_terminator('\0').map(str::to_owned).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn run(root: &Path, args: &[&str]) -> String {
        let result = Command::new("git")
            .current_dir(root)
            .args([
                "-c",
                "user.name=Review Test",
                "-c",
                "user.email=review@example.invalid",
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        String::from_utf8(result.stdout).unwrap().trim().to_owned()
    }

    #[test]
    fn compares_merges_to_first_parent_and_reports_a_shallow_boundary() {
        let fixture = tempfile::tempdir().unwrap();
        let root = fixture.path();
        run(root, &["init", "-b", "main"]);
        run(root, &["commit", "--allow-empty", "-m", "root"]);
        run(root, &["branch", "topic"]);
        fs::write(root.join("main.rs"), "fn main_side() {}\n").unwrap();
        run(root, &["add", "main.rs"]);
        run(root, &["commit", "-m", "main changes"]);
        let main = run(root, &["rev-parse", "HEAD"]);
        run(root, &["switch", "topic"]);
        fs::write(root.join("topic.rs"), "fn topic_side() {}\n").unwrap();
        run(root, &["add", "topic.rs"]);
        run(root, &["commit", "-m", "topic changes"]);
        run(root, &["switch", "main"]);
        run(root, &["merge", "--no-ff", "--no-edit", "topic"]);
        let merge = run(root, &["rev-parse", "HEAD"]);
        let changes = first_parent_changes(root, &merge).unwrap();
        assert_eq!(changes.parent.as_deref(), Some(main.as_str()));
        assert_eq!(changes.paths.as_deref(), Some("topic.rs\0"));

        let shallow_fixture = tempfile::tempdir().unwrap();
        let url = format!("file://{}", root.display());
        run(shallow_fixture.path(), &["clone", "--depth=1", &url, "."]);
        let changes = first_parent_changes(shallow_fixture.path(), &merge).unwrap();
        assert_eq!(changes.parent.as_deref(), Some(main.as_str()));
        assert!(changes.paths.is_none());
    }
}

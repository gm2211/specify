//! A new or changed `Formal: none` waiver needs a listed reviewer's approval. A waiver the target
//! branch already carries is approved. Otherwise a reviewer from the target's `waivers.approvers`
//! must have approved, on the pull request, a commit that contains the same waiver.
use super::{arr, s};
use crate::{spec, workflow};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::Path,
};

/// Reviews of the pull request as a JSON array of `{login, state, commit}`, oldest first.
pub(crate) const REVIEWS_ENV: &str = "SPECIFY_PR_REVIEWS";
/// Where the gate writes the Markdown waiver list for the pull request comment.
pub(crate) const SUMMARY_ENV: &str = "SPECIFY_WAIVERS_SUMMARY";

/// Requirement ID and reason.
pub(crate) type Waiver = (String, String);

pub(crate) fn waiver(w: &Value) -> Waiver {
    let reason = s(&w["reason"]).split_whitespace().collect::<Vec<_>>();
    (s(&w["requirementId"]).into(), reason.join(" "))
}

/// The commits that listed reviewers currently approve: each reviewer's latest verdict, when it is
/// an approval. Comments leave an earlier verdict standing.
pub(crate) fn standing(reviews: &Value, approvers: &[String]) -> Vec<(String, String)> {
    let mut latest = BTreeMap::new();
    for r in arr(reviews) {
        let login = s(&r["login"]);
        if !approvers.iter().any(|a| a.eq_ignore_ascii_case(login)) {
            continue;
        }
        if matches!(
            s(&r["state"]),
            "APPROVED" | "CHANGES_REQUESTED" | "DISMISSED"
        ) {
            latest.insert(login.to_lowercase(), r);
        }
    }
    latest
        .into_values()
        .filter(|r| r["state"] == "APPROVED")
        .map(|r| (s(&r["login"]).into(), s(&r["commit"]).into()))
        .collect()
}

/// `on-target`, `approved` with the reviewer, or `needs-approval`. `approvals` pairs each standing
/// approval with the waivers in the commit it approved.
pub(crate) fn decide(
    waiver: &Waiver,
    target: &BTreeSet<Waiver>,
    approvals: &[(String, BTreeSet<Waiver>)],
) -> (&'static str, Option<String>) {
    if target.contains(waiver) {
        return ("on-target", None);
    }
    match approvals.iter().find(|(_, seen)| seen.contains(waiver)) {
        Some((login, _)) => ("approved", Some(login.clone())),
        None => ("needs-approval", None),
    }
}

/// The waivers of the main specs and active changes as committed at `revision`.
fn waivers_at(root: &Path, revision: &str) -> Result<BTreeSet<Waiver>, String> {
    let Some(sha) = workflow::revision(root, revision) else {
        return Ok(BTreeSet::new());
    };
    let listed = workflow::git(
        root,
        &["ls-tree", "-r", "-z", "--name-only", &sha, "--", "openspec"],
    )
    .ok_or_else(|| format!("Cannot list specs at {revision}"))?;
    let tree = tempfile::tempdir().map_err(crate::common::err)?;
    for file in listed.split_terminator('\0') {
        if !file.ends_with("spec.md") || file.starts_with("openspec/changes/archive/") {
            continue;
        }
        let text = workflow::file_at(root, &sha, file)
            .ok_or_else(|| format!("Cannot read {file} at {revision}"))?;
        let path = tree.path().join(file);
        fs::create_dir_all(path.parent().unwrap())
            .and_then(|_| fs::write(&path, text))
            .map_err(crate::common::err)?;
    }
    fs::create_dir_all(tree.path().join("openspec/specs")).map_err(crate::common::err)?;
    let main = spec::parse(tree.path())?;
    let mut found: BTreeSet<_> = arr(&main["waivers"]).iter().map(waiver).collect();
    for change in spec::changes(tree.path()) {
        let overlay = spec::overlay(tree.path(), &change)?;
        found.extend(arr(&overlay["waivers"]).iter().map(waiver));
    }
    Ok(found)
}

/// Reviewers allowed to approve, as configured at `base`. The change under review cannot add one.
pub(crate) fn approvers(root: &Path, base: &str) -> Vec<String> {
    workflow::file_at(root, base, super::CONFIG)
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .map(|v| {
            arr(&v["waivers"]["approvers"])
                .iter()
                .map(|a| s(a).trim_start_matches('@').to_owned())
                .collect()
        })
        .unwrap_or_default()
}

/// One row per waiver: whether it is `new`, `changed` or `unchanged` against `base`, and its
/// approval. `linked` holds the requirements that had a formal link at `base`.
pub(crate) fn assess(
    root: &Path,
    base: &str,
    waivers: &[Value],
    reviews: &Value,
) -> Result<Vec<Value>, String> {
    let current: BTreeSet<_> = waivers.iter().map(waiver).collect();
    if current.is_empty() {
        return Ok(vec![]);
    }
    let before = waivers_at(root, base)?;
    let mut target = before.clone();
    // As for the drift lock: a waiver the target removed after the branch forked is not this
    // branch's addition.
    if let Some(fork) = workflow::fork_point(root, base) {
        target.extend(waivers_at(root, &fork)?);
    }
    let mut approvals = vec![];
    if current.iter().any(|w| !target.contains(w)) {
        for (login, commit) in standing(reviews, &approvers(root, base)) {
            // A commit that is gone, after a force push for instance, approves nothing.
            let hex = commit.len() >= 40 && commit.bytes().all(|b| b.is_ascii_hexdigit());
            if hex && workflow::revision(root, &commit).is_some() {
                approvals.push((login, waivers_at(root, &commit)?));
            }
        }
    }
    Ok(current
        .iter()
        .map(|w| {
            let (state, by) = decide(w, &target, &approvals);
            let change = if state == "on-target" {
                "unchanged"
            } else if before.iter().any(|(id, _)| *id == w.0) {
                "changed"
            } else {
                "new"
            };
            let mut row =
                json!({"requirementId":w.0,"reason":w.1,"change":change,"approval":state});
            if let Some(by) = by {
                row["approvedBy"] = json!(by);
            }
            row
        })
        .collect())
}

/// The reviews CI passed in, or `None` when there are none to read.
pub(crate) fn reviews() -> Option<Value> {
    env::var(REVIEWS_ENV)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .filter(Value::is_array)
}

/// What to do about a waiver that needs approval.
pub(crate) fn next_step(approvers: &[String], base: &str, reviews: Option<&Value>) -> String {
    if approvers.is_empty() {
        return format!(
            "No approver is configured: merge \"waivers\": {{\"approvers\": [\"<login>\"]}} into {} at {base} first",
            super::CONFIG
        );
    }
    let who = approvers.join(" or ");
    let pull_request = env::var("GITHUB_EVENT_NAME").is_ok_and(|e| e.starts_with("pull_request"));
    match reviews {
        None if pull_request => format!(
            "The pull request reviews could not be read; grant pull-requests: read to the calling job. {who} must approve"
        ),
        None => format!("{who} must approve it on the pull request"),
        Some(_) => format!("{who} must approve the pull request, then re-run all jobs"),
    }
}

/// The waiver list as Markdown, changed waivers first.
pub(crate) fn markdown(rows: &[Value]) -> String {
    if rows.is_empty() {
        return String::new();
    }
    let open = rows
        .iter()
        .filter(|r| r["approval"] == "needs-approval")
        .count();
    let changed = rows.iter().filter(|r| r["change"] != "unchanged").count();
    let mut out = format!(
        "### Waivers ({}, {changed} new or changed, {open} awaiting approval)\n\n| Requirement | Reason | Change | Approval |\n| --- | --- | --- | --- |\n",
        rows.len()
    );
    let cell = |v: &str| {
        v.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('|', "\\|")
            .replace('@', "&#64;")
    };
    let mut sorted: Vec<_> = rows.iter().collect();
    sorted.sort_by_key(|r| r["change"] == "unchanged");
    for r in sorted {
        let approval = match s(&r["approval"]) {
            "approved" => format!("approved by {}", s(&r["approvedBy"])),
            "on-target" => "on target branch".into(),
            _ => "**needs approval**".into(),
        };
        let change = match s(&r["change"]) {
            "unchanged" => "-".into(),
            c => format!("**{c}**"),
        };
        out += &format!(
            "| {} | {} | {change} | {approval} |\n",
            cell(s(&r["requirementId"])),
            cell(s(&r["reason"]))
        );
    }
    out
}

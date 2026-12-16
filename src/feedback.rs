use serde_json::{Value as V, json};
use std::{
    io::Write,
    process::{Command, Stdio},
};

const REPO: &str = "github.com/gm2211/specify";
const UNCONFIRMED: &str = "Could not confirm issue creation. Check https://github.com/gm2211/specify/issues and gh auth status before retrying.";

pub fn run(o: &V) -> Result<(V, i32), String> {
    let (Some(title), Some(body)) = (o["title"].as_str(), o["body"].as_str()) else {
        if o["title"].is_null() && o["body"].is_null() && o["dry-run"] != true {
            return Ok((
                json!(format!(
                    "Agents, what worked well in Specify, felt awkward, or was missing?\n\
                 To open a public issue at {REPO}, run:\n\
                 specify feedback --title \"Short summary\" --body \"What happened and why it mattered\"\n\
                 Omit private details. Add --dry-run to preview locally."
                )),
                0,
            ));
        }
        return Err("Feedback requires both --title and --body.".into());
    };
    if title.trim().is_empty() || body.trim().is_empty() {
        return Err("Feedback title and body must contain text.".into());
    }
    if o["dry-run"] == true {
        return Ok((
            json!({"repository":REPO,"title":title,"body":body,"dryRun":true}),
            0,
        ));
    }

    let mut child = Command::new("gh")
        .args([
            "issue",
            "create",
            "--repo",
            REPO,
            "--title",
            title,
            "--body-file",
            "-",
        ])
        .env("GH_PROMPT_DISABLED", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| {
            format!("Cannot start GitHub CLI (gh): {e}. Install gh and run gh auth login.")
        })?;
    let written = child.stdin.take().unwrap().write_all(body.as_bytes());
    let output = child.wait_with_output().map_err(|_| UNCONFIRMED)?;
    let url = String::from_utf8_lossy(&output.stdout);
    let url = url.trim();
    if written.is_err()
        || !output.status.success()
        || !url
            .strip_prefix(&format!("https://{REPO}/issues/"))
            .is_some_and(|id| id.parse::<u64>().is_ok_and(|n| n > 0))
    {
        return Err(UNCONFIRMED.into());
    }
    let result =
        if matches!(o["format"].as_str(), Some("text" | "markdown")) && o["fields"].is_null() {
            json!(url)
        } else {
            json!({"url":url})
        };
    Ok((result, 0))
}

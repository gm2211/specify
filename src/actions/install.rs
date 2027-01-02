use crate::common::*;
use regex::Regex;
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};
type R<T> = Result<T, String>;
use std::{
    os::unix::fs::{MetadataExt, PermissionsExt},
    process::{Command, Stdio},
};
pub(crate) const ASSESS_NEXT: &str = "Run specify assess --format text. Investigate one important gap through a production caller and report what improved or remains unknown.";
const CONFIG: &str = "formal/specify.json";
/// Where change review records go when a project has not chosen a folder.
pub(crate) const REVIEW_RECORDS: &str = "openspec/reviews";
const RECORD: &str = "formal/specify.install.json";
const BASELINE: &str = "formal/specify.baseline.json";
const WORKFLOW: &str = ".github/workflows/specify.yml";
const UPDATES: &str = ".github/workflows/specify-updates.yml";
const SETTINGS: &str = ".claude/settings.json";
const PUSH: &str = ".git/hooks/pre-push";
const SKILL: &str = include_str!("../../skills/specify-sdd/SKILL.md");
const UPDATE: &str = include_str!("updater.yml.in");
const KNOWN: [&str; 4] = ["specify", "npx specify", "./specify", "./formal/specify"];
pub fn project_file(root: &Path, name: &str) -> R<PathBuf> {
    let path = root.join(name);
    let rel = path
        .strip_prefix(root)
        .map_err(|_| format!("Path must stay inside project: {name}"))?;
    if rel.components().next().is_none()
        || rel
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(format!("Path must stay inside project: {name}"));
    }
    let mut p = root.to_owned();
    for part in rel.components() {
        p.push(part);
        match p.symlink_metadata() {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
            Err(e) => return Err(err(e)),
            Ok(m) => {
                if if p == path {
                    !m.is_file() || m.nlink() != 1
                } else {
                    !m.is_dir()
                } {
                    return Err(format!(
                        "Refusing linked or invalid installation path: {}",
                        p.display()
                    ));
                }
            }
        }
    }
    Ok(path)
}
fn current(root: &Path, name: &str) -> R<Option<String>> {
    let p = project_file(root, name)?;
    if p.try_exists().map_err(err)? {
        Ok(Some(fs::read_to_string(p).map_err(err)?))
    } else {
        Ok(None)
    }
}
pub fn agents_content(before: &str, body: &str) -> R<String> {
    let mut text = before.to_owned();
    for id in ["intent-workflow", "spec-workflow", "formal-workflow"] {
        let begin = format!("<!-- specify:begin:{id} -->");
        let end = format!("<!-- specify:end:{id} -->");
        let replacement = if id == "formal-workflow" {
            format!("{begin}\n{}\n{end}", body.trim())
        } else {
            String::new()
        };
        match (text.find(&begin), text.find(&end)) {
            (None, None) => {
                if !replacement.is_empty() {
                    if !text.is_empty() {
                        text.push_str("\n\n")
                    }
                    text.push_str(&replacement);
                    text.push('\n')
                }
            }
            (Some(i), Some(j))
                if i < j
                    && text.matches(&begin).count() == 1
                    && text.matches(&end).count() == 1 =>
            {
                text.replace_range(i..j + end.len(), &replacement)
            }
            _ => {
                return Err(format!(
                    "Malformed {id} markers; repair instructions before initializing"
                ));
            }
        }
    }
    Ok(text)
}
fn stop(source: Option<&str>, command: &str) -> R<String> {
    let mut v: Value = serde_json::from_str(source.unwrap_or("{}"))
        .map_err(|_| ".claude/settings.json must be valid JSON")?;
    if !v.is_object() {
        return Err(".claude/settings.json must be a JSON object".into());
    }
    if v["hooks"].is_null() {
        v["hooks"] = json!({})
    }
    if !v["hooks"].is_object() {
        return Err("Malformed .claude/settings.json hooks".into());
    }
    if v["hooks"].get("Stop").is_none() {
        v["hooks"]["Stop"] = json!([])
    }
    let entries = v["hooks"]["Stop"]
        .as_array_mut()
        .ok_or("Malformed .claude/settings.json hooks")?;
    let render = |cmd: &str| format!("{cmd} gate --hook stop --changed --skip-verify");
    let wanted = render(command);
    let mut found = false;
    let mut changed = false;
    for group in entries.iter_mut() {
        if let Some(hooks) = group.get_mut("hooks").and_then(Value::as_array_mut) {
            for hook in hooks {
                if hook["type"] == "command"
                    && KNOWN.iter().any(|cmd| hook["command"] == render(cmd))
                {
                    found = true;
                    changed |= hook["command"] != wanted;
                    hook["command"] = json!(wanted);
                }
            }
        }
    }
    if !found {
        entries.push(json!({"hooks":[{"type":"command","command":wanted}]}))
    } else if !changed {
        return Ok(source.unwrap().into());
    }
    Ok(pretty(&v))
}
fn push_script(cmd: &str) -> String {
    format!(
        "#!/bin/sh\n# Installed by specify init: run the gate on changed models before pushing.\nexec {cmd} gate --hook pre-push --changed --skip-verify\n"
    )
}
fn push_status(root: &Path, cmd: &str) -> R<&'static str> {
    if !root
        .join(".git")
        .symlink_metadata()
        .is_ok_and(|m| m.is_dir())
    {
        return Ok("skipped-no-git");
    }
    if Command::new("git")
        .current_dir(root)
        .args(["config", "--get", "core.hooksPath"])
        .output()
        .ok()
        .and_then(|o| o.status.code())
        != Some(1)
        || project_file(root, PUSH).is_err()
    {
        return Ok("skipped-existing-hook");
    }
    let Some(source) = current(root, PUSH)? else {
        return Ok("installed");
    };
    if source == push_script(cmd) && root.join(PUSH).metadata().map_err(err)?.mode() & 0o100 != 0 {
        return Ok("present");
    }
    Ok(if KNOWN.iter().any(|c| source == push_script(c)) {
        "installed"
    } else {
        "skipped-existing-hook"
    })
}
fn previous(root: &Path, version: &str, o: &Value) -> R<Value> {
    let Some(raw) = current(root, RECORD)? else {
        return Ok(Value::Null);
    };
    let v: Value = serde_json::from_str(&raw).map_err(err)?;
    if v["schemaVersion"] != 1 {
        return Err(format!(
            "Unsupported {RECORD} schema. Use a compatible release to migrate."
        ));
    }
    let from = s(&v["cliVersion"]);
    let hash = Regex::new("^[a-f0-9]{64}$").unwrap();
    if !Regex::new(r"^[0-9]+\.[0-9]+\.[0-9]+$")
        .unwrap()
        .is_match(from)
        || !v["agents"].is_string()
        || !v["tools"].is_array()
        || !arr(&v["tools"]).iter().all(Value::is_string)
        || !v["ci"].is_boolean()
        || [
            "skillSha256",
            "launcherSha256",
            "workflowSha256",
            "updaterSha256",
        ]
        .iter()
        .any(|&k| (k != "updaterSha256" || v["ci"] == true) && !hash.is_match(s(&v[k])))
    {
        return Err(format!(
            "Invalid {RECORD}. Repair the installation record before upgrading."
        ));
    }
    let parts = |t: &str| {
        t.split('.')
            .map(|n| n.parse::<u64>().unwrap_or(u64::MAX))
            .collect::<Vec<_>>()
    };
    let a = parts(from);
    let b = parts(version);
    if a > b {
        return Err(format!("Refusing downgrade from {from} to {version}"));
    }
    if a[0] != b[0] && o["allow-breaking"] != true {
        return Err(format!(
            "Review migration from {from} to {version}, then run upgrade --allow-breaking"
        ));
    }
    Ok(v)
}
struct Edit {
    file: String,
    body: Option<String>,
    executable: bool,
}
struct Plan<'a> {
    root: &'a Path,
    edits: Vec<Edit>,
    report: Value,
}
impl Plan<'_> {
    fn update(&mut self, file: &str, body: &str, executable: bool, prior: Option<&Value>) -> R<()> {
        let old = current(self.root, file)?;
        if let Some(raw) = old.as_deref() {
            if raw == body {
                if !executable || self.root.join(file).metadata().map_err(err)?.mode() & 0o100 != 0
                {
                    return Ok(());
                }
            } else if prior.is_some_and(|hash| *hash != sha(raw)) {
                let msg = if file == WORKFLOW {
                    "Remove its first \"# Managed by Specify.\" line to manage this workflow yourself."
                } else if file.ends_with("SKILL.md") {
                    "Migrate local edits manually."
                } else {
                    "Review and migrate it manually."
                };
                return Err(format!("Preserving customized {file}. {msg}"));
            }
        }
        self.edits.push(Edit {
            file: file.into(),
            body: Some(body.into()),
            executable,
        });
        Ok(())
    }
    fn apply(&self) -> R<()> {
        for edit in &self.edits {
            let path = project_file(self.root, &edit.file)?;
            if let Some(body) = &edit.body {
                fs::create_dir_all(path.parent().unwrap()).map_err(err)?;
                fs::write(&path, body).map_err(err)?;
                if edit.executable {
                    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).map_err(err)?
                }
            } else {
                fs::remove_file(path).map_err(err)?
            }
        }
        Ok(())
    }
}
fn architecture_policy() -> Value {
    json!({
        "required": true,
        "tool": "ael",
        "requireNegativeControl": true,
        "allowCoverageRegression": false
    })
}

fn plan_architecture(plan: &mut Plan<'_>, (supported, unsupported): (usize, usize)) -> R<Value> {
    let root = plan.root;
    if let Some(raw) = current(root, CONFIG)? {
        let mut cfg: Value = serde_json::from_str(&raw).map_err(err)?;
        if cfg.get("architecture").is_none() {
            cfg["architecture"] = architecture_policy();
            plan.update(CONFIG, &pretty(&cfg), false, None)?;
        }
    }
    let mut report = json!({"supported":supported,"unsupported":unsupported});
    if supported > 0 {
        // A partial or customized AEL project belongs to the user.
        let manifest = project_file(root, ".ael/kcl.mod")?;
        if !manifest.exists()
            && (!root.join(".ael").exists()
                || fs::read_dir(root.join(".ael"))
                    .map_err(err)?
                    .next()
                    .is_none())
        {
            plan.update(
                ".ael/kcl.mod",
                r#"[package]
name = "architecture"
edition = "v0.13.3"
version = "0.1.0"

[dependencies]
ael = { path = ".gen/ael" }
"#,
                false,
                None,
            )?;
            plan.update(".ael/.gitignore", ".gen/\n", false, None)?;
            plan.update(
                ".ael/system.k",
                r#"import ael
import ael.impl
import ael.ref

# Model reviewed components and their allowed dependencies here.
# Bind production files with impl.Bind and declare ael.Forbid restrictions.
# Add a forbidden import in .ael/control.json, then run the Specify gate.
"#,
                false,
                None,
            )?;
        }
        if !manifest.exists() || !root.join(".ael/control.json").is_file() {
            report["next"] = json!(
                "Review .ael/ boundaries, bind production files, declare dependency restrictions and add a forbidden import in .ael/control.json. Run the gate to verify them."
            );
        }
    }
    if unsupported > 0 {
        report["unsupportedGuidance"] = json!(
            "Review unsupported sources with status. Record the reason and reviewer in architecture.waiver."
        );
    }
    Ok(report)
}

fn github_origin(root: &Path) -> bool {
    Command::new("git")
        .current_dir(root)
        .args(["config", "--get", "remote.origin.url"])
        .output()
        .is_ok_and(|o| {
            o.status.success() && String::from_utf8_lossy(&o.stdout).contains("github.com")
        })
}
/// Executables that each linked verification tool provides.
fn executables(tool: &str) -> &'static [&'static str] {
    match tool {
        "quint" => &["quint"],
        "lean" => &["lean", "lake"],
        "verus" => &["verus"],
        "lemmascript" => &["lsc", "dafny"],
        "ael" => &["ael"],
        _ => &[],
    }
}
#[cfg(test)]
thread_local! {
    /// Tests replace the host PATH so installed developer tools do not change results.
    pub(crate) static SEARCH_PATH: std::cell::RefCell<Option<std::ffi::OsString>> =
        const { std::cell::RefCell::new(None) };
}
fn search_path() -> Option<std::ffi::OsString> {
    #[cfg(test)]
    if let Some(path) = SEARCH_PATH.with(|p| p.borrow().clone()) {
        return Some(path);
    }
    std::env::var_os("PATH")
}
/// Whether an installer wrapper names a program that is gone, as an interrupted install or a moved
/// checkout leaves behind. The CLI finds it before any working copy on PATH.
fn dangling(wrapper: &Path) -> bool {
    fs::read_to_string(wrapper).is_ok_and(|text| {
        text.lines()
            .filter_map(|l| l.strip_prefix("exec \"")?.strip_suffix("\" \"$@\""))
            .any(|target| !Path::new(target).is_file())
    })
}
fn on_path(root: &Path, name: &str) -> bool {
    let local = root.join(TOOLS_BIN);
    if dangling(&local.join(name)) {
        return false;
    }
    std::iter::once(local)
        .chain(search_path().iter().flat_map(std::env::split_paths))
        .any(|dir| {
            dir.join(name)
                .metadata()
                .is_ok_and(|m| m.is_file() && m.mode() & 0o111 != 0)
        })
}
/// Whether a project workflow runs the reusable Specify workflow, which installs linked tools.
fn ci_installs_tools(root: &Path) -> R<bool> {
    let uses = Regex::new(
        r#"(?m)^\s*(?:-\s*)?uses:\s*["']?(?:gm2211/specify/|\./)\.github/workflows/formal\.yml"#,
    )
    .unwrap();
    let folder = root.join(".github/workflows");
    if !folder.is_dir() {
        return Ok(false);
    }
    for entry in fs::read_dir(folder).map_err(err)? {
        let name = entry
            .map_err(err)?
            .file_name()
            .to_string_lossy()
            .into_owned();
        if (name.ends_with(".yml") || name.ends_with(".yaml"))
            && current(root, &format!(".github/workflows/{name}"))?
                .is_some_and(|text| uses.is_match(&text))
        {
            return Ok(true);
        }
    }
    Ok(false)
}
/// Verification tools the project needs, where each is installed, and the setup step.
fn toolchain(root: &Path, planned_ci: bool, inputs: &Inputs) -> R<Value> {
    let mut needed = std::collections::BTreeMap::<String, String>::new();
    for (tool, requirement) in &inputs.linked {
        if !executables(tool).is_empty() {
            needed.insert(tool.clone(), format!("Formal: {tool} in {requirement}"));
        }
    }
    let supported = inputs.supported;
    let architecture = crate::common::config(root)
        .ok()
        .is_none_or(|c| c["architecture"]["required"] != false);
    if root.join(".ael/kcl.mod").is_file() || architecture && supported > 0 {
        needed.insert(
            "ael".into(),
            "Architecture checks for .ael/ and production sources".into(),
        );
    }
    let ci = planned_ci || ci_installs_tools(root)?;
    let mut rows = vec![];
    let mut missing = vec![];
    for (tool, reason) in &needed {
        let installed = executables(tool).iter().all(|e| on_path(root, e));
        if !installed {
            missing.push(tool.as_str())
        }
        rows.push(json!({"tool":tool,"commands":executables(tool),"reason":reason,"installed":installed,"ci":ci}));
    }
    let mut v = json!({"script":TOOLS_SCRIPT,"tools":rows,"missing":missing,"ci":ci});
    if !missing.is_empty() {
        let install = format!("bash {TOOLS_SCRIPT} {}", missing.join(" "));
        v["install"] = json!(install);
        v["next"] = json!(format!(
            "Run `{install}` to install pinned, checksum-verified tools into .specify/tools. If the local install is blocked, keep every requirement and the policy unchanged and report the blocked command{}.",
            if ci {
                "; CI installs the same tools"
            } else {
                ""
            }
        ));
        if !ci {
            v["uncovered"] = json!(format!(
                "Required tools are neither installed nor installed by CI: {}. Run `{install}`, or run upgrade --ci so CI installs them.",
                missing.join(", ")
            ));
        }
    }
    Ok(v)
}
fn plan<'a>(root: &'a Path, version: &str, o: &Value, inputs: &Inputs, init: bool) -> R<Plan<'a>> {
    let old = previous(root, version, o)?;
    let mut plan = Plan {
        root,
        edits: vec![],
        report: json!({}),
    };
    let cmd = if root.join("src/actions/install.rs").is_file()
        && root.join("src/main.rs").is_file()
        && current(root, "specify")?
            .is_some_and(|t| t.starts_with("#!/usr/bin/env bash\n# specify — CLI entry point"))
    {
        "./specify"
    } else {
        "./formal/specify"
    };
    let tools = if let Some(t) = o["tools"].as_str() {
        json!(t.split(',').map(str::trim).collect::<Vec<_>>())
    } else {
        old.get("tools")
            .cloned()
            .unwrap_or_else(|| json!(["claude", "codex"]))
    };
    let name = o["agents"]
        .as_str()
        .or(old["agents"].as_str())
        .unwrap_or("AGENTS.md");
    if name == "AGENTS.md"
        && root.join(name).is_symlink()
        && root.join("CLAUDE.md").is_file()
        && fs::canonicalize(root.join(name)).ok() == fs::canonicalize(root.join("CLAUDE.md")).ok()
    {
        return Err("AGENTS.md links to CLAUDE.md. Run init --agents CLAUDE.md to manage the target and preserve the link.".into());
    }
    let target = project_file(root, name)?;
    let agents = target
        .strip_prefix(root)
        .unwrap()
        .components()
        .collect::<PathBuf>()
        .display()
        .to_string();
    if agents.split('/').any(|k| k == ".git")
        || agents.ends_with("/SKILL.md")
        || !agents.to_lowercase().ends_with(".md")
        || agents == "formal/README.md"
    {
        return Err("Choose a project Markdown instructions file, outside managed paths".into());
    }
    // A first installation in a GitHub repository gets CI, which installs pinned tools even when
    // an agent cannot install them locally.
    let ci = o["ci"] == true
        || old["ci"] == true
        || init && old.is_null() && o["no-ci"] != true && github_origin(root);
    let launcher = include_str!("launcher.sh.in").replace("${version}", version);
    let workflow = include_str!("workflow.yml.in").replace("${version}", version);
    let installer = include_str!("install-tools.sh.in").replace("${version}", version);
    let mut meta = json!({"schemaVersion":1,"cliVersion":version,"agents":agents,"tools":tools,"ci":ci,"skillSha256":sha(SKILL),"launcherSha256":sha(&launcher),"workflowSha256":sha(&workflow),"installToolsSha256":sha(&installer)});
    if cmd == "./formal/specify" {
        plan.update(
            "formal/specify",
            &launcher,
            true,
            Some(&old["launcherSha256"]),
        )?
    }
    plan.update(
        TOOLS_SCRIPT,
        &installer,
        true,
        Some(&old["installToolsSha256"]).filter(|v| !v.is_null()),
    )?;
    let mut managed = false;
    if ci {
        managed = current(root, WORKFLOW)?.is_none_or(|t| t.starts_with("# Managed by Specify."));
        meta["updaterSha256"] = json!(sha(UPDATE));
        if managed {
            plan.update(WORKFLOW, &workflow, false, Some(&old["workflowSha256"]))?
        }
        plan.update(UPDATES, UPDATE, false, Some(&old["updaterSha256"]))?;
    }
    let before = current(root, &agents)?.unwrap_or_default();
    let after = agents_content(
        &before,
        &include_str!("agents.md.in").replace("${command}", cmd),
    )?;
    let ws = Regex::new(r"\s+").unwrap();
    if ws.replace_all(&before, " ") != ws.replace_all(&after, " ") {
        plan.update(&agents, &after, false, None)?
    }
    let enabled = |tool: &str| arr(&tools).iter().any(|v| v == tool || v == "all");
    let mut skills = vec![];
    for (folder, tool) in [(".claude", "claude"), (".agents", "codex")] {
        if !enabled(tool) {
            continue;
        }
        let legacy = format!("{folder}/skills/specify-formal-properties/SKILL.md");
        if let Some(text) = current(root, &legacy)? {
            let digest = sha(text);
            if !include_str!("legacy-digests.txt")
                .lines()
                .any(|h| h == digest)
            {
                return Err(format!(
                    "Preserving customized {legacy}. Migrate local edits manually."
                ));
            }
            plan.edits.push(Edit {
                file: legacy,
                body: None,
                executable: false,
            })
        }
        let skill = format!("{folder}/skills/specify-sdd/SKILL.md");
        plan.update(&skill, SKILL, false, Some(&old["skillSha256"]))?;
        skills.push(root.join(skill));
    }
    let push = push_status(root, cmd)?;
    let mut hooks = json!({"prePush":push});
    if enabled("claude") {
        plan.update(
            SETTINGS,
            &stop(current(root, SETTINGS)?.as_deref(), cmd)?,
            false,
            None,
        )?;
        hooks["stop"] = json!(root.join(SETTINGS))
    }
    if push == "installed" {
        plan.update(PUSH, &push_script(cmd), true, None)?
    }
    if meta != old {
        plan.update(RECORD, &pretty(&meta), false, None)?
    }
    // A version 1 baseline keys gaps by message text, which releases reword. Rewrite its keys in
    // place: the recorded hashes are kept, so the gate sees the same gaps.
    if let Some(text) = current(root, BASELINE)?
        .as_deref()
        .and_then(migrated_baseline)
    {
        plan.update(BASELINE, &text, false, None)?
    }
    let mut findings = vec![];
    project_file(root, WORKFLOW)?;
    let refs = Regex::new(
        r#"(?m)^\s*uses:\s*["']?gm2211/specify/\.github/workflows/formal\.yml@([^\s"']+)"#,
    )
    .unwrap();
    let pins = Regex::new(r#"(?m)^\s*specify-ref:\s*["']?([^\s"']+)"#).unwrap();
    let folder = root.join(".github/workflows");
    if folder.exists() {
        for entry in fs::read_dir(folder).map_err(err)? {
            let file = format!(
                ".github/workflows/{}",
                entry.map_err(err)?.file_name().to_string_lossy()
            );
            if !(file.ends_with(".yml") || file.ends_with(".yaml")) || managed && file == WORKFLOW {
                continue;
            }
            let text = current(root, &file)?.unwrap_or_default();
            if refs.is_match(&text)
                && refs
                    .captures_iter(&text)
                    .chain(pins.captures_iter(&text))
                    .any(|c| c[1] != format!("v{version}"))
            {
                findings.push(format!(
                    "{file}: review Specify workflow and specify-ref pins against v{version}"
                ))
            }
        }
    }
    findings.sort();
    let local = if push == "installed" && !root.join(PUSH).exists() {
        vec![PUSH]
    } else {
        vec![]
    };
    let architecture = plan_architecture(&mut plan, (inputs.supported, inputs.unsupported))?;
    let toolchain = toolchain(root, ci && managed, inputs)?;
    let changes = plan
        .edits
        .iter()
        .map(|e| e.file.as_str())
        .filter(|f| !local.contains(f))
        .collect::<Vec<_>>();
    if changes.iter().collect::<HashSet<_>>().len() != changes.len() {
        return Err("Conflicting installation targets".into());
    }
    plan.report = json!({"root":root,"architecture":architecture,"command":cmd,"tools":tools,"agents":target,"skills":skills,"hooks":hooks,"from":old["cliVersion"],"to":version,"changes":changes,"localSetup":local,"findings":findings,"toolchain":toolchain});
    Ok(plan)
}
fn init_openspec(root: &Path, o: &Value, tools: &Value) -> R<()> {
    let tools = arr(tools).iter().map(s).collect::<Vec<_>>().join(",");
    let candidates = if let Some(bin) = o["openspec-bin"].as_str() {
        vec![(bin, vec![])]
    } else {
        vec![
            ("openspec", vec![]),
            ("npx", vec!["--yes", "@fission-ai/openspec@1.16.0"]),
        ]
    };
    for (bin, args) in candidates {
        let output = Command::new(bin)
            .current_dir(root)
            .args(args)
            .args(["init", "--tools", &tools, "."])
            .stdin(Stdio::null())
            .output();
        match output {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(format!("openspec init failed: {e}")),
            Ok(out) => {
                eprint!(
                    "{}{}",
                    String::from_utf8_lossy(&out.stdout),
                    String::from_utf8_lossy(&out.stderr)
                );
                if out.status.success() {
                    return Ok(());
                }
                return Err(format!(
                    "openspec init exited with status {}",
                    out.status.code().unwrap_or(-1)
                ));
            }
        }
    }
    Err("OpenSpec is not installed and npx is unavailable; install @fission-ai/openspec or pass --skip-openspec".into())
}
fn execute(cmd: &str, root: &Path, o: &Value, inputs: &Inputs) -> R<(Value, i32)> {
    let version = env!("CARGO_PKG_VERSION");
    let config = project_file(root, CONFIG)?;
    if cmd != "init" && !config.exists() {
        return Err(format!("Missing {CONFIG}. Run init first."));
    }
    crate::common::config(root)?;
    let init = cmd == "init";
    let mut p = plan(root, version, o, inputs, init)?;
    if cmd == "init" {
        if !root.is_dir() {
            return Err(format!(
                "Project root is not a directory: {}",
                root.display()
            ));
        }
        let validate = || -> R<PathBuf> {
            project_file(root, CONFIG)?;
            crate::common::config(root)?;
            project_file(root, "openspec/config.yaml")?;
            project_file(root, "formal/README.md")
        };
        let mut readme = validate()?;
        let had = root.join("openspec").exists();
        let status = if o["skip-openspec"] == true {
            "skipped"
        } else if had {
            "existing"
        } else {
            if let Err(e) = init_openspec(root, o, &p.report["tools"]) {
                eprintln!("{e}");
                return Ok((Value::Null, 2));
            }
            readme = validate()?;
            p = plan(root, version, o, inputs, init)?;
            "initialized"
        };
        if !readme.exists() {
            create(
                &readme,
                &format!(
                    "# Formal models\n\nRun `{} guide` from the project root for current usage.\n",
                    s(&p.report["command"])
                ),
            )?
        }
        if !config.exists() {
            create(
                &config,
                &pretty(
                    &json!({"schemaVersion":1,"architecture":architecture_policy(),"policy":o["policy"].as_str().unwrap_or(if had{"warn"}else{"strict"}),"testReports":arr(&o["testReports"]),"reviewRecords":REVIEW_RECORDS}),
                ),
            )?
        }
        p.apply()?;
        let mut v = p.report;
        v["openspec"] = json!(status);
        v["formal"] = json!(root.join("formal"));
        v["config"] = json!(config);
        v["initialized"] = json!(true);
        if let Some(step) = v["toolchain"]["next"].as_str() {
            v["next"] = json!(step)
        }
        if let Some(first) = arr(&v["skills"]).first().cloned() {
            v["skill"] = first
        }
        return Ok((v, 0));
    }
    let upgrading = cmd == "upgrade";
    let apply = upgrading && o["dry-run"] != true;
    if apply {
        p.apply()?
    }
    let mut v = p.report;
    let mut next = vec![];
    if !arr(&v["findings"]).is_empty() {
        next.push("Review version pins in project-owned workflows.")
    }
    let uncovered = v["toolchain"]["uncovered"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    if !uncovered.is_empty() {
        next.push(uncovered.as_str())
    }
    if !upgrading && !arr(&v["changes"]).is_empty() {
        next.push("Review installation drift with upgrade --dry-run.")
    }
    let install = v["toolchain"]["next"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    if upgrading {
        if !install.is_empty() && uncovered.is_empty() {
            next.push(install.as_str())
        }
        next.push(ASSESS_NEXT);
        if let Some(old) = v["from"].as_str()
            && old
                .split('.')
                .filter_map(|n| n.parse::<u64>().ok())
                .collect::<Vec<_>>()
                < vec![0, 13, 9]
        {
            v["newCapabilities"] = json!([{"since":"0.13.9","command":"assess","purpose":"Compare specification coverage with sanitized logs and metrics, including unlinked operations."}]);
        }
    }
    let ok = upgrading || next.is_empty();
    if !apply && !arr(&v["localSetup"]).is_empty() {
        v["hooks"]["prePush"] = json!("missing");
        next.push("Run init to install the local pre-push hook.")
    }
    v["ok"] = json!(ok);
    v["applied"] = json!(apply);
    if !next.is_empty() {
        v["next"] = json!(next.join(" "))
    }
    Ok((v, i32::from(!ok)))
}
/// What setup needs from verification: source counts for AEL and the tools that specs link.
pub(crate) struct Inputs {
    pub supported: usize,
    pub unsupported: usize,
    /// Linked tool and the first requirement that links it.
    pub linked: std::collections::BTreeMap<String, String>,
}
impl Inputs {
    pub(crate) fn new(
        (supported, unsupported): (Vec<String>, Vec<String>),
        linked: std::collections::BTreeMap<String, String>,
    ) -> Self {
        Inputs {
            supported: supported.len(),
            unsupported: unsupported.len(),
            linked,
        }
    }
}
pub(super) fn run(cmd: &str, root: &Path, o: &Value, inputs: Inputs) -> R<(Value, i32)> {
    match execute(cmd, root, o, &inputs) {
        Err(e) if cmd != "init" => Ok((
            json!({"root":root,"ok":false,"findings":[e]}),
            if cmd == "doctor" { 1 } else { 2 },
        )),
        r => r,
    }
}

use serde_yaml::Value;
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    io::{Read, Seek, Write},
    path::Path,
    process::{Command, Stdio},
};

pub(super) struct Requirement {
    pub(super) id: String,
    pub(super) file: String,
    pub(super) text: String,
    pub(super) paths: Vec<String>,
    pub(super) tests: Vec<String>,
    pub(super) models: Vec<String>,
    pub(super) line: usize,
}

type Files = BTreeMap<String, String>;

fn relative(base: &str, path: &str) -> Result<String, String> {
    let mut parts = base
        .split('/')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>();
    let invalid = || format!("Invalid repository-relative path: {path}");
    if path.contains(['\\', ':', '\0', '\r', '\n']) {
        return Err(invalid());
    }
    for part in path.split('/') {
        match part {
            "" | ".git" => return Err(invalid()),
            "." => {}
            ".." if !base.is_empty() => {
                parts.pop().ok_or_else(invalid)?;
            }
            ".." => return Err(invalid()),
            _ => parts.push(part),
        }
    }
    if parts.is_empty() {
        return Err(invalid());
    }
    Ok(parts.join("/"))
}

fn git(root: &Path) -> Command {
    let mut command = Command::new("git");
    command.current_dir(root);
    command
}

fn historical(
    root: &Path,
    rev: &str,
    base: &str,
    wanted: impl Fn(&str) -> bool,
) -> Result<Files, String> {
    if !matches!(rev.len(), 40 | 64) || !rev.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("Expected a resolved commit ID, got {rev}"));
    }
    let output = git(root)
        .args(["--literal-pathspecs", "ls-tree", "-rz", rev, "--", base])
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(format!(
            "Cannot list catalog at {rev}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let tree = String::from_utf8(output.stdout).map_err(|e| e.to_string())?;
    let mut blobs = Vec::new();
    let mut request = tempfile::tempfile().map_err(|e| e.to_string())?;
    for entry in tree.split_terminator('\0') {
        let (meta, path) = entry.split_once('\t').ok_or("Invalid git tree entry")?;
        if path != base && !wanted(path) {
            continue;
        }
        let (mode, oid) = meta
            .split_once(" blob ")
            .ok_or_else(|| format!("{path}: expected a regular catalog file"))?;
        if path == base || !matches!(mode, "100644" | "100755") {
            return Err(format!(
                "{path}: expected a regular catalog file inside {base}"
            ));
        }
        writeln!(request, "{oid}").map_err(|e| e.to_string())?;
        blobs.push((path, oid));
    }
    if blobs.is_empty() {
        return Ok(Files::new());
    }
    request.rewind().map_err(|e| e.to_string())?;
    let output = git(root)
        .args(["cat-file", "--batch"])
        .stdin(Stdio::from(request))
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(format!(
            "Cannot read catalog at {rev}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let mut data = output.stdout.as_slice();
    let mut files = Files::new();
    for (path, oid) in blobs {
        let end = data
            .iter()
            .position(|&b| b == b'\n')
            .ok_or("Missing git blob header")?;
        let header = std::str::from_utf8(&data[..end]).map_err(|e| e.to_string())?;
        let len = header
            .strip_prefix(oid)
            .and_then(|s| s.strip_prefix(" blob "))
            .and_then(|s| s.parse::<usize>().ok())
            .ok_or("Invalid git blob header")?;
        data = &data[end + 1..];
        let (blob, rest) = data.split_at_checked(len).ok_or("Incomplete git blob")?;
        data = rest
            .strip_prefix(b"\n")
            .ok_or("Invalid git blob terminator")?;
        let text = std::str::from_utf8(blob).map_err(|e| format!("{path}: {e}"))?;
        files.insert(path.to_owned(), text.to_owned());
    }
    Ok(files)
}

fn working(root: &Path, base: &str, wanted: impl Fn(&str) -> bool) -> Result<Files, String> {
    fn walk(
        root: &Path,
        path: &Path,
        wanted: &impl Fn(&str) -> bool,
        files: &mut Files,
    ) -> Result<(), String> {
        for entry in fs::read_dir(path).map_err(|e| format!("{}: {e}", path.display()))? {
            let entry = entry.map_err(|e| e.to_string())?;
            let child = entry.path();
            let file = child
                .strip_prefix(root)
                .unwrap()
                .to_str()
                .ok_or("Non-UTF-8 catalog path")?;
            let kind = entry.file_type().map_err(|e| format!("{file}: {e}"))?;
            if kind.is_dir() {
                walk(root, &child, wanted, files)?;
            } else if wanted(file) {
                if !kind.is_file() {
                    return Err(format!("{file}: expected a regular catalog file"));
                }
                let mut text = String::new();
                fs::File::open(&child)
                    .and_then(|mut f| f.read_to_string(&mut text))
                    .map_err(|e| format!("{file}: {e}"))?;
                files.insert(file.to_owned(), text);
            }
        }
        Ok(())
    }
    let mut path = root.to_path_buf();
    for part in base.split('/') {
        path.push(part);
        match fs::symlink_metadata(&path) {
            Ok(meta) if meta.is_dir() => {}
            Ok(_) => {
                return Err(format!(
                    "{}: expected a regular catalog directory",
                    path.display()
                ));
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Files::new()),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        }
    }
    let mut files = Files::new();
    walk(root, &path, &wanted, &mut files)?;
    Ok(files)
}

fn delta_capability(file: &str) -> Option<&str> {
    let (change, path) = file.strip_prefix("openspec/changes/")?.split_once('/')?;
    if change == "archive"
        || change.is_empty()
        || !change
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    {
        return None;
    }
    path.strip_prefix("specs/")?.strip_suffix("/spec.md")
}

fn openspec(files: &Files) -> Result<Vec<Requirement>, String> {
    use serde_json::Value as Json;
    fn items(node: &Json) -> impl Iterator<Item = &Json> {
        node.as_array().into_iter().flatten()
    }
    let mut requirements = BTreeMap::new();
    let mut changes = BTreeMap::new();
    for (file, text) in files {
        let delta = delta_capability(file);
        let capability = delta
            .or_else(|| {
                file.strip_prefix("openspec/specs/")?
                    .strip_suffix("/spec.md")
            })
            .ok_or_else(|| format!("{file}: missing capability directory"))?;
        let parsed = crate::spec::scan(text, capability, file);
        let parsed_requirements = &parsed["requirements"];
        let removed = &parsed["removedIds"];
        if items(parsed_requirements).next().is_none() && items(removed).next().is_none() {
            return Err(format!("{file}: no OpenSpec requirements"));
        }
        let record_change = |changes: &mut BTreeMap<String, (String, Option<Requirement>)>,
                             id: String,
                             req| {
            if let Some((previous, _)) = changes.get(&id) {
                return Err(format!(
                    "{file}: conflicting active changes for requirement {id} (also in {previous})"
                ));
            }
            changes.insert(id, (file.to_owned(), req));
            Ok(())
        };
        for removed in items(removed) {
            let id = removed.as_str().unwrap();
            if delta.is_none() {
                return Err(format!(
                    "{file}: unexpected removed requirement {id} in canonical spec"
                ));
            }
            record_change(&mut changes, id.to_owned(), None)?;
        }
        for node in items(&parsed["references"]).chain(items(&parsed["verifies"])) {
            if let Some(error) = node["error"].as_str() {
                return Err(format!("{file}:{}: {error}", node["source"]["line"]));
            }
        }
        for node in items(parsed_requirements) {
            let id = node["requirementId"].as_str().unwrap().to_owned();
            let matches = |item: &&Json| item["requirementId"].as_str() == Some(&id);
            let line = node["source"]["line"].as_u64().unwrap() as usize;
            if let Some(error) = items(&node["bindingErrors"]).next() {
                return Err(error.as_str().unwrap().to_owned());
            }
            let paths = items(&node["bindings"])
                .filter(|binding| binding["kind"] == "Implementation")
                .map(|binding| relative("", binding["file"].as_str().unwrap()))
                .collect::<Result<Vec<_>, _>>()?;
            let tests = items(&parsed["verifies"])
                .filter(matches)
                .filter_map(|item| item["test"].as_str().map(str::to_owned))
                .collect();
            let models = items(&parsed["references"])
                .filter(matches)
                .flat_map(|item| {
                    ["file", "challenge"]
                        .into_iter()
                        .filter_map(|key| item["check"][key].as_str())
                })
                .map(|path| relative("", path))
                .collect::<Result<Vec<_>, _>>()?;
            let prose = node["text"].as_str().unwrap();
            if prose.is_empty() {
                return Err(format!("{file}:{line}: requirement {id} has no prose"));
            }
            // Ignore wrapping and blank lines, retaining Markdown scenario headings and steps.
            let text = prose.split_whitespace().collect::<Vec<_>>().join(" ");
            let req = Requirement {
                id: id.clone(),
                file: file.to_owned(),
                text,
                paths,
                tests,
                models,
                line,
            };
            if delta.is_some() {
                record_change(&mut changes, id, Some(req))?;
            } else if requirements.insert(id.clone(), req).is_some() {
                return Err(format!("{file}:{line}: duplicate requirement {id}"));
            }
        }
    }
    for (id, (_, change)) in changes {
        if let Some(req) = change {
            requirements.insert(id, req);
        } else {
            requirements.remove(&id);
        }
    }
    Ok(requirements.into_values().collect())
}

fn yaml(files: &Files, file: &str) -> Result<Value, String> {
    let text = files
        .get(file)
        .ok_or_else(|| format!("Missing legacy catalog file: {file}"))?;
    serde_yaml::from_str(text).map_err(|e| format!("{file}: {e}"))
}

fn field<'a>(value: &'a Value, key: &str, file: &str) -> Result<&'a str, String> {
    value[key]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("{file}: expected nonempty {key}"))
}

fn legacy(files: &Files, base: &str) -> Result<Vec<Requirement>, String> {
    let manifest = format!("{base}/spec.yaml");
    if !files.contains_key(&manifest) && files.is_empty() {
        return Ok(Vec::new());
    }
    let spec = yaml(files, &manifest)?;
    let areas = spec["areas"]
        .as_sequence()
        .ok_or_else(|| format!("{manifest}: expected areas list"))?;
    let mut requirements = Vec::new();
    for entry in areas {
        let area = entry
            .as_str()
            .ok_or_else(|| format!("{manifest}: expected an area file path"))?;
        let file = format!("{base}/{}", relative("", area)?);
        let area = yaml(files, &file)?;
        let behaviors = area["behaviors"]
            .as_sequence()
            .ok_or_else(|| format!("{file}: expected behaviors list"))?;
        for behavior in behaviors {
            let id = field(behavior, "id", &file)?.to_owned();
            let description = field(behavior, "description", &file)?;
            let details = match &behavior["details"] {
                Value::Null => "",
                _ => field(behavior, "details", &file)?,
            };
            let text = [description, details]
                .into_iter()
                .flat_map(str::split_whitespace)
                .collect::<Vec<_>>()
                .join(" ");
            let models = match &behavior["formal"] {
                Value::Null => Vec::new(),
                formal => formal
                    .as_sequence()
                    .ok_or_else(|| format!("{file}: expected formal links list"))?
                    .iter()
                    .map(|link| relative(base, field(link, "file", &file)?))
                    .collect::<Result<Vec<_>, _>>()?,
            };
            let line = files[&file]
                .lines()
                .enumerate()
                .find_map(|(line, source)| {
                    let raw = source
                        .trim()
                        .strip_prefix('-')?
                        .trim_start()
                        .strip_prefix("id:")?;
                    let value = serde_yaml::from_str::<Value>(raw).ok()?;
                    (value.as_str() == Some(&id)).then_some(line + 1)
                })
                .unwrap_or(1);
            requirements.push(Requirement {
                id,
                file: file.to_owned(),
                text,
                paths: Vec::new(),
                tests: Vec::new(),
                models,
                line,
            });
        }
    }
    Ok(requirements)
}

pub(super) fn load(
    root: &Path,
    rev: Option<&str>,
    legacy_spec: Option<&str>,
) -> Result<Vec<Requirement>, String> {
    let read = |base, wanted: fn(&str) -> bool| match rev {
        Some(rev) => historical(root, rev, base, wanted),
        None => working(root, base, wanted),
    };
    let mut requirements = if let Some(spec) = legacy_spec {
        let base = relative("", spec)?;
        let files = read(&base, |path| {
            path.ends_with(".yaml") || path.ends_with(".yml")
        })?;
        legacy(&files, &base)?
    } else {
        let mut files = read("openspec/specs", |path| path.ends_with("/spec.md"))?;
        files.extend(read("openspec/changes", |path| {
            delta_capability(path).is_some()
        })?);
        openspec(&files)?
    };
    let mut seen = HashSet::new();
    for req in &mut requirements {
        if !seen.insert(req.id.clone()) {
            return Err(format!(
                "{}:{}: duplicate requirement {}",
                req.file, req.line, req.id
            ));
        }
        for links in [&mut req.paths, &mut req.tests, &mut req.models] {
            links.sort();
            links.dedup();
        }
    }
    Ok(requirements)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn openspec_scenarios_are_prose_and_bindings_are_separate() {
        let file = "openspec/specs/session/spec.md";
        let prose = "## Requirements\n### Requirement: Keep state\n                     The session SHALL keep state.\n\n                     #### Scenario: Close\n- **THEN** the session retains state\n";
        let catalog = |body: &str| {
            openspec(&Files::from([(file.to_owned(), body.to_owned())]))
                .unwrap()
                .remove(0)
        };
        let old = catalog(&format!("{prose}\n- Implementation: src/old.rs\n"));
        let new = catalog(&format!(
            "{prose}\n- Implementation: src/new.rs\n- Verify: test keeps state\n- Formal: quint formal/Session.qnt keepsState\n"
        ));
        assert_eq!(old.text, new.text);
        assert!(new.text.contains("Scenario: Close - **THEN**"));
        assert_eq!(new.id, "session/Keep state");
        assert_eq!(new.line, 2);
        assert_eq!(new.paths, ["src/new.rs"]);
        assert_eq!(new.tests, ["keeps state"]);
        assert_eq!(new.models, ["formal/Session.qnt"]);
    }

    #[test]
    fn active_delta_overlays_requirements_and_excludes_archive() {
        let root = tempfile::tempdir().unwrap();
        let write = |path: &str, content: &str| {
            let file = root.path().join(path);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, content).unwrap();
        };
        write(
            "openspec/specs/jobs/spec.md",
            "### Requirement: Pause\nThe worker SHALL pause.\n### Requirement: Resume\nThe worker SHALL resume.\n",
        );
        let delta = "openspec/changes/worker/specs/jobs/spec.md";
        write(
            delta,
            "## MODIFIED Requirements\n### Requirement: Pause\nThe worker SHALL pause immediately.\n## REMOVED Requirements\n### Requirement: Resume\n## ADDED Requirements\n### Requirement: Drain\nThe worker SHALL drain.\n",
        );
        write(
            "openspec/changes/archive/past/specs/jobs/spec.md",
            "## ADDED Requirements\n### Requirement: No longer relevant\nPast behavior.\n",
        );
        let result = load(root.path(), None, None).unwrap();
        assert_eq!(
            result.iter().map(|req| req.id.as_str()).collect::<Vec<_>>(),
            ["jobs/Drain", "jobs/Pause"]
        );
        assert_eq!(result[1].file, delta);
        assert!(result[1].text.contains("immediately"));
        write(
            "openspec/changes/conflict/specs/jobs/spec.md",
            "## REMOVED Requirements\n### Requirement: Pause\n",
        );
        let error = load(root.path(), None, None).err().unwrap();
        assert!(error.contains("conflicting active changes for requirement jobs/Pause"));
    }

    #[test]
    fn legacy_uses_manifest_behavior_ids_and_resolves_model_paths() {
        let root = tempfile::tempdir().unwrap();
        let base = root.path().join("spec/app.spec");
        fs::create_dir_all(base.join("areas")).unwrap();
        fs::write(base.join("spec.yaml"), "areas: [areas/job.yaml]\n").unwrap();
        let area = base.join("areas/job.yaml");
        let behavior = "  - id: 'job-resumes'\n    description: A job resumes.\n    formal:\n      - tool: quint\n        file: ../quint/Job.qnt\n";
        fs::write(&area, format!("id: jobs\nbehaviors:\n{behavior}")).unwrap();
        fs::write(base.join("areas/unlisted.yaml"), "invalid: [").unwrap();
        let result = load(root.path(), None, Some("spec/app.spec")).unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].id, "job-resumes");
        assert_eq!(result[0].line, 3);
        assert_eq!(result[0].models, ["spec/quint/Job.qnt"]);
        fs::write(&area, format!("behaviors:\n{behavior}{behavior}")).unwrap();
        assert!(
            load(root.path(), None, Some("spec/app.spec"))
                .err()
                .unwrap()
                .contains("duplicate requirement")
        );
        fs::write(
            &area,
            format!(
                "behaviors:\n{}",
                behavior.replace("../quint", "../../../outside")
            ),
        )
        .unwrap();
        assert!(load(root.path(), None, Some("spec/app.spec")).is_err());
        fs::write(base.join("spec.yaml"), "areas: [../job.yaml]\n").unwrap();
        assert!(load(root.path(), None, Some("spec/app.spec")).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn working_catalog_does_not_follow_symlinks() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path(), root.path().join("openspec")).unwrap();
        assert!(load(root.path(), None, None).is_err());
    }
}

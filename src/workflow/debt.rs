use super::*;
use sha2::{Digest, Sha256};
use std::process::{Command, Stdio};
pub(super) const BASELINE: &str = "formal/specify.baseline.json";

pub(super) fn git(root: &Path, args: &[&str]) -> Option<String> {
    let mut cmd = Command::new("git");
    cmd.current_dir(root)
        .args([
            "--no-optional-locks",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "log.showSignature=false",
        ])
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped());
    if args.first() == Some(&"diff") {
        let keys = git(root, &["config", "--null", "--name-only", "--list"])?;
        for (i, key) in keys
            .split('\0')
            .filter(|k| {
                k.starts_with("filter.")
                    && matches!(k.rsplit('.').next(), Some("clean" | "process" | "required"))
            })
            .enumerate()
        {
            if i >= 128 || key.contains('=') {
                return None;
            }
            cmd.arg("-c").arg(format!(
                "{key}={}",
                if key.ends_with(".required") {
                    "false"
                } else {
                    ""
                }
            ));
        }
    }
    let mut child = cmd.args(args).spawn().ok()?;
    let out = child.stdout.take()?;
    let log = args.first() == Some(&"log");
    let limit = if log { 1 << 20 } else { 16 << 20 };
    let reader = std::thread::spawn(move || {
        let mut bytes = vec![];
        out.take(limit + 1).read_to_end(&mut bytes).ok()?;
        (bytes.len() <= limit as usize).then(|| String::from_utf8_lossy(&bytes).into_owned())
    });
    let start = std::time::Instant::now();
    loop {
        if let Some(status) = child.try_wait().ok()? {
            return if status.success() {
                reader.join().ok()?
            } else {
                None
            };
        }
        if start.elapsed().as_secs() >= if log { 2 } else { 10 } {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(std::time::Duration::from_millis(2))
    }
}
pub fn revision(root: &Path, base: &str) -> Option<String> {
    if !re!(r"^[\w./@^~][\w./@^~-]*$").is_match(base) {
        return None;
    }
    Some(
        git(
            root,
            &[
                "rev-parse",
                "--verify",
                "--end-of-options",
                &format!("{base}^{{commit}}"),
            ],
        )?
        .trim()
        .into(),
    )
}
pub fn file_at(root: &Path, base: &str, file: &str) -> Option<String> {
    let sha = revision(root, base)?;
    git(root, &["show", &format!("{sha}:./{file}")])
}
pub(super) fn paths(text: String) -> HashSet<String> {
    text.split_terminator('\0')
        .filter(|x| !x.is_empty())
        .map(String::from)
        .collect()
}
pub(super) fn diff(root: &Path, base: &str) -> Option<HashSet<String>> {
    let mut args = vec![
        "diff",
        "--no-ext-diff",
        "--no-textconv",
        "--ignore-submodules=all",
        "--no-renames",
        "--name-only",
        "-z",
        "--relative",
    ];
    if !base.is_empty() {
        args.push(base)
    }
    args.extend(["--", "."]);
    let mut files = paths(git(root, &args)?);
    files.extend(paths(git(
        root,
        &[
            "ls-files",
            "--others",
            "--exclude-standard",
            "-z",
            "--",
            ".",
        ],
    )?));
    Some(files)
}
pub fn changed(root: &Path, base: &str) -> Option<HashSet<String>> {
    let sha = revision(root, base)?;
    let mut files = diff(root, &sha)?;
    if base != "HEAD" && files.iter().any(|f| f.starts_with("openspec/changes/")) {
        let fork = git(root, &["merge-base", &sha, "HEAD"])?;
        if fork.trim() != sha {
            let own = diff(root, fork.trim())?;
            files.retain(|f| !f.starts_with("openspec/changes/") || own.contains(f))
        }
    }
    Some(files)
}
pub(super) fn location(root: &Path, file: &str) -> &'static str {
    if file.is_empty()
        || file.contains(['\\', '\0'])
        || Path::new(file).is_absolute()
        || file
            .split('/')
            .any(|x| x == ".." || x.eq_ignore_ascii_case(".git"))
    {
        return "invalid";
    }
    let mut path = root.to_path_buf();
    let mut kind = "directory";
    for part in file.split('/') {
        if kind != "directory" {
            return "invalid";
        }
        path.push(part);
        kind = match path.symlink_metadata() {
            Ok(m) if m.is_file() => "file",
            Ok(m) if m.is_dir() => "directory",
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return "missing",
            _ => return "invalid",
        }
    }
    kind
}
pub fn local(root: &Path, file: &str) -> bool {
    location(root, file) == "file"
}
pub(super) fn deltas(root: &Path, files: &HashSet<String>) -> BTreeMap<String, BTreeSet<String>> {
    let active = spec::changes(root);
    let mut map = BTreeMap::new();
    for f in files {
        if let Some(m) =
            re!(r"^openspec/changes/(archive/)?([\w.-]+)/specs/(.+)/spec\.md$").captures(f)
        {
            if (m.get(1).is_none() && !active.iter().any(|a| a == &m[2])) || !local(root, f) {
                continue;
            }
            if let Ok(body) = fs::read_to_string(root.join(f)) {
                let scan = spec::scan(&body, &m[3], f);
                for k in ["requirementIds", "removedIds"] {
                    for id in vals(&scan[k]) {
                        map.entry(id.to_owned())
                            .or_insert_with(BTreeSet::new)
                            .insert(f.clone());
                    }
                }
            }
        }
    }
    map
}
pub fn covered(root: &Path, files: &HashSet<String>) -> HashSet<String> {
    deltas(root, files).into_keys().collect()
}
fn key(f: &Value) -> String {
    json!([f["requirementId"], f["rule"], f["message"]]).to_string()
}
fn bound(r: &Value) -> impl Iterator<Item = &str> {
    arr(&r["bindings"])
        .iter()
        .filter(|b| b["kind"] == "Implementation")
        .map(|b| s(&b["file"]))
}
fn digest(root: &Path, f: &str) -> Res<String> {
    if !local(root, f) {
        return Ok("missing".into());
    }
    let mut hash = Sha256::new();
    let mut file = open(&root.join(f)).map_err(|e| e.to_string())?;
    std::io::copy(&mut file, &mut hash).map_err(|e| e.to_string())?;
    Ok(format!("{:x}", hash.finalize()))
}
fn outstanding(root: &Path, scan: &Value) -> Res {
    let mut debt = json!({"version":1,"sources":{},"findings":{}});
    let findings = checks::policy(scan);
    let mut ids = HashSet::new();
    for r in arr(&scan["requirements"]) {
        let id = &r["requirementId"];
        if !ids.insert(s(id)) {
            return Err(format!("Duplicate requirement: {}", s(id)));
        }
        let own: Vec<_> = findings
            .iter()
            .filter(|f| f["requirementId"] == *id)
            .collect();
        if own.is_empty() {
            continue;
        }
        let inputs = arr(&r["bindings"])
            .iter()
            .map(|b| digest(root, s(&b["file"])))
            .collect::<Res<Vec<_>>>()?;
        let hash = format!(
            "{:x}",
            Sha256::digest(json!({"content":content(scan,r),"inputs":inputs}).to_string())
        );
        for f in own {
            debt["findings"][key(f)] = json!(hash)
        }
    }
    let linked: HashSet<_> = arr(&scan["requirements"]).iter().flat_map(bound).collect();
    let mut files = if git(root, &["rev-parse", "--is-inside-work-tree"])
        .is_some_and(|s| s.trim() == "true")
    {
        paths(
            git(
                root,
                &[
                    "ls-files",
                    "-z",
                    "--cached",
                    "--others",
                    "--exclude-standard",
                    "--",
                    ".",
                ],
            )
            .ok_or("Could not enumerate project files")?,
        )
        .into_iter()
        .collect()
    } else {
        let (files, partial) = walk(root, "", Mode::Coverage, 20000);
        if partial && root.join(BASELINE).exists() {
            return Err(
                "Incomplete file inventory. Initialize Git before baselining this project.".into(),
            );
        }
        files
    };
    files.sort();
    for f in files {
        if production(&f) && !linked.contains(f.as_str()) && local(root, &f) {
            debt["sources"][&f] = json!(digest(root, &f)?);
        }
    }
    Ok(debt)
}
fn parse(text: &str) -> Res {
    let d: Value = serde_json::from_str(text).unwrap_or_default();
    if d["version"] != 1
        || !["sources", "findings"].iter().all(|k| {
            d[k].as_object()
                .is_some_and(|o| o.values().all(|x| re!("^[0-9a-f]{64}$").is_match(s(x))))
        })
    {
        return Err(format!("Invalid {BASELINE}"));
    }
    Ok(d)
}
fn expansion(allowed: &Value, current: &Value) -> Vec<String> {
    let mut errors = vec![];
    for k in ["sources", "findings"] {
        for (id, hash) in current[k].as_object().unwrap() {
            if allowed[k][id] != *hash {
                errors.push(if k=="sources"{format!("{id}: new or changed unbound source. Add an Implementation: binding to an OpenSpec requirement")}else{format!("New or changed coverage gap: {id}")})
            }
        }
    }
    errors
}
pub fn baseline(root: &Path, refresh: bool) -> Res {
    let exists = local(root, BASELINE);
    if exists != refresh {
        return Err(if exists {
            "Baseline exists. Use --refresh to retire resolved gaps."
        } else {
            "No existing baseline to refresh"
        }
        .into());
    }
    let mut debt = outstanding(root, &scan(root, None)?)?;
    let file = root.join(BASELINE);
    for text in [
        if exists {
            Some(fs::read_to_string(&file).map_err(|e| e.to_string())?)
        } else {
            None
        },
        file_at(root, "HEAD", BASELINE),
    ]
    .into_iter()
    .flatten()
    {
        let errors = expansion(&parse(&text)?, &debt);
        if !errors.is_empty() {
            return Err(errors.join("\n"));
        }
    }
    if !matches!(location(root, "formal"), "directory" | "missing")
        || !matches!(location(root, BASELINE), "file" | "missing")
    {
        return Err("Unsafe formal directory".into());
    }
    let dir = root.join("formal");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let text = format!("{debt:#}\n");
    if fs::read_to_string(&file).ok() != Some(text.clone()) {
        let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
        tmp.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
        tmp.persist(&file).map_err(|e| e.to_string())?;
    }
    debt["file"] = json!(file);
    Ok(debt)
}
pub fn assess_baseline(
    root: &Path,
    scan: &Value,
    base: &str,
    incremental: bool,
    extra: &[Value],
) -> Value {
    let mut errors = vec![];
    let mut warnings = vec![];
    let mut grandfathered = BTreeSet::new();
    let result = (|| -> Res<()> {
        let previous = file_at(root, base, BASELINE);
        if !local(root, BASELINE) {
            if incremental || previous.is_some() {
                errors.push(format!(
                    "Missing {BASELINE}. Restore it or run specify baseline on initial adoption."
                ))
            }
            return Ok(());
        }
        let allowed = parse(&fs::read_to_string(root.join(BASELINE)).map_err(|e| e.to_string())?)?;
        if let Some(previous) = previous {
            errors.extend(expansion(&parse(&previous)?, &allowed))
        }
        let current = outstanding(root, scan)?;
        let mut remaining = current.clone();
        for f in extra.iter().flat_map(bound) {
            remaining["sources"].as_object_mut().unwrap().remove(f);
        }
        for finding in checks::policy(scan) {
            let id = &finding["requirementId"];
            let k = key(&finding);
            if !incremental || allowed["findings"][&k].is_null() {
                continue;
            }
            let linked: Vec<_> = own(&scan["requirements"], id).flat_map(bound).collect();
            let resolved = !linked.is_empty()
                && extra.iter().any(|r| {
                    r["requirementId"] == *id && linked.iter().all(|f| bound(r).any(|p| p == *f))
                });
            if resolved {
                remaining["findings"].as_object_mut().unwrap().remove(&k);
            }
            if resolved || current["findings"][&k] == allowed["findings"][&k] {
                grandfathered.insert(s(id).to_owned());
            }
        }
        let gaps = expansion(&allowed, &remaining);
        if gaps.is_empty()
            && ["sources", "findings"].iter().any(|k| {
                allowed[k]
                    .as_object()
                    .unwrap()
                    .keys()
                    .any(|id| current[k][id].is_null())
            })
        {
            errors.push(
                "Resolved baseline debt. Run specify baseline --refresh and commit the reduction."
                    .into(),
            )
        }
        errors.extend(gaps);
        let n = current["sources"].as_object().unwrap().len();
        if n > 0 {
            warnings.push(format!(
                "{n} baseline source files have no implementation binding. Review specify status."
            ))
        }
        Ok(())
    })();
    if let Err(e) = result {
        errors.push(e)
    }
    json!({"errors":errors,"warnings":warnings,"grandfathered":grandfathered})
}

pub fn gap_lines(cfg: &Value) -> Vec<String> {
    arr(&cfg["knownGaps"])
        .iter()
        .map(|g| {
            format!(
                "Known gap {} — {} ({})",
                s(&g["issue"]),
                s(&g["summary"]),
                vals(&g["paths"]).join(", ")
            )
        })
        .collect()
}

pub(super) fn touches(gap: &Value, files: &HashSet<String>) -> bool {
    vals(&gap["paths"]).iter().any(|p| files.contains(*p))
}

pub fn assess_gaps(
    root: &Path,
    base: &str,
    files: Option<&HashSet<String>>,
    cfg: &Value,
) -> Res<(Vec<String>, Vec<String>)> {
    let mut warnings = gap_lines(cfg);
    let mut errors = vec![];
    let Some(files) = files else {
        if !warnings.is_empty() {
            errors.push("Cannot assess known gaps without a Git base".into())
        }
        return Ok((errors, warnings));
    };
    let mut gaps = BTreeMap::new();
    if files.contains("formal/specify.json")
        && let Some(raw) = file_at(root, base, "formal/specify.json")
    {
        let old: Value = serde_json::from_str(&raw)
            .map_err(|_| "Cannot read base configuration for known gaps")?;
        crate::common::validate_gaps(&old)?;
        for g in arr(&old["knownGaps"]) {
            gaps.insert(s(&g["issue"]).to_owned(), (Some(g.clone()), None));
        }
    }
    for g in arr(&cfg["knownGaps"]) {
        gaps.entry(s(&g["issue"]).to_owned()).or_default().1 = Some(g);
    }
    if gaps.is_empty() {
        return Ok((errors, warnings));
    }
    let mut decisions = BTreeSet::new();
    for file in files {
        if !re!(r"^openspec/changes/(?:archive/)?[\w.-]+/proposal\.md$").is_match(file)
            || !local(root, file)
        {
            continue;
        }
        let old = file_at(root, base, file).unwrap_or_default();
        let prior: HashSet<_> = old.lines().map(str::trim).collect();
        let body = fs::read_to_string(root.join(file)).map_err(|e| e.to_string())?;
        for line in body.lines().map(str::trim) {
            if !prior.contains(line) && re!(r"^(Defer|Resolve): #[0-9]+ — \S").is_match(line) {
                decisions.insert(line.to_owned());
            }
        }
    }
    for (issue, (old, current)) in gaps {
        let removed = current.is_none();
        let changed = old.as_ref().is_some_and(|g| Some(g) != current);
        if !changed && !current.is_some_and(|g| touches(g, files)) {
            continue;
        }
        let action = if removed { "Resolve" } else { "Defer" };
        let prefix = format!("{action}: {issue} — ");
        if let Some(line) = decisions.iter().find(|l| l.starts_with(&prefix)) {
            warnings.push(line.clone());
        } else {
            errors.push(format!("Known gap {issue}: add '{prefix}reason' in a changed openspec/changes/<change>/proposal.md"));
        }
    }
    Ok((errors, warnings))
}

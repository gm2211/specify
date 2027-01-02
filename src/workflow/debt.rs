use super::*;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::process::{Command, Stdio};
pub(super) const BASELINE: &str = "formal/specify.baseline.json";

pub(crate) fn git(root: &Path, args: &[&str]) -> Option<String> {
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
/// The commit where HEAD left `base`, when `base` has moved on since then.
pub fn fork_point(root: &Path, base: &str) -> Option<String> {
    let sha = revision(root, base)?;
    let fork = git(root, &["merge-base", &sha, "HEAD"])?.trim().to_owned();
    (!fork.is_empty() && fork != sha).then_some(fork)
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
/// A recorded gap's stable identity: requirement, rule and, for a per-property rule, the property.
/// The message is display text and stays out of the key, so rewording a message keeps the gap.
fn key(f: &Value) -> String {
    identity(
        s(&f["requirementId"]),
        s(&f["rule"]),
        f["property"].as_str(),
    )
}
fn identity(id: &str, rule: &str, property: Option<&str>) -> String {
    match property {
        Some(p) => json!([id, rule, p]),
        None => json!([id, rule]),
    }
    .to_string()
}
/// Baselines before 0.16.1 (`version` 1) keyed gaps by `[requirement, rule, message]`.
/// `no-before` messages start with the property name.
fn legacy_key(k: &str) -> Option<String> {
    let parts: Vec<String> = serde_json::from_str(k).ok()?;
    let [id, rule, message] = parts.as_slice() else {
        return None;
    };
    let property = if rule == "no-before" {
        Some(message.split_once(" has no expect=fails link")?.0)
    } else {
        None
    };
    Some(identity(id, rule, property))
}
/// Display label for a gap key: the requirement and the current message when known.
fn label(labels: &HashMap<String, String>, k: &str) -> String {
    labels.get(k).cloned().unwrap_or_else(|| k.to_owned())
}
fn labels(scan: &Value) -> HashMap<String, String> {
    checks::policy(scan)
        .iter()
        .map(|f| {
            (
                key(f),
                format!(
                    "{} ({}): {}",
                    s(&f["requirementId"]),
                    s(&f["rule"]),
                    s(&f["message"])
                ),
            )
        })
        .collect()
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
pub(crate) fn production_files(root: &Path, architecture: bool) -> Res<Vec<String>> {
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
        if partial {
            return Err(
                "Incomplete file inventory. Initialize Git before baselining this project.".into(),
            );
        }
        files
    };
    files.sort();
    files.retain(|f| {
        // In Rust and Go, "spec" frequently names a production module, e.g. src/spec.rs.
        let source = production(f)
            || architecture
                && (f.ends_with(".go") || f.ends_with(".rs"))
                && production(&f.replace("spec.", "module."));
        source && local(root, f)
    });
    Ok(files)
}
fn outstanding(root: &Path, scan: &Value, architecture: &Value) -> Res {
    let mut debt = json!({"version":VERSION,"sources":{},"findings":{}});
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
    for f in production_files(root, false)? {
        if !linked.contains(f.as_str()) {
            debt["sources"][&f] = json!(digest(root, &f)?);
        }
    }
    if architecture["restricted"] == true && architecture["error"].is_null() {
        debt["architecture"] = json!({});
        for f in vals(&architecture["uncovered"]) {
            debt["architecture"][f] = json!(digest(root, f)?);
        }
    }
    Ok(debt)
}
const CATEGORIES: [&str; 3] = ["sources", "findings", "architecture"];
fn categories(d: &Value) -> impl Iterator<Item = &'static str> {
    CATEGORIES
        .into_iter()
        .filter(|&k| k != "architecture" || d.get(k).is_some())
}
/// Baseline format. Version 1 keyed gaps by message text; version 2 by stable identity.
const VERSION: u64 = 2;
fn parse(text: &str) -> Res {
    read_baseline(text).map(|(d, _)| d)
}
/// Reads a baseline, translating a version 1 ledger to stable keys. The flag is true for version 1.
/// Translation keeps every hash, so it never adds a gap or changes a recorded one.
pub(super) fn read_baseline(text: &str) -> Res<(Value, bool)> {
    let invalid = || format!("Invalid {BASELINE}");
    let mut d: Value = serde_json::from_str(text).unwrap_or_default();
    let legacy = d["version"] == 1;
    if !(legacy || d["version"] == VERSION)
        || !categories(&d).all(|k| {
            d[k].as_object()
                .is_some_and(|o| o.values().all(|x| re!("^[0-9a-f]{64}$").is_match(s(x))))
        })
    {
        return Err(invalid());
    }
    if legacy {
        let mut findings = serde_json::Map::new();
        for (k, hash) in d["findings"].as_object().unwrap() {
            let id = legacy_key(k).ok_or_else(invalid)?;
            if findings.get(&id).is_some_and(|h| h != hash) {
                return Err(invalid());
            }
            findings.insert(id, hash.clone());
        }
        let mut keys: Vec<_> = findings.into_iter().collect();
        keys.sort_by(|a, b| a.0.cmp(&b.0));
        d["findings"] = Value::Object(keys.into_iter().collect());
        d["version"] = json!(VERSION);
    }
    Ok((d, legacy))
}
/// The committed baseline rewritten in the current format, when it still uses version 1.
/// `upgrade` and `converge` write it in place; the gate accepts it because identities and hashes
/// are unchanged.
pub(crate) fn migrated_baseline(root: &Path) -> Option<String> {
    if !local(root, BASELINE) {
        return None;
    }
    let (d, legacy) = read_baseline(&fs::read_to_string(root.join(BASELINE)).ok()?).ok()?;
    legacy.then(|| format!("{d:#}\n"))
}
fn expansion(allowed: &Value, current: &Value, labels: &HashMap<String, String>) -> Vec<String> {
    let mut errors = vec![];
    for k in categories(current) {
        for (id, hash) in current[k].as_object().unwrap() {
            if allowed[k][id] != *hash {
                errors.push(match k {
                    "sources"=>format!("{id}: new or changed unbound source. Add an Implementation: binding to an OpenSpec requirement"),
                    "architecture"=>format!("{id}: new or changed source without AEL ownership. Bind it to a component."),
                    _=>format!("New or changed coverage gap: {}", label(labels, id)),
                })
            }
        }
    }
    errors
}
// An older installation has no architecture ledger. Its first AEL snapshot
// may only grandfather sources unchanged from the reviewed base. Keep even
// an empty ledger so deleting it cannot reset the no-expansion rule.
fn compare_baselines(
    root: &Path,
    base: &str,
    previous: Option<&str>,
    next: &Value,
    labels: &HashMap<String, String>,
) -> Res<Vec<String>> {
    let mut prior = previous.map(parse).transpose()?;
    if prior
        .as_ref()
        .is_some_and(|d| d.get("architecture").is_some())
        && next.get("architecture").is_none()
    {
        return Err(
            "Cannot drop architecture baseline. Restore AEL checks before refreshing.".into(),
        );
    }
    if let Some(ledger) = next["architecture"].as_object()
        && !ledger.is_empty()
        && prior
            .as_ref()
            .is_none_or(|d| d.get("architecture").is_none())
    {
        if let Some(rev) = revision(root, base) {
            let changes = diff(root, &rev)
                .ok_or("Cannot compare initial architecture coverage against base")?;
            if let Some(file) = ledger.keys().find(|p| changes.contains(*p)) {
                return Err(format!(
                    "{file}: cannot baseline new or modified architecture gaps"
                ));
            }
        }
        if let Some(d) = &mut prior {
            d["architecture"] = next["architecture"].clone();
        }
    }
    Ok(prior.map_or_else(Vec::new, |d| expansion(&d, next, labels)))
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
    let scanned = scan(root, None)?;
    let labels = labels(&scanned);
    let mut debt = outstanding(root, &scanned, &crate::architecture::inspect(root))?;
    let file = root.join(BASELINE);
    for text in [
        if exists {
            Some(fs::read_to_string(&file).map_err(|e| e.to_string())?)
        } else {
            None
        },
        file_at(root, "HEAD", BASELINE),
    ] {
        let errors = compare_baselines(root, "HEAD", text.as_deref(), &debt, &labels)?;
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
    warn: bool,
    extra: &[Value],
    architecture: &Value,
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
        let (allowed, legacy) =
            read_baseline(&fs::read_to_string(root.join(BASELINE)).map_err(|e| e.to_string())?)?;
        if legacy {
            warnings.push(format!(
                "{BASELINE} uses the version 1 format, keyed by message text. Run specify upgrade to migrate it in place."
            ));
        }
        let labels = labels(scan);
        errors.extend(compare_baselines(
            root,
            base,
            previous.as_deref(),
            &allowed,
            &labels,
        )?);
        let current = outstanding(root, scan, architecture)?;
        if incremental
            && current.get("architecture").is_some()
            && allowed.get("architecture").is_none()
        {
            errors.push("Record initial AEL ownership with specify baseline --refresh.".into());
        }
        let mut remaining = current.clone();
        // Strict and warn report all missing ownership directly in the project check.
        // Only incremental policy compares active gaps with the architecture ledger.
        if !incremental {
            remaining.as_object_mut().unwrap().remove("architecture");
        }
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
        // Under warn, a recorded gap whose inputs changed is reported without failing.
        // Gaps the baseline does not record still fail.
        let mut changed_gaps = false;
        if warn {
            remaining["findings"]
                .as_object_mut()
                .unwrap()
                .retain(|k, hash| {
                    let changed = allowed["findings"].get(k).is_some_and(|h| h != hash);
                    if changed {
                        changed_gaps = true;
                        warnings.push(format!("Changed coverage gap: {}", label(&labels, k)));
                    }
                    !changed
                });
        }
        let gaps = expansion(&allowed, &remaining, &labels);
        // Paying debt down is progress, not a failure: say how to record it, but only
        // new or changed gaps (and edits to the baseline itself) fail the gate.
        if gaps.is_empty()
            && !changed_gaps
            && categories(&allowed)
                .filter(|&k| incremental || k != "architecture")
                .any(|k| {
                    allowed[k]
                        .as_object()
                        .unwrap()
                        .keys()
                        .any(|id| current[k][id].is_null())
                })
        {
            warnings.push(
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

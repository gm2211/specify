//! One compact record per gate run, kept in Git so runs from every machine can be counted.
//! Recording only warns on failure. It never changes the gate verdict.
use super::{arr, s, sha, with_env};
use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const REF: &str = "refs/notes/specify-gate";
const TRACKING: &str = "refs/notes/remotes/origin/specify-gate";
const FETCH: &str = "+refs/notes/specify-gate*:refs/notes/remotes/origin/specify-gate*";
const FILE: &str = "specify-gate.jsonl";
const LOCAL_MS: u64 = 5_000;
const NETWORK_MS: u64 = 20_000;
/// Notes commits carry a fixed identity, so they never leak a user or host name.
const GIT_ENV: [(&str, &str); 6] = [
    ("GIT_AUTHOR_NAME", "specify"),
    ("GIT_AUTHOR_EMAIL", "specify@localhost"),
    ("GIT_COMMITTER_NAME", "specify"),
    ("GIT_COMMITTER_EMAIL", "specify@localhost"),
    ("GIT_TERMINAL_PROMPT", "0"),
    ("GCM_INTERACTIVE", "never"),
];

fn git(root: &Path, args: &[&str], ms: u64) -> Result<String, String> {
    let r = with_env(root, "git", args, ms, &GIT_ENV);
    if r["exitCode"] == 0 {
        return Ok(s(&r["stdout"]).trim().to_owned());
    }
    let detail = [s(&r["message"]), s(&r["stderr"]).trim()]
        .into_iter()
        .find(|d| !d.is_empty())
        .unwrap_or("failed")
        .to_owned();
    Err(format!("git {}: {detail}", args[0]))
}

fn common_dir(root: &Path) -> Option<PathBuf> {
    let dir = git(root, &["rev-parse", "--git-common-dir"], LOCAL_MS).ok()?;
    Some(root.join(dir))
}

/// Serializes notes writers in one repository, since `git notes` updates its ref unconditionally.
struct Lock {
    _file: fs::File,
}
impl Lock {
    fn acquire(common: &Path) -> Result<Self, String> {
        let file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(common.join("specify-gate.lock"))
            .map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::fd::AsRawFd;
            let start = Instant::now();
            // SAFETY: the descriptor stays open for as long as the lock is held.
            while unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
                if start.elapsed() > Duration::from_millis(LOCAL_MS) {
                    return Err("another run holds the gate record lock".into());
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        Ok(Self { _file: file })
    }
}

/// An environment variable wins over `gate.<key>` in formal/specify.json.
fn setting(root: &Path, variable: &str, key: &str, default: bool) -> bool {
    if let Ok(v) = env::var(variable)
        && !v.is_empty()
    {
        return !matches!(
            v.to_ascii_lowercase().as_str(),
            "0" | "false" | "no" | "off"
        );
    }
    // Read leniently: a run that fails on an invalid configuration still honors the opt-out.
    fs::read_to_string(root.join(super::CONFIG))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|c| c["gate"][key].as_bool())
        .unwrap_or(default)
}

fn host() -> String {
    let mut name = [0u8; 256];
    #[cfg(unix)]
    // SAFETY: the buffer outlives the call and its length is passed.
    unsafe {
        libc::gethostname(name.as_mut_ptr().cast(), name.len() - 1);
    }
    sha(name.split(|&b| b == 0).next().unwrap_or_default())[..12].to_owned()
}

/// Days since 1970-01-01 to a calendar date (Howard Hinnant's civil_from_days).
fn date(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}
fn days(date: &str) -> Option<i64> {
    let mut parts = date.get(..10)?.split('-').map(str::parse::<i64>);
    let (y, m, d) = (
        parts.next()?.ok()?,
        parts.next()?.ok()?,
        parts.next()?.ok()?,
    );
    let y = y - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    Some(era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468)
}
fn timestamp(since_epoch: Duration) -> String {
    let secs = since_epoch.as_secs() as i64;
    format!(
        "{}T{:02}:{:02}:{:02}.{:03}Z",
        date(secs.div_euclid(86_400)),
        secs.rem_euclid(86_400) / 3600,
        secs.rem_euclid(3600) / 60,
        secs.rem_euclid(60),
        since_epoch.subsec_millis()
    )
}
/// The Monday that starts the week of an ISO timestamp. 1970-01-01 was a Thursday.
fn week(time: &str) -> String {
    days(time).map_or_else(|| "unknown".into(), |d| date(d - (d + 3).rem_euclid(7)))
}

fn build(root: &Path, opts: &Value, outcome: Result<&Value, ()>, wall: Duration) -> Value {
    let commit = env::var("SPECIFY_RECORD_COMMIT")
        .ok()
        .filter(|c| c.len() == 40 && c.bytes().all(|b| b.is_ascii_hexdigit()))
        .or_else(|| git(root, &["rev-parse", "--verify", "-q", "HEAD"], LOCAL_MS).ok());
    let branch = git(root, &["symbolic-ref", "--short", "-q", "HEAD"], LOCAL_MS)
        .ok()
        .or_else(|| {
            ["GITHUB_HEAD_REF", "GITHUB_REF_NAME"]
                .iter()
                .find_map(|k| env::var(k).ok().filter(|v| !v.is_empty()))
        });
    let project = git(root, &["rev-parse", "--show-prefix"], LOCAL_MS).unwrap_or_default();
    let (pass, policy, failures) = match outcome {
        Ok(summary) => (
            summary["valid"] == true,
            summary["policy"].clone(),
            summary["failureCodes"].clone(),
        ),
        // The run stopped before a verdict, so there is only one reason code.
        Err(()) => (false, opts["policy"].clone(), json!([{"code":"error"}])),
    };
    let partial: Vec<_> = ["changed", "skip-verify", "tool"]
        .into_iter()
        .filter(|k| !opts[*k].is_null())
        .collect();
    let mut record = Map::new();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    // Merging and counting drop identical lines, so two runs must never write the same one.
    let id = sha(format!("{} {}", now.as_nanos(), std::process::id()) + &root.to_string_lossy());
    // `time` stays first so record lines sort by time.
    for (key, value) in [
        ("time", json!(timestamp(now))),
        ("id", json!(id[..16])),
        ("commit", json!(commit)),
        ("branch", json!(branch)),
        ("host", json!(host())),
        ("version", json!(env!("CARGO_PKG_VERSION"))),
        ("project", json!(project.trim_end_matches('/'))),
        ("policy", policy),
        ("pass", json!(pass)),
        ("ms", json!(wall.as_millis() as u64)),
        ("hook", opts["hook"].clone()),
        ("partial", json!(partial)),
        ("ci", json!(env::var("CI").is_ok_and(|v| !v.is_empty()))),
        ("failures", failures),
    ] {
        let empty = value.is_null()
            || value.as_str() == Some("")
            || value.as_array().is_some_and(Vec::is_empty);
        if !empty {
            record.insert(key.into(), value);
        }
    }
    Value::Object(record)
}

fn append(root: &Path, common: &Path, record: &Value) -> Result<(), String> {
    let line = record.to_string();
    let _lock = Lock::acquire(common)?;
    let file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(common.join(FILE))
        // One write per record keeps concurrent lines whole.
        .and_then(|mut f| f.write_all(format!("{line}\n").as_bytes()));
    let note = match record["commit"].as_str() {
        Some(commit) => git(
            root,
            &["notes", "--ref", REF, "append", "-m", &line, commit],
            LOCAL_MS,
        )
        .map(drop),
        None => Ok(()),
    };
    file.map_err(|e| format!("{FILE}: {e}")).and(note)
}

/// Merges the remote records into the local ref and publishes the union.
pub(crate) fn push(root: &Path) -> Result<(), String> {
    let common = common_dir(root).ok_or("not a Git repository")?;
    git(root, &["remote", "get-url", "origin"], LOCAL_MS)?;
    let merge = [
        "notes",
        "--ref",
        REF,
        "merge",
        "-q",
        "-s",
        "cat_sort_uniq",
        TRACKING,
    ];
    let spec = format!("{REF}:{REF}");
    // A pre-push hook runs the gate, so hooks must not run for this push.
    let publish = ["push", "--no-verify", "-q", "origin", &spec];
    let mut last = String::new();
    for _ in 0..5 {
        git(
            root,
            &["fetch", "-q", "--no-tags", "origin", FETCH],
            NETWORK_MS,
        )?;
        {
            let _lock = Lock::acquire(&common)?;
            if git(root, &["rev-parse", "--verify", "-q", TRACKING], LOCAL_MS).is_ok() {
                git(root, &merge, LOCAL_MS)?;
            }
        }
        if git(root, &["rev-parse", "--verify", "-q", REF], LOCAL_MS).is_err() {
            return Ok(());
        }
        match git(root, &publish, NETWORK_MS) {
            Ok(_) => return Ok(()),
            // Another machine pushed first. Merge its records and try again.
            Err(e)
                if ["rejected", "cannot lock", "failed to update"]
                    .iter()
                    .any(|m| e.contains(m)) =>
            {
                last = e
            }
            Err(e) => return Err(e),
        }
    }
    Err(last)
}

/// Writes the record for one gate run and pushes when asked to. Failures only warn.
pub(crate) fn record(root: &Path, opts: &Value, outcome: Result<&Value, ()>, wall: Duration) {
    if !setting(root, "SPECIFY_GATE_RECORD", "record", true) {
        return;
    }
    // Outside Git there is nowhere to keep records.
    let Some(common) = common_dir(root) else {
        return;
    };
    if let Err(e) = append(root, &common, &build(root, opts, outcome, wall)) {
        eprintln!("Warning: gate run record not saved: {e}");
    }
    let wanted = opts["push-records"] == true
        || setting(root, "SPECIFY_GATE_PUSH_RECORDS", "pushRecords", false);
    if wanted && let Err(e) = push(root) {
        eprintln!("Warning: gate run records not pushed: {e}");
    }
}

/// Every record known here: local and fetched notes plus the local file, without duplicates.
fn load(root: &Path) -> Result<Vec<Value>, String> {
    let common = common_dir(root).ok_or("gate-stats needs a Git repository")?;
    let mut lines: BTreeSet<String> = fs::read_to_string(common.join(FILE))
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect();
    for name in [REF, TRACKING] {
        // Read directly: a long history outgrows the captured-process output limit.
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(root)
            .args(["grep", "-h", "--full-name", "-e", "^{", name, "--", ":/"])
            .output()
            .map_err(|e| format!("git grep: {e}"))?;
        lines.extend(
            String::from_utf8_lossy(&out.stdout)
                .lines()
                .map(str::to_owned),
        );
    }
    // Lines start with the time, so the set is already in order.
    Ok(lines
        .iter()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|r| r["time"].is_string() && r["pass"].is_boolean())
        .collect())
}

fn summarize(records: &[&Value]) -> Value {
    let runs = records.len();
    let passed = records.iter().filter(|r| r["pass"] == true).count();
    let mut times: Vec<u64> = records.iter().filter_map(|r| r["ms"].as_u64()).collect();
    times.sort_unstable();
    // Nearest-rank percentile.
    let percentile = |p: usize| times.get((times.len() * p).div_ceil(100).saturating_sub(1));
    let rate = (runs > 0).then(|| (passed as f64 * 1000.0 / runs as f64).round() / 1000.0);
    json!({"runs":runs,"passed":passed,"passRate":rate,"p50Ms":percentile(50),"p95Ms":percentile(95)})
}
fn grouped(records: &[&Value], key: impl Fn(&Value) -> String) -> Value {
    let mut groups = BTreeMap::<String, Vec<&Value>>::new();
    for r in records {
        groups.entry(key(r)).or_default().push(r);
    }
    Value::Object(
        groups
            .into_iter()
            .map(|(k, v)| (k, summarize(&v)))
            .collect(),
    )
}
/// Counts the runs that hit each key, most frequent first.
fn reasons(records: &[&Value], key: impl Fn(&Value) -> Option<String>) -> Vec<(String, usize)> {
    let mut counts = BTreeMap::<String, usize>::new();
    for r in records {
        let seen: BTreeSet<_> = arr(&r["failures"]).iter().filter_map(&key).collect();
        for k in seen {
            *counts.entry(k).or_default() += 1;
        }
    }
    let mut counts: Vec<_> = counts.into_iter().collect();
    counts.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    counts
}
fn aggregate(records: &[Value], since: Option<&str>) -> Value {
    let records: Vec<&Value> = records
        .iter()
        .filter(|r| since.is_none_or(|d| s(&r["time"]) >= d))
        .collect();
    let mut out = summarize(&records);
    let by_reason: Vec<_> = reasons(&records, |f| f["code"].as_str().map(str::to_owned))
        .into_iter()
        .map(|(code, runs)| json!({"code":code,"runs":runs}))
        .collect();
    let by_check: Vec<_> = reasons(&records, |f| {
        Some(format!("{}\n{}", f["id"].as_str()?, s(&f["code"])))
    })
    .into_iter()
    .take(20)
    .filter_map(|(k, runs)| {
        let (id, code) = k.split_once('\n')?;
        Some(json!({"id":id,"code":code,"runs":runs}))
    })
    .collect();
    out["since"] = json!(since);
    out["failuresByReason"] = json!(by_reason);
    out["failuresByCheck"] = json!(by_check);
    out["byWeek"] = grouped(&records, |r| week(s(&r["time"])));
    out["byHost"] = grouped(&records, |r| s(&r["host"]).to_owned());
    out
}

fn render(v: &Value) -> String {
    let line = |g: &Value| {
        format!(
            "{} runs, {} passed ({}), p50 {} ms, p95 {} ms",
            g["runs"],
            g["passed"],
            g["passRate"]
                .as_f64()
                .map_or_else(|| "-".into(), |r| format!("{:.1}%", r * 100.0)),
            g["p50Ms"],
            g["p95Ms"]
        )
    };
    let mut out = format!("Gate runs: {}", line(v));
    for (title, key) in [("By week (Monday)", "byWeek"), ("By host hash", "byHost")] {
        out += &format!("\n\n{title}");
        for (name, group) in v[key].as_object().into_iter().flatten() {
            out += &format!("\n  {name}  {}", line(group));
        }
    }
    out += "\n\nFailing runs by reason";
    for r in arr(&v["failuresByReason"]) {
        out += &format!("\n  {:>5}  {}", r["runs"].to_string(), s(&r["code"]));
    }
    out += "\n\nMost frequent failing checks";
    for r in arr(&v["failuresByCheck"]) {
        out += &format!(
            "\n  {:>5}  {}  {}",
            r["runs"].to_string(),
            s(&r["code"]),
            s(&r["id"])
        );
    }
    out
}

pub(crate) fn stats(root: &Path, opts: &Value) -> Result<(Value, i32), String> {
    let since = opts["since"].as_str();
    if let Some(d) = since
        && (d.len() != 10 || days(d).map(date).as_deref() != Some(d))
    {
        return Err("--since must be a date such as 2026-01-31".into());
    }
    let fetch = ["fetch", "-q", "--no-tags", "origin", FETCH];
    if git(root, &["remote", "get-url", "origin"], LOCAL_MS).is_ok()
        && let Err(e) = git(root, &fetch, NETWORK_MS)
    {
        eprintln!("Warning: using records already here: {e}");
    }
    let out = aggregate(&load(root)?, since);
    let human = opts["fields"].is_null() && matches!(s(&opts["format"]), "text" | "markdown");
    Ok((if human { json!(render(&out)) } else { out }, 0))
}

#[cfg(test)]
mod tests;

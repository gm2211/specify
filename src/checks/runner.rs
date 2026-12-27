use super::*;
use std::{
    io::Read,
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicI32, AtomicUsize, Ordering},
    },
};
const LIMIT: usize = 1024 * 1024;
static SIGNAL: AtomicI32 = AtomicI32::new(0);
#[cfg(unix)]
static ACTIVE: std::sync::Mutex<(usize, [libc::sighandler_t; 2])> =
    std::sync::Mutex::new((0, [libc::SIG_DFL; 2]));
#[cfg(unix)]
struct SignalGuard;
#[cfg(unix)]
const SIGNALS: [i32; 2] = [libc::SIGINT, libc::SIGTERM];
#[cfg(unix)]
impl SignalGuard {
    fn register() -> Self {
        let mut state = ACTIVE.lock().unwrap();
        if state.0 == 0 {
            // Install exactly once for overlapping children. The handler only sets an atomic flag.
            for (i, sig) in SIGNALS.into_iter().enumerate() {
                state.1[i] =
                    unsafe { libc::signal(sig, interrupted as *const () as libc::sighandler_t) };
            }
        }
        state.0 += 1;
        Self
    }
}
#[cfg(unix)]
impl Drop for SignalGuard {
    fn drop(&mut self) {
        let mut state = ACTIVE.lock().unwrap();
        state.0 -= 1;
        if state.0 == 0 {
            for (sig, handler) in SIGNALS.into_iter().zip(state.1) {
                // Return control to the handler that was active before the first spawn.
                unsafe {
                    libc::signal(sig, handler);
                }
            }
            let interrupted = SIGNAL.swap(0, Ordering::SeqCst);
            if interrupted != 0 {
                unsafe {
                    libc::raise(interrupted);
                }
            }
        }
    }
}
extern "C" fn interrupted(sig: i32) {
    SIGNAL.store(sig, Ordering::SeqCst)
}
fn collect(
    mut stream: impl Read + Send + 'static,
    total: Arc<AtomicUsize>,
) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let mut v = vec![];
        let mut buffer = [0; 8192];
        while let Ok(n) = stream.read(&mut buffer) {
            if n == 0 {
                break;
            }
            let cap = LIMIT.saturating_sub(total.fetch_add(n, Ordering::Relaxed));
            v.extend_from_slice(&buffer[..cap.min(n)]);
            if n > cap {
                break;
            }
        }
        String::from_utf8_lossy(&v).into_owned()
    })
}
pub fn process(root: &Path, exe: &str, args: &[&str], timeout_ms: u64) -> Value {
    with_env(root, exe, args, timeout_ms, &[])
}
pub(crate) fn with_env(
    root: &Path,
    exe: &str,
    args: &[&str],
    timeout_ms: u64,
    env: &[(&str, &str)],
) -> Value {
    let start = Instant::now();
    let mut cmd = Command::new(exe);
    cmd.args(args)
        .current_dir(root)
        .envs(env.iter().copied())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    #[cfg(unix)]
    let _signals = SignalGuard::register();
    let mut result = json!({"exitCode":null,"stdout":"","stderr":"","timedOut":false,"unavailable":false,"outputLimit":false,"durationMs":0});
    let mut child = match cmd.spawn() {
        Ok(v) => v,
        Err(e) => {
            result["unavailable"] = json!(e.kind() == std::io::ErrorKind::NotFound);
            result["message"] = json!(if e.kind() == std::io::ErrorKind::NotFound {
                format!("spawn {exe} ENOENT")
            } else {
                format!("{exe}: {e}")
            });
            return result;
        }
    };

    let total = Arc::new(AtomicUsize::new(0));
    let stdout = collect(child.stdout.take().unwrap(), total.clone());
    let stderr = collect(child.stderr.take().unwrap(), total.clone());
    loop {
        let limit = total.load(Ordering::Relaxed) > LIMIT;
        let timeout = start.elapsed() >= Duration::from_millis(timeout_ms);
        if limit || timeout || SIGNAL.load(Ordering::SeqCst) != 0 {
            result["outputLimit"] = json!(limit);
            if timeout {
                result["timedOut"] = json!(true);
                result["message"] = json!(format!("process exceeded {timeout_ms}ms timeout"))
            }
            #[cfg(unix)]
            {
                // The child is group leader. Keep its PID unreaped through the grace period.
                let group = -(child.id() as i32);
                unsafe {
                    libc::kill(group, libc::SIGTERM);
                }
                thread::sleep(Duration::from_millis(200));
                unsafe {
                    libc::kill(group, libc::SIGKILL);
                }
            }
            let _ = child.kill();
            break;
        }
        if stdout.is_finished() && stderr.is_finished() && child.try_wait().ok().flatten().is_some()
        {
            break;
        }
        thread::sleep(Duration::from_millis(3))
    }
    result["exitCode"] = json!(child.wait().ok().and_then(|e| e.code()));
    result["stdout"] = json!(stdout.join().unwrap_or_default());
    result["stderr"] = json!(stderr.join().unwrap_or_default());
    result["durationMs"] = json!(start.elapsed().as_millis());
    result
}
fn model_hash(root: &Path) -> Result<String, String> {
    let mut list = vec![];
    for p in files(
        root,
        &[
            ".git",
            "node_modules",
            ".lake",
            ".specify",
            "_apalache-out",
            "dist",
            "build",
            "target",
        ],
    )? {
        let name = p.file_name().unwrap().to_string_lossy();
        if name.ends_with(".qnt")
            || name.ends_with(".lean")
            || matches!(
                &*name,
                "lakefile.toml" | "lake-manifest.json" | "lean-toolchain"
            )
        {
            list.push((
                p.strip_prefix(root).unwrap().to_owned(),
                sha(fs::read(&p).map_err(|e| e.to_string())?),
            ))
        }
    }
    Ok(sha(json!(list).to_string()))
}
pub(super) fn execute(
    root: &Path,
    opts: &Value,
    refs: &[Value],
    deps: &HashSet<String>,
    ms: u64,
    jobs: usize,
    cache: bool,
) -> Vec<Value> {
    let hash = if cache && opts["no-cache"] != true {
        model_hash(root).ok()
    } else {
        None
    };
    let mut versions = HashMap::new();
    let keys: Vec<_> = refs
        .iter()
        .map(|r| {
            let models = hash.as_ref()?;
            let c = &r["check"];
            let tool = s(&c["tool"]);
            if deps.contains(s(&r["requirementId"]))
                || !matches!(tool, "lean" | "quint")
                || !c["challenge"].is_null()
            {
                return None;
            }
            let version = versions
                .entry(tool)
                .or_insert_with(|| {
                    let p = process(
                        root,
                        opt(opts, &format!("{tool}-bin"), tool),
                        &["--version"],
                        30000,
                    );
                    let v = format!("{}\n{}", s(&p["stdout"]), s(&p["stderr"]));
                    (p["exitCode"] == 0
                        && p["timedOut"] == false
                        && p["outputLimit"] == false
                        && !v.trim().is_empty())
                    .then(|| v.trim().to_string())
                })
                .as_ref()?;
            Some(root.join(".specify/cache/gate").join(format!(
                "{}.json",
                sha(json!([1, c, models, version]).to_string())
            )))
        })
        .collect();
    let hits: Vec<_> = (0..refs.len())
        .map(|i| {
            keys[i]
                .as_ref()
                .and_then(|p| parse(&read(p).ok()?).ok())
                .map(|v| v["outcome"].clone())
                .filter(|v| v["status"] == refs[i]["check"]["expect"])
        })
        .collect();
    let run = |i: usize| {
        let r = &refs[i];
        let c = &r["check"];
        let mut v = subset(r, &["requirementId", "source", "check", "change"]);
        let outcome = if let Some(o) = hits[i].clone() {
            v["cached"] = json!(true);
            o
        } else {
            adapters::check(root, r, opts, ms)
        };
        let ok = verdict::matches(s(&outcome["status"]), s(&c["expect"]));
        if let Some(p) = keys[i].as_ref().filter(|_| ok && v["cached"] != true) {
            let _ = save(p, &outcome);
        }
        v["outcome"] = outcome;
        v["ok"] = json!(ok);
        v
    };
    if jobs <= 1 {
        return (0..refs.len()).map(run).collect();
    }
    let (order, first) = schedule(refs, &hits);
    let next = AtomicUsize::new(0);
    let warming = std::sync::Mutex::new(first);
    let warmed = std::sync::Condvar::new();
    let output = std::sync::Mutex::new(vec![Value::Null; refs.len()]);
    thread::scope(|scope| {
        for _ in 0..jobs.min(refs.len()) {
            scope.spawn(|| {
                loop {
                    let n = next.fetch_add(1, Ordering::Relaxed);
                    if n >= order.len() {
                        break;
                    }
                    if n >= first {
                        let mut left = warming.lock().unwrap();
                        while *left > 0
                            && hits[order[n]].is_none()
                            && needs_download(&refs[order[n]]["check"]).is_some()
                        {
                            left = warmed.wait(left).unwrap();
                        }
                    }
                    let v = run(order[n]);
                    output.lock().unwrap()[order[n]] = v;
                    if n < first {
                        *warming.lock().unwrap() -= 1;
                        warmed.notify_all();
                    }
                }
            });
        }
    });
    output.into_inner().unwrap()
}
/// The tool distribution Quint downloads into its home directory on first use: Apalache (which
/// also compiles models for TLC) for `verify`, and the evaluator for `run --backend rust`.
fn needs_download(c: &Value) -> Option<&'static str> {
    match (s(&c["tool"]), s(&c["mode"]), s(&c["backend"])) {
        ("quint", "simulate", "rust") => Some("evaluator"),
        ("quint", "simulate", _) => None,
        ("quint", _, _) => Some("apalache"),
        _ => None,
    }
}
/// Orders concurrent work so that concurrent Quint runs never race to download and unpack the
/// same distribution into a missing Quint home: the first uncached run that needs each download
/// starts first, checks that download nothing follow, and the other runs needing a download wait
/// until the warm-up runs finish. Returns the order and how many warm-up runs lead it.
fn schedule(refs: &[Value], hits: &[Option<Value>]) -> (Vec<usize>, usize) {
    let mut seen = HashSet::new();
    let (warm, rest): (Vec<_>, Vec<_>) = (0..refs.len()).partition(|&i| {
        hits[i].is_none() && needs_download(&refs[i]["check"]).is_some_and(|d| seen.insert(d))
    });
    let (free, wait): (Vec<_>, Vec<_>) = rest
        .into_iter()
        .partition(|&i| hits[i].is_some() || needs_download(&refs[i]["check"]).is_none());
    let first = warm.len();
    (warm.into_iter().chain(free).chain(wait).collect(), first)
}
fn save(p: &Path, o: &Value) -> std::io::Result<()> {
    let dir = p.parent().unwrap();
    fs::create_dir_all(dir)?;
    fs::write(dir.join(".gitignore"), "*\n")?;
    let tmp = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer(&tmp, &json!({"outcome":o}))?;
    tmp.persist(p)?;
    Ok(())
}

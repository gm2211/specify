use super::*;
use std::os::unix::fs::MetadataExt;
pub fn compare_lean(
    root: &Path,
    check: &Value,
    challenge: &str,
    lake: &str,
    timeout_ms: u64,
) -> Value {
    let trusted = std::env::var("SPECIFY_TRUSTED_LOCAL_LEAN").as_deref() == Ok("1")
        && std::env::var("CI").unwrap_or_default().is_empty();
    let mut v = json!({"evidence":"lean-comparison","statement":check["property"],"sandboxed":!trusted,"stdout":"","stderr":"","durationMs":0,"exitCode":null});
    let go = || -> R<Value> {
        let temp = tempfile::Builder::new()
            .prefix("specify-comparator-")
            .tempdir()
            .map_err(err)?;
        let dir = temp.path();
        let approved = root.join(challenge);
        let solution = root.join(s(&check["file"]));
        let a = approved.metadata().map_err(err)?;
        let b = solution.metadata().map_err(err)?;
        if !a.is_file() || !b.is_file() || (a.dev(), a.ino()) == (b.dev(), b.ino()) {
            return Err("Comparator requires two distinct Lean files".into());
        }
        let toolchain = root.join("lean-toolchain");
        if toolchain.try_exists().map_err(err)? {
            fs::copy(toolchain, dir.join("lean-toolchain")).map_err(err)?;
        }
        let suffix = &sha(dir.as_os_str().as_encoded_bytes())[..32];
        let c = format!("Challenge{suffix}");
        let sol = format!("Solution{suffix}");
        for (from, to) in [(approved, &c), (solution, &sol)] {
            fs::copy(from, dir.join(format!("{to}.lean"))).map_err(err)?;
        }
        create(
            &dir.join("lakefile.toml"),
            &format!(
                "name = \"specify\"\n[[lean_lib]]\nname = \"{c}\"\n[[lean_lib]]\nname = \"{sol}\"\n"
            ),
        )?;
        create(&dir.join("lake-manifest.json"),&json!({"version":"1.3.0","packagesDir":".lake/packages","packages":[],"name":"specify","lakeDir":".lake","fixedToolchain":false}).to_string())?;
        let mut names = vec![s(&check["property"])];
        if let Some(w) = check["witness"].as_str() {
            names.push(w)
        }
        create(&dir.join("comparator.json"),&json!({"challenge_module":c,"solution_module":sol,"theorem_names":names,"permitted_axioms":["propext","Classical.choice","Quot.sound"]}).to_string())?;
        let mut args = vec!["comparator"];
        if trusted {
            args.push("--inadvisably-no-sandbox")
        }
        let exe = if lake.contains('/') {
            root.join(lake).display().to_string()
        } else {
            lake.into()
        };
        Ok(crate::checks::process(dir, &exe, &args, timeout_ms))
    };
    let result = match go() {
        Ok(r) => r,
        Err(e) => {
            v["status"] = json!("error");
            v["message"] = json!(e);
            return v;
        }
    };
    for k in ["exitCode", "durationMs", "stdout", "stderr"] {
        v[k] = result[k].clone()
    }
    let stderr = s(&result["stderr"]);
    let (status, message) = if result["unavailable"] == true {
        ("unavailable", "Lake Comparator unavailable".into())
    } else if result["timedOut"] == true {
        ("timeout", "Lean comparison timed out".into())
    } else if result["outputLimit"] == true {
        ("error", "Lean comparison exceeded output limit".into())
    } else if result["exitCode"] == 0
        && s(&result["stdout"])
            .lines()
            .any(|l| l == "Your solution is okay!")
    {
        ("holds", String::new())
    } else if !trusted
        && (stderr.contains("needs Linux namespaces")
            || Regex::new("needs .bwrap. to sandbox")
                .unwrap()
                .is_match(stderr))
    {
        ("unavailable","Lake Comparator requires bubblewrap on Linux. See docs/formal.md for trusted local runs.".into())
    } else {
        (
            "error",
            format!(
                "Lean comparison failed: {}",
                stderr
                    .trim()
                    .lines()
                    .last()
                    .unwrap_or("no acceptance from Lake Comparator")
            ),
        )
    };
    v["status"] = json!(status);
    if !message.is_empty() {
        v["message"] = json!(message)
    }
    v
}

use super::*;
use crate::{architecture, common::err};

// Recreate AEL's source and resolver inputs without copying credentials, build
// products, generated KCL, symlinks, or a Git index into the disposable tree.
pub(super) fn snapshot(root: &Path, dest: &Path) -> Result<(), String> {
    for path in files(
        root,
        &[
            ".git",
            ".gen",
            ".specify",
            "node_modules",
            "target",
            "dist",
            ".venv",
            "__pycache__",
            ".lake",
        ],
    )? {
        let rel = path.strip_prefix(root).map_err(err)?;
        if !rel.starts_with(".ael")
            && !architecture::supported(&rel.to_string_lossy())
            && !matches!(
                rel.file_name().and_then(|n| n.to_str()),
                Some(
                    "Cargo.toml"
                        | "go.mod"
                        | "go.work"
                        | "tsconfig.json"
                        | "package.json"
                        | "jsconfig.json"
                        | "pyproject.toml"
                        | "pnpm-workspace.yaml"
                        | ".gitignore"
                        | ".ignore"
                )
            )
        {
            continue;
        }
        let dst = dest.join(rel);
        fs::create_dir_all(dst.parent().unwrap()).map_err(err)?;
        fs::copy(&path, dst).map_err(err)?;
    }
    Ok(())
}

fn inject(source: &str, body: &str, import: &str) -> Result<(String, usize), String> {
    let offset = if source.ends_with(".go") {
        re(r"(?m)^package[ \t]+\w+[^\n]*")
            .find(body)
            .ok_or("Missing Go package clause in AEL control source")?
            .end()
    } else {
        body.len()
    };
    let (before, after) = body.split_at(offset);
    let line = before.bytes().filter(|&b| b == b'\n').count() + 2;
    Ok((format!("{before}\n{import}\n{after}"), line))
}

pub(super) fn verify(root: &Path, bin: &str, ms: u64) -> Result<(), String> {
    let tmp = tempfile::tempdir().map_err(err)?;
    let dir = tmp.path();
    snapshot(root, dir)?;
    let control = read(dir.join(".ael/control.json"))
        .and_then(|t| parse(&t))
        .map_err(
            |_| "Provide .ael/control.json with source and import for a forbidden dependency",
        )?;
    let source = s(&control["source"]);
    let import = s(&control["import"]).trim();
    if import.is_empty()
        || import.contains(['\r', '\n'])
        || !architecture::sources(root)?.iter().any(|f| f == source)
    {
        return Err(".ael/control.json needs a production source and a single-line import".into());
    }
    let path = dir.join(source);
    let (body, line) = inject(source, &read(&path)?, import)?;
    fs::write(&path, body).map_err(err)?;
    let executable = if Path::new(bin).components().count() > 1 {
        root.join(bin)
            .canonicalize()
            .map_err(err)?
            .to_string_lossy()
            .into_owned()
    } else {
        bin.to_owned()
    };
    let result = adapters::ael(dir, &executable, ms);
    if result["status"] == "fails" {
        let report = parse(s(&result["stdout"]))?;
        if arr(&report["diagnostics"]).iter().any(|d| {
            d["severity"] == "error"
                && d["rule"] == "arch/forbidden-dep"
                && d["loc"]["file"] == source
                && d["loc"]["line"] == line
        }) {
            return Ok(());
        }
    }
    Err(format!(
        "AEL negative control expected arch/forbidden-dep at {source}:{line}. {}",
        s(&result["message"])
    ))
}

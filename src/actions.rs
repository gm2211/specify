use regex::Regex;
use serde_json::{Value, json};

use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};
type R<T> = Result<T, String>;
mod comparator;
mod design;
mod evidence;

mod observations;
pub use comparator::compare_lean;
pub(crate) use observations::assess_sample;

#[cfg(test)]
mod tests;

use crate::common::*;
fn read(root: &Path, file: &str) -> R<Vec<u8>> {
    if file.trim().is_empty()
        || file.starts_with('/')
        || file.contains('\\')
        || file.as_bytes().get(1) == Some(&b':')
        || file
            .split('/')
            .any(|part| part == ".." || part.eq_ignore_ascii_case(".git"))
    {
        return Err(format!("Expected a project-relative path: {file}"));
    }
    let base = root.canonicalize().map_err(err)?;
    let p = base
        .join(file)
        .canonicalize()
        .map_err(|e| format!("{file}: {e}"))?;
    if !p.starts_with(base) {
        return Err(format!("Path resolves outside the project: {file}"));
    }
    if !p.is_file() {
        return Err(format!("Invalid evidence input: {file}"));
    }
    fs::read(p).map_err(err)
}
pub fn run(cmd: &str, root: &Path, opts: &Value) -> R<(Value, i32)> {
    match cmd {
        "design" => design::run(root, opts).map(|v| (v, 0)),
        "discover" | "conform" => observations::run(cmd, root, opts),
        "refine" | "mutate" => evidence::run(cmd, root, opts),
        _ => Err(format!("Unknown action: {cmd}")),
    }
}

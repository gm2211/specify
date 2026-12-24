use crate::{checks, spec};
use regex::Regex;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    fs,
    io::{Read, Write},
    path::Path,
};
macro_rules! re {
    ($pattern:literal) => {{
        static R: std::sync::LazyLock<Regex> =
            std::sync::LazyLock::new(|| Regex::new($pattern).unwrap());
        &*R
    }};
}
type Res<T = Value> = Result<T, String>;
fn s(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
fn arr(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn vals(v: &Value) -> Vec<&str> {
    arr(v).iter().map(s).collect()
}
fn push(v: &mut Value, x: impl Into<Value>) {
    v.as_array_mut().unwrap().push(x.into());
}
fn merge(a: &mut Value, b: Value) {
    if let Value::Object(b) = b {
        a.as_object_mut().unwrap().extend(b)
    }
}
fn clean(mut a: Value) -> Value {
    a.as_object_mut().unwrap().retain(|_, v| !v.is_null());
    a
}
fn scan(root: &Path, change: Option<&str>) -> Res {
    if !root.join("openspec/specs").exists() {
        Ok(spec::scan("", ".", ""))
    } else if let Some(c) = change {
        spec::overlay(root, c)
    } else {
        spec::parse(root)
    }
}
fn own<'a>(items: &'a Value, id: &'a Value) -> impl Iterator<Item = &'a Value> {
    arr(items).iter().filter(move |x| x["requirementId"] == *id)
}
fn content(scan: &Value, r: &Value) -> Value {
    let id = &r["requirementId"];
    let select = |field: &str, k: &str| {
        own(&scan[field], id)
            .map(|x| x.get(k).unwrap_or(&x["source"]["text"]).clone())
            .collect::<Vec<_>>()
    };
    json!({"text":r["text"],"bindings":arr(&r["bindings"]),"formal":select("references","check"),"waivers":select("waivers","reason"),"tests":select("verifies","test")})
}
mod assessment;
mod debt;
pub use debt::*;
mod inventory;
mod linters;
pub(crate) use linters::required as required_linters;
pub mod pr_spec;
pub use inventory::*;
mod finding;
pub mod reports;
#[cfg(test)]
mod tests;

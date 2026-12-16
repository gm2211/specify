#[path = "../src/spec.rs"]
mod spec;
use std::{collections::BTreeSet, path::Path};

fn main() -> Result<(), String> {
    let root = Path::new(".");
    let mut tools = BTreeSet::new();
    let mut scans = vec![spec::parse(root)?];
    for name in spec::changes(root) {
        scans.push(spec::overlay(root, &name)?)
    }
    for scan in scans {
        for r in scan["references"].as_array().unwrap() {
            if let Some(t) = r["check"]["tool"].as_str() {
                tools.insert(t.to_owned());
            }
        }
    }
    println!("{}", tools.into_iter().collect::<Vec<_>>().join(","));
    Ok(())
}

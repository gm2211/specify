#[path = "../src/spec.rs"]
mod spec;
use std::path::Path;

fn main() -> Result<(), String> {
    let tools = spec::linked_tools(Path::new("."))?;
    println!("{}", tools.into_keys().collect::<Vec<_>>().join(","));
    Ok(())
}

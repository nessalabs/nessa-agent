#![allow(dead_code)]

use std::path::PathBuf;

pub fn golden_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../verification/agents/golden")
        .join(name)
}

pub fn assert_golden(name: &str, value: &serde_json::Value) {
    let path = golden_path(name);
    let rendered = format!("{}\n", serde_json::to_string_pretty(value).unwrap());
    if std::env::var_os("NESSA_GOLDEN_WRITE").is_some() {
        std::fs::write(&path, &rendered).unwrap();
        return;
    }
    let kept = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    assert!(
        kept == rendered,
        "{} differs from today's behaviour; run with NESSA_GOLDEN_WRITE=1 only when the change is intended\n--- kept\n{kept}\n--- now\n{rendered}",
        path.display()
    );
}

pub fn golden_input(name: &str) -> serde_json::Value {
    let path = golden_path(name);
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    serde_json::from_str(&text).unwrap()
}

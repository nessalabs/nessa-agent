#![allow(dead_code)]

use std::path::PathBuf;

pub fn golden_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../verification/agents/golden")
        .join(name)
}

fn sorted(value: &serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            let mut out = serde_json::Map::new();
            for key in keys {
                out.insert(key.clone(), sorted(&map[key]));
            }
            serde_json::Value::Object(out)
        }
        serde_json::Value::Array(items) => {
            serde_json::Value::Array(items.iter().map(sorted).collect())
        }
        other => other.clone(),
    }
}

fn named_back(value: &serde_json::Value) -> serde_json::Value {
    use nessa_types::agents::vendors::named_back as back;
    match value {
        serde_json::Value::Object(map) => serde_json::Value::Object(
            map.iter()
                .map(|(key, item)| (back(key), named_back(item)))
                .collect(),
        ),
        serde_json::Value::Array(items) => {
            serde_json::Value::Array(items.iter().map(named_back).collect())
        }
        serde_json::Value::String(text) => serde_json::Value::String(back(text)),
        other => other.clone(),
    }
}

fn unhashed(text: &str) -> String {
    text.split('"')
        .map(|part| {
            if part.len() == 64 && part.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                "<hash>"
            } else {
                part
            }
        })
        .collect::<Vec<_>>()
        .join("\"")
}

pub fn assert_golden(name: &str, value: &serde_json::Value) {
    let path = golden_path(name);
    let rendered = format!(
        "{}\n",
        serde_json::to_string_pretty(&sorted(&named_back(value))).unwrap()
    );
    if std::env::var_os("NESSA_GOLDEN_WRITE").is_some() {
        std::fs::write(&path, &rendered).unwrap();
        return;
    }
    let kept = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let (kept, rendered) = if nessa_types::agents::vendors::RENAMED {
        (unhashed(&kept), unhashed(&rendered))
    } else {
        (kept, rendered)
    };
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

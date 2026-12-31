use serde_json::{Map, Value};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn read_json(path: &Path) -> Value {
    println!("cargo:rerun-if-changed={}", path.display());
    let text = fs::read_to_string(path)
        .unwrap_or_else(|err| panic!("failed to read {}: {err}", path.display()));
    serde_json::from_str(&text)
        .unwrap_or_else(|err| panic!("failed to parse {}: {err}", path.display()))
}

fn merge_object(
    target: &mut Map<String, Value>,
    source: &Map<String, Value>,
    section: &str,
    area: &str,
) {
    for (key, value) in source {
        if target.contains_key(key) {
            panic!("duplicate {section} key `{key}` in area `{area}`");
        }
        target.insert(key.clone(), value.clone());
    }
}

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let product_dir = manifest_dir.join("../../protocol/product");
    let meta_path = product_dir.join("meta.json");
    let areas_dir = product_dir.join("areas");
    println!("cargo:rerun-if-changed={}", areas_dir.display());

    let meta = read_json(&meta_path);
    let mut area_names = vec!["shared".to_string()];
    let declared_areas = meta["names"]["areas"]
        .as_object()
        .expect("meta.json names.areas must be an object");
    for area in declared_areas.keys() {
        area_names.push(area.clone());
    }

    let mut defs = Map::new();
    let mut methods = Map::new();
    let mut events = Map::new();
    let mut offered = Vec::new();
    let mut excluded = Vec::new();

    for area in &area_names {
        let dir = areas_dir.join(area);
        let area_schema = read_json(&dir.join("schema.json"));
        let area_defs = area_schema["$defs"]
            .as_object()
            .unwrap_or_else(|| panic!("{area}/schema.json must define $defs object"));
        merge_object(&mut defs, area_defs, "schema.$defs", area);

        let area_manifest = read_json(&dir.join("manifest.json"));
        let area_methods = area_manifest["methods"]
            .as_object()
            .unwrap_or_else(|| panic!("{area}/manifest.json must define methods object"));
        merge_object(&mut methods, area_methods, "manifest.methods", area);

        let area_events = area_manifest["events"]
            .as_object()
            .unwrap_or_else(|| panic!("{area}/manifest.json must define events object"));
        merge_object(&mut events, area_events, "manifest.events", area);

        if area != "shared" {
            let catalog = read_json(&dir.join("surface-catalog.generated.json"));
            for (section, all) in [("methods", &mut offered), ("excluded", &mut excluded)] {
                let listed = catalog[section].as_array().unwrap_or_else(|| {
                    panic!("{area}/surface-catalog.generated.json must list {section}")
                });
                all.extend(listed.iter().cloned());
            }
        }
    }

    let mut schema = meta["schema"]
        .as_object()
        .expect("meta.json schema must be an object")
        .clone();
    schema.insert("$defs".to_string(), Value::Object(defs));

    let mut manifest = meta["manifest"]
        .as_object()
        .expect("meta.json manifest must be an object")
        .clone();
    manifest.insert("methods".to_string(), Value::Object(methods));
    manifest.insert("events".to_string(), Value::Object(events));

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    fs::write(
        out_dir.join("v1.json"),
        serde_json::to_string(&Value::Object(schema)).expect("serialize v1.json"),
    )
    .expect("write v1.json");
    fs::write(
        out_dir.join("manifest.json"),
        serde_json::to_string(&Value::Object(manifest)).expect("serialize manifest.json"),
    )
    .expect("write manifest.json");
    let mut catalog = Map::new();
    catalog.insert("methods".to_string(), Value::Array(offered));
    catalog.insert("excluded".to_string(), Value::Array(excluded));
    fs::write(
        out_dir.join("surface-catalog.json"),
        serde_json::to_string(&Value::Object(catalog)).expect("serialize surface-catalog.json"),
    )
    .expect("write surface-catalog.json");
}

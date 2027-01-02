use serde_json::{Map, Value};

pub const META_JSON: &str = include_str!("../../../protocol/product/meta.json");
pub const SHARED_SCHEMA_JSON: &str =
    include_str!("../../../protocol/product/areas/shared/schema.json");
pub const SHARED_MANIFEST_JSON: &str =
    include_str!("../../../protocol/product/areas/shared/manifest.json");

fn parse_json(label: &str, text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|err| panic!("failed to parse {label}: {err}"))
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

pub fn shared_schema() -> Value {
    assemble_schema(&[])
}

pub fn area_schema(area: &str, area_schema_json: &str) -> Value {
    assemble_schema(&[(area, area_schema_json)])
}

pub fn assemble_schema(areas: &[(&str, &str)]) -> Value {
    let meta = parse_json("protocol/product/meta.json", META_JSON);
    let mut defs = Map::new();
    for (area, schema_json) in [("shared", SHARED_SCHEMA_JSON)]
        .into_iter()
        .chain(areas.iter().copied())
    {
        let area_schema = parse_json(&format!("{area}/schema.json"), schema_json);
        let area_defs = area_schema["$defs"]
            .as_object()
            .unwrap_or_else(|| panic!("{area}/schema.json must define $defs object"));
        merge_object(&mut defs, area_defs, "schema.$defs", area);
    }

    let mut schema = meta["schema"]
        .as_object()
        .expect("meta.json schema must be an object")
        .clone();
    schema.insert("$defs".to_string(), Value::Object(defs));
    Value::Object(schema)
}

pub fn assemble_manifest(areas: &[(&str, &str)]) -> Value {
    let meta = parse_json("protocol/product/meta.json", META_JSON);
    let mut methods = Map::new();
    let mut events = Map::new();
    for (area, manifest_json) in [("shared", SHARED_MANIFEST_JSON)]
        .into_iter()
        .chain(areas.iter().copied())
    {
        let area_manifest = parse_json(&format!("{area}/manifest.json"), manifest_json);
        let area_methods = area_manifest["methods"]
            .as_object()
            .unwrap_or_else(|| panic!("{area}/manifest.json must define methods object"));
        merge_object(&mut methods, area_methods, "manifest.methods", area);

        let area_events = area_manifest["events"]
            .as_object()
            .unwrap_or_else(|| panic!("{area}/manifest.json must define events object"));
        merge_object(&mut events, area_events, "manifest.events", area);
    }

    let mut manifest = meta["manifest"]
        .as_object()
        .expect("meta.json manifest must be an object")
        .clone();
    manifest.insert("methods".to_string(), Value::Object(methods));
    manifest.insert("events".to_string(), Value::Object(events));
    Value::Object(manifest)
}

pub fn assemble_surface_catalog(areas: &[(&str, &str)]) -> Value {
    let mut offered = Vec::new();
    let mut excluded = Vec::new();
    for (area, catalog_json) in areas {
        let catalog = parse_json(
            &format!("{area}/surface-catalog.generated.json"),
            catalog_json,
        );
        for (section, all) in [("methods", &mut offered), ("excluded", &mut excluded)] {
            let listed = catalog[section].as_array().unwrap_or_else(|| {
                panic!("{area}/surface-catalog.generated.json must list {section}")
            });
            all.extend(listed.iter().cloned());
        }
    }

    let mut catalog = Map::new();
    catalog.insert("methods".to_string(), Value::Array(offered));
    catalog.insert("excluded".to_string(), Value::Array(excluded));
    Value::Object(catalog)
}

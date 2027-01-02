use std::{collections::BTreeMap, sync::OnceLock};

use nessa_product_values::limits::PRODUCT_HANDSHAKE_METHOD;
use serde::Deserialize;

#[derive(Deserialize)]
struct Manifest {
    methods: BTreeMap<String, Declared>,
}

#[derive(Deserialize)]
struct Declared {
    grant: Option<String>,
}

fn declared() -> &'static BTreeMap<String, Declared> {
    static MANIFEST: OnceLock<Manifest> = OnceLock::new();
    let read = || {
        let product =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../protocol/product");
        let meta: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(product.join("meta.json")).unwrap())
                .unwrap();
        let owned: Vec<(String, String)> = meta["names"]["areas"]
            .as_object()
            .unwrap()
            .keys()
            .map(|area| {
                let path = product.join("areas").join(area).join("manifest.json");
                (area.clone(), std::fs::read_to_string(path).unwrap())
            })
            .collect();
        let refs: Vec<(&str, &str)> = owned
            .iter()
            .map(|(area, json)| (area.as_str(), json.as_str()))
            .collect();
        let assembled = nessa_product_values::schema::assemble_manifest(&refs);
        serde_json::from_value(assembled).unwrap()
    };
    &MANIFEST.get_or_init(read).methods
}

pub fn ready_methods() -> impl Iterator<Item = &'static str> {
    let names = declared().keys().map(String::as_str);
    names.filter(|name| *name != PRODUCT_HANDSHAKE_METHOD)
}

pub fn action_for_method(method: &str) -> Option<&'static str> {
    declared().get(method)?.grant.as_deref()
}

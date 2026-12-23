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
        serde_json::from_str(include_str!("../../../../protocol/product/manifest.json")).unwrap()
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

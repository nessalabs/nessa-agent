use std::sync::OnceLock;

use serde_json::Value;

const AREA_SCHEMAS: &[(&str, &str)] = &[
    ("people", nessa_contract_people::schema::SCHEMA_JSON),
    ("machines", nessa_contract_machines::schema::SCHEMA_JSON),
    ("sessions", nessa_contract_sessions::schema::SCHEMA_JSON),
    ("work", nessa_contract_work::schema::SCHEMA_JSON),
    ("cloud", nessa_contract_cloud::schema::SCHEMA_JSON),
    ("desk", nessa_contract_desk::schema::SCHEMA_JSON),
    ("services", nessa_contract_services::schema::SCHEMA_JSON),
    ("databases", nessa_contract_databases::schema::SCHEMA_JSON),
    ("apis", nessa_contract_apis::schema::SCHEMA_JSON),
];

const AREA_MANIFESTS: &[(&str, &str)] = &[
    ("people", nessa_contract_people::schema::MANIFEST_JSON),
    ("machines", nessa_contract_machines::schema::MANIFEST_JSON),
    ("sessions", nessa_contract_sessions::schema::MANIFEST_JSON),
    ("work", nessa_contract_work::schema::MANIFEST_JSON),
    ("cloud", nessa_contract_cloud::schema::MANIFEST_JSON),
    ("desk", nessa_contract_desk::schema::MANIFEST_JSON),
    ("services", nessa_contract_services::schema::MANIFEST_JSON),
    ("databases", nessa_contract_databases::schema::MANIFEST_JSON),
    ("apis", nessa_contract_apis::schema::MANIFEST_JSON),
];

const AREA_SURFACE_CATALOGS: &[(&str, &str)] = &[
    (
        "people",
        nessa_contract_people::schema::SURFACE_CATALOG_JSON,
    ),
    (
        "machines",
        nessa_contract_machines::schema::SURFACE_CATALOG_JSON,
    ),
    (
        "sessions",
        nessa_contract_sessions::schema::SURFACE_CATALOG_JSON,
    ),
    ("work", nessa_contract_work::schema::SURFACE_CATALOG_JSON),
    ("cloud", nessa_contract_cloud::schema::SURFACE_CATALOG_JSON),
    ("desk", nessa_contract_desk::schema::SURFACE_CATALOG_JSON),
    (
        "services",
        nessa_contract_services::schema::SURFACE_CATALOG_JSON,
    ),
    (
        "databases",
        nessa_contract_databases::schema::SURFACE_CATALOG_JSON,
    ),
    ("apis", nessa_contract_apis::schema::SURFACE_CATALOG_JSON),
];

pub fn v1() -> &'static Value {
    static V1: OnceLock<Value> = OnceLock::new();
    V1.get_or_init(|| nessa_product_values::schema::assemble_schema(AREA_SCHEMAS))
}

pub fn manifest() -> &'static Value {
    static MANIFEST: OnceLock<Value> = OnceLock::new();
    MANIFEST.get_or_init(|| nessa_product_values::schema::assemble_manifest(AREA_MANIFESTS))
}

pub fn surface_catalog() -> &'static Value {
    static SURFACE_CATALOG: OnceLock<Value> = OnceLock::new();
    SURFACE_CATALOG.get_or_init(|| {
        nessa_product_values::schema::assemble_surface_catalog(AREA_SURFACE_CATALOGS)
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use serde_json::Value;

    use super::{
        manifest, surface_catalog, v1, AREA_MANIFESTS, AREA_SCHEMAS, AREA_SURFACE_CATALOGS,
    };

    #[test]
    fn registered_areas_match_meta_json() {
        let meta: Value =
            serde_json::from_str(nessa_product_values::schema::META_JSON).expect("meta.json");
        let expected: BTreeSet<&str> = meta["names"]["areas"]
            .as_object()
            .expect("meta.json names.areas")
            .keys()
            .map(String::as_str)
            .collect();

        for (label, list) in [
            ("AREA_SCHEMAS", AREA_SCHEMAS),
            ("AREA_MANIFESTS", AREA_MANIFESTS),
            ("AREA_SURFACE_CATALOGS", AREA_SURFACE_CATALOGS),
        ] {
            let actual: BTreeSet<&str> = list.iter().map(|(area, _)| *area).collect();
            assert_eq!(actual, expected, "{label} areas must match meta.json");
            assert_eq!(
                list.len(),
                expected.len(),
                "{label} must have no duplicates"
            );
        }
    }

    #[test]
    fn assembled_views_build_cleanly() {
        assert!(v1()["$defs"].is_object());
        assert!(manifest()["methods"].is_object());
        assert!(manifest()["events"].is_object());
        assert!(surface_catalog()["methods"].is_array());
        assert!(surface_catalog()["excluded"].is_array());
    }
}

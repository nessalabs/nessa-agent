#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod events;
pub mod limits;
pub mod methods;
pub mod schema {
    pub const SCHEMA_JSON: &str =
        include_str!("../../../protocol/product/areas/machines/schema.json");
    pub const MANIFEST_JSON: &str =
        include_str!("../../../protocol/product/areas/machines/manifest.json");
    pub const SURFACE_CATALOG_JSON: &str =
        include_str!("../../../protocol/product/areas/machines/surface-catalog.generated.json");
}
pub mod shapes;

pub const THREAD_MACHINE: &str = "NESSA_THREAD_MACHINE";

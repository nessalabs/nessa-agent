#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod events;
pub mod methods;
pub mod schema {
    pub const SCHEMA_JSON: &str = include_str!("../../../protocol/product/areas/apis/schema.json");
    pub const MANIFEST_JSON: &str =
        include_str!("../../../protocol/product/areas/apis/manifest.json");
    pub const SURFACE_CATALOG_JSON: &str =
        include_str!("../../../protocol/product/areas/apis/surface-catalog.generated.json");
}
pub mod shapes;

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod events;
pub mod limits;
pub mod methods;
pub mod schema {
    pub const SCHEMA_JSON: &str = include_str!("../../../protocol/product/areas/desk/schema.json");
    pub const MANIFEST_JSON: &str =
        include_str!("../../../protocol/product/areas/desk/manifest.json");
    pub const SURFACE_CATALOG_JSON: &str =
        include_str!("../../../protocol/product/areas/desk/surface-catalog.generated.json");
}
pub mod shapes;

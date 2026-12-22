//! Gateway integration of the reusable vault, including explicit legacy imports.
//! `product/vault` coordinates authenticated commands through application ports;
pub mod application;
pub mod infrastructure;

#[cfg(test)]
#[path = "../../tests/vault/migration.rs"]
mod migration_tests;

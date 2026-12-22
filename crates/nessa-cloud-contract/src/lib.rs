#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

#[allow(clippy::large_enum_variant)]
#[path = "../generated/types.rs"]
mod types;

pub use types::*;

pub const VECTORS: &str = include_str!("../generated/vectors.json");

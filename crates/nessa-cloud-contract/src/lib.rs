#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

#[allow(clippy::large_enum_variant)]
#[path = "../generated/types.rs"]
mod types;

mod limits;
mod parcels;

pub use limits::ReachedLimit;
pub use parcels::{MOST_PARCEL_PARTS, MOST_PARCEL_PART_BYTES};
pub use types::*;

pub const VECTORS: &str = include_str!("../generated/vectors.json");

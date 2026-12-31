//! What a gateway method is, and how one is refused.
//!
//! ```text
//! generated contract ──implements──▶ Method, ErrorCode
//! gateway, clients   ──read────────▶ Method, ErrorCode, SharedRefusal, Applied, ProductLane
//! ```
//!
//! Admission rule: no IO, no runtime and none of our own crates. One area's
//! params, answers and errors belong to that area's contract.
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
#![deny(missing_docs)]

mod applied;
mod bounds;
mod error_code;
#[allow(missing_docs)]
pub mod events;
mod generated;
#[allow(missing_docs)]
pub mod limits;
mod method;
mod no_params;
mod present;
#[allow(missing_docs)]
pub mod schema {
    pub const V1_JSON: &str = include_str!(concat!(env!("OUT_DIR"), "/v1.json"));
    pub const MANIFEST_JSON: &str = include_str!(concat!(env!("OUT_DIR"), "/manifest.json"));
    pub const SURFACE_CATALOG_JSON: &str =
        include_str!(concat!(env!("OUT_DIR"), "/surface-catalog.json"));
}
#[allow(missing_docs)]
pub mod shapes;
mod time_limit;
mod unlisted_code;

pub use applied::Applied;
pub use bounds::{
    json_bytes, message_fits, MAX_CURSOR_BYTES, MAX_REQUEST_ID_BYTES, MAX_WIRE_INTEGER,
};
pub use error_code::{ErrorCode, ReadBack, Reason, WithDetails};
pub use generated::{ProductLane, SharedRefusal, ORDINARY_TIME_LIMIT, TRAVEL_TIME};
pub use method::Method;
pub use no_params::NoParams;
pub use present::present;
pub use time_limit::TimeLimit;
pub use unlisted_code::UnlistedCode;

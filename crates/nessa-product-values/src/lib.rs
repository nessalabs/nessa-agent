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
mod error_code;
mod generated;
mod method;
mod no_params;
mod time_limit;

pub use applied::Applied;
pub use error_code::{ErrorCode, ReadBack, Reason, WithDetails};
pub use generated::{ProductLane, SharedRefusal, ORDINARY_TIME_LIMIT, TRAVEL_TIME};
pub use method::Method;
pub use no_params::NoParams;
pub use time_limit::TimeLimit;

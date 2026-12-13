//! Normalized hosts and the patterns and sets built out of them.
//!
//! ```text
//! EndpointHost ◀──parse── text of one host
//!      │
//!      └── HostPattern (optional port, optional leading wildcard)
//!               │
//!               └── PatternSet ── coverage shrink
//! ```
//!
//! JSON for a browser policy lives in `nessa-browser-policy`, not here.

mod error;
mod host;
mod pattern;

pub use error::PatternError;
pub use host::{EndpointHost, MAX_DNS_BYTES, MAX_HOST_INPUT_BYTES, MAX_LABEL_BYTES};
pub use pattern::{HostPattern, HostShape, PatternSet, SetError, WildcardScope, MAX_PATTERNS};

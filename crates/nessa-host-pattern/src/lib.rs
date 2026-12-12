//! Host patterns for an allowlist.
//!
//! Browser policy matches through this crate. Sandbox egress can call it
//! later without taking a proxy or a certificate type with it. The crate
//! does not decide who may install a list, and it does not open a socket.
//!
//! ```text
//! text ──parse──▶ HostPattern ──matches / covers──▶ yes or no
//!                    │
//!                    └── PatternSet ──is_shrink_of──▶ a previous pattern
//!                         is no longer covered
//! ```
//!
//! `parse` accepts or rejects text. `matches` asks whether one host and port
//! fit one pattern. `covers` asks whether every host and port of one pattern
//! fits another. A set shrinks when a pattern it held is no longer covered.
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
#![deny(missing_docs)]

pub mod domain;

pub use domain::{
    EndpointHost, HostPattern, HostShape, PatternError, PatternSet, SetError, WildcardScope,
    MAX_DNS_BYTES, MAX_HOST_INPUT_BYTES, MAX_LABEL_BYTES, MAX_PATTERNS,
};

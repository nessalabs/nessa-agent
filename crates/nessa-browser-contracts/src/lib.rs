//! Seams the in-app browser phases share.
//!
//! The phases compile against these traits and test against the in-memory
//! fakes. Nothing here opens a webview, matches a host pattern, or decides
//! who may use the browser.
//!
//! ```text
//! adapter ──WryHooks──────────────▶ close / auth / frame / isolated eval
//! host    ──BrowserHostLifecycle──▶ residency, document token, applied revision
//! bridge  ──BrowserBridgeHost─────▶ reads and effects, settled by request id
//! policy  ──BrowserPolicyProvider─▶ snapshot, generation, allows(concrete host)
//! person  ──everyday stores───────▶ history, downloads, site answers, search
//! ```
//!
//! An arrow is a call the phase makes. The trait does not reach back into
//! that phase's store. `settle` is the one encoding of an effect outcome.
// Outside tests, time is read only through nessa_timer::clock and a process is
// started only by a process adapter (clippy.toml; CODING_STANDARDS.md gate 9).
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
#![deny(missing_docs)]

pub mod bridge;
pub mod caps;
pub mod everyday;
pub mod hooks;
pub mod identity;
pub mod lifecycle;
pub mod page;
pub mod policy;

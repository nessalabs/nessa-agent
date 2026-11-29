//! Publishes the gateway's actual bound loopback endpoint and verifies it again
//! at local client process boundaries.
//!
//! The file is discovery evidence. A reader returns its address only when the
//! same process and optional managed-runtime identity answer on unauthenticated
//! health. That correlation rejects stale and mismatched listeners; it is not
//! cryptographic authentication, which remains the session handshake's job.
//!
//! ```text
//! bound listener ──publish──▶ private JSON file
//!                                  │
//! local client ◀──correlate── file + GET /health
//! ```
//! Arrows show publication and verified discovery across process boundaries.
// Outside tests, time is read only through nessa_timer::clock and a process is
// started only by a process adapter (clippy.toml; CODING_STANDARDS.md gate 9).
#![cfg_attr(not(test), warn(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod application;
pub mod domain;
pub mod infrastructure;

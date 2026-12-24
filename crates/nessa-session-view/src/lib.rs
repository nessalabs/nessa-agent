//! The conversation read model: what a conversation is, as the gateway
//! answers it and a device reads it back.
//!
//! ```text
//! view --> domain
//! catalogue_payload --> catalogue_metadata --> domain
//! read_scope --> domain (catalogue identity)
//! ```
//! Arrows are compile-time dependencies.
//!
//! Admission, ownership, deletion and the receiver binding stay with the
//! gateway's conversation context; nothing here grants a read.
// Outside tests, time is read only through nessa_timer::clock and a process is
// started only by a process adapter (clippy.toml; CODING_STANDARDS.md gate 9).
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
pub mod catalogue_metadata;
pub mod catalogue_payload;
pub mod domain;
pub mod fence_capture;
pub mod nudge;
pub mod plan;
pub mod read_scope;
pub mod view;

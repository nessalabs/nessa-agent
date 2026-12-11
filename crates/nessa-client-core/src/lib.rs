//! Device-side enrollment, local product sessions, retained sync and phone send outbox, independent
//! of the gateway runtime.
//! `pairing` owns native enrollment; `retained` reads an owner's or granted
//! peer's records, projects saved evidence and composes enrollment with purging;
//! `outbox` keeps one typed phone send until its outcome is known;
//! `nessa_cloud` signs the phone in to Nessa Cloud and lists the gateways its
//! account device directory names;
//! `composition` owns the example API.
//! Retained sync/cache/reset implementations and their typed causes stay internal.
//! The `cli` feature (on by default) carries the example's command line and
//! its presentation; a gateway linking this crate as a peer's client builds
//! without it, so argument parsing never reaches the gateway, while the sync
//! core `retained` calls is built either way.
// Outside tests, time is read only through nessa_timer::clock and a process is
// started only by a process adapter (clippy.toml; CODING_STANDARDS.md gate 9).
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
#![deny(missing_docs)]
#[cfg(feature = "cli")]
pub mod composition;
pub mod hosted;
mod hosted_link;
pub mod nessa_cloud;
pub mod outbox;
pub mod pairing;
pub mod product;
mod protected;
mod read_only_sync;
pub mod retained;
pub mod tunnel;
#[cfg(feature = "cli")]
pub use composition::error::CommandError;

pub mod local_product;

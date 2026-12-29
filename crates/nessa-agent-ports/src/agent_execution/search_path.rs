//! The `PATH` a host starts its own programs with.
#![deny(missing_docs)]

use std::ffi::OsString;

/// The `PATH` for a program started with none of its own.
///
/// A host may still be finding it out when the first program starts, so it is
/// asked for as each one does and the start waits for the answer.
#[async_trait::async_trait]
pub trait LaunchSearchPath: Send + Sync {
    /// The `PATH`, once it is known, or `None` when there is none to give.
    /// Always answers, and with the same value each time.
    async fn search_path(&self) -> Option<OsString>;
}

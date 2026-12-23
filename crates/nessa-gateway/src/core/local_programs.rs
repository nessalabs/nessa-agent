//! Starting a program on this machine and holding its process tree: what the
//! gateway asks for, in its own words. Composition supplies who does it.
//!
//! ```text
//! issue provider, team chat ──ProgramStart──▶ LocalPrograms ──▶ HarnessProcess
//!                                                    input, output, cleanup ◀──┘
//! ```

use nessa_sdk::application::agent_execution::{agents::AgentError, providers::HarnessProcess};
use std::{ffi::OsString, path::Path};

#[cfg(any(test, feature = "test-support"))]
pub mod contract_tests;
#[cfg(any(test, feature = "test-support"))]
pub mod stand_in;

/// One program to start: exactly these arguments and variables, and nothing
/// of the gateway's own environment.
#[derive(Clone, Copy, Debug)]
pub struct ProgramStart<'a> {
    pub executable: &'a Path,
    pub arguments: &'a [OsString],
    pub workspace: &'a Path,
    pub environment: &'a [(String, String)],
}

pub trait LocalPrograms: Send + Sync {
    /// Start `program` in a process group of its own.
    ///
    /// # Errors
    /// Why it could not be started; nothing runs then.
    fn start(&self, program: ProgramStart<'_>) -> Result<HarnessProcess, AgentError>;
}

#[cfg(all(test, unix))]
#[path = "../../tests/core/local_programs.rs"]
pub(crate) mod tests;

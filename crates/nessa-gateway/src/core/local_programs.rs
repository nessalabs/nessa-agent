use nessa_sdk::application::agent_execution::{agents::AgentError, providers::HarnessProcess};
use std::{ffi::OsString, path::Path};

#[cfg(any(test, feature = "test-support"))]
pub mod contract_tests;
#[cfg(any(test, feature = "test-support"))]
pub mod stand_in;

#[derive(Clone, Copy)]
pub struct ProgramStart<'a> {
    pub executable: &'a Path,
    pub arguments: &'a [OsString],
    pub workspace: &'a Path,
    pub environment: &'a [(String, String)],
}

pub trait LocalPrograms: Send + Sync {
    fn start(&self, program: ProgramStart<'_>) -> Result<HarnessProcess, AgentError>;
}

#[cfg(all(test, unix))]
#[path = "../../tests/core/local_programs.rs"]
pub(crate) mod tests;

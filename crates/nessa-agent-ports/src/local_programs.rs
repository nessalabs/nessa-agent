//! Starting supervised local programs through a caller-owned port.

use crate::agent_execution::{agents::AgentError, providers::HarnessProcess};
use std::{ffi::OsString, path::Path};

#[cfg(any(test, feature = "test-support"))]
pub mod contract_tests;
#[cfg(any(test, feature = "test-support"))]
pub mod stand_in;

/// Executable, arguments, working directory, and explicit environment for a local program.
#[derive(Clone, Copy)]
pub struct ProgramStart<'a> {
    /// Path to the executable to run.
    pub executable: &'a Path,
    /// Command-line arguments passed to the executable.
    pub arguments: &'a [OsString],
    /// Working directory for the child process.
    pub workspace: &'a Path,
    /// Explicit environment variables passed to the child process.
    pub environment: &'a [(String, String)],
}

/// Port for launching supervised local programs without leaking ambient process state.
pub trait LocalPrograms: Send + Sync {
    /// Starts the requested program and returns handles to its stdio and lifecycle control.
    fn start(&self, program: ProgramStart<'_>) -> Result<HarnessProcess, AgentError>;
}

#[cfg(test)]
mod tests {
    use super::contract_tests::local_programs_contract;
    use super::stand_in::StandInPrograms;
    use std::path::Path;

    #[tokio::test]
    async fn spec_program_006_the_stand_in_keeps_the_contract() {
        let workspace = Path::new("/workspace");
        let programs = StandInPrograms::default().install("/reporter", |program| {
            let mut report = format!("at {}\n", program.workspace.display());
            for argument in program.arguments {
                report.push_str(&format!("argument {}\n", argument.display()));
            }
            for (name, value) in program.environment {
                report.push_str(&format!("variable {name}={value}\n"));
            }
            report.into_bytes()
        });
        local_programs_contract(&programs, Path::new("/reporter"), workspace).await;
    }
}

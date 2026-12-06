// A process adapter: it starts and holds subprocesses for a port its caller
// owns (scripts/workspace-lints.test.mjs lists it).
#![allow(clippy::disallowed_types)]

use std::path::Path;

use nessa_sdk::application::agent_execution::agents::AgentError;
use nessa_sdk::application::agent_execution::providers::HarnessProcess;
use nessa_sdk::infrastructure::harness_process::SupervisedHarness;

pub(super) fn start(
    executable: &Path,
    arguments: &[std::ffi::OsString],
    workspace: &Path,
    environment: Vec<(String, String)>,
) -> Result<HarnessProcess, AgentError> {
    let mut command = tokio::process::Command::new(executable);
    command
        .args(arguments)
        .current_dir(workspace)
        .env_clear()
        .envs(environment);
    SupervisedHarness::start(command)
}

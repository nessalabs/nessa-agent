#![cfg(unix)]

use nessa_acp::harness_process::SupervisedHarness;
use nessa_agent_ports::agent_execution::{agents::AgentError, providers::HarnessProcess};
use nessa_agent_ports::local_programs::{
    contract_tests::{local_programs_contract, REPORTER},
    LocalPrograms, ProgramStart,
};
use std::sync::Arc;

struct Supervised;

impl LocalPrograms for Supervised {
    fn start(&self, program: ProgramStart<'_>) -> Result<HarnessProcess, AgentError> {
        SupervisedHarness::start_program(
            program.executable,
            program.arguments,
            program.workspace,
            program.environment,
        )
    }
}

pub(crate) fn supervised() -> Arc<dyn LocalPrograms> {
    Arc::new(Supervised)
}

#[tokio::test]
async fn spec_program_006_supervised_programs_keep_the_contract() {
    use std::os::unix::fs::PermissionsExt;
    let folder = tempfile::tempdir().unwrap();
    let workspace = folder.path().canonicalize().unwrap();
    let reporter = workspace.join("reporter");
    std::fs::write(&reporter, REPORTER).unwrap();
    std::fs::set_permissions(&reporter, std::fs::Permissions::from_mode(0o700)).unwrap();
    local_programs_contract(supervised().as_ref(), &reporter, &workspace).await;
}

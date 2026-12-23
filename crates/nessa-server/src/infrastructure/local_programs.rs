use nessa_gateway::core::local_programs::{LocalPrograms, ProgramStart};
use nessa_sdk::application::agent_execution::{agents::AgentError, providers::HarnessProcess};
use nessa_sdk::infrastructure::harness_process::SupervisedHarness;

pub(crate) struct SupervisedPrograms;

impl LocalPrograms for SupervisedPrograms {
    fn start(&self, program: ProgramStart<'_>) -> Result<HarnessProcess, AgentError> {
        SupervisedHarness::start_program(
            program.executable,
            program.arguments,
            program.workspace,
            program.environment,
        )
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::SupervisedPrograms;
    use nessa_gateway::core::local_programs::contract_tests::{local_programs_contract, REPORTER};
    use std::os::unix::fs::PermissionsExt;

    #[tokio::test]
    async fn spec_program_006_supervised_programs_keep_the_contract() {
        let folder = tempfile::tempdir().unwrap();
        let workspace = folder.path().canonicalize().unwrap();
        let reporter = workspace.join("reporter");
        std::fs::write(&reporter, REPORTER).unwrap();
        std::fs::set_permissions(&reporter, std::fs::Permissions::from_mode(0o700)).unwrap();
        local_programs_contract(&SupervisedPrograms, &reporter, &workspace).await;
    }
}

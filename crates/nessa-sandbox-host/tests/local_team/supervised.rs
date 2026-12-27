use nessa_acp::harness_process::SupervisedHarness;
use nessa_agent_ports::agent_execution::{agents::AgentError, providers::HarnessProcess};
use nessa_agent_ports::local_programs::{LocalPrograms, ProgramStart};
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

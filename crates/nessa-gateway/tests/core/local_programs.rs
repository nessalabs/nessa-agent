use super::contract_tests::local_programs_contract;
use super::stand_in::StandInPrograms;
use super::*;
use nessa_sdk::infrastructure::harness_process::SupervisedHarness;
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
async fn spec_program_006_the_stand_in_keeps_the_contract() {
    let workspace = tempfile::tempdir().unwrap();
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
    local_programs_contract(&programs, Path::new("/reporter"), workspace.path()).await;
}

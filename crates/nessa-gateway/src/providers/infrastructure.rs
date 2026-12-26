use super::{Evidence, Host, Unavailable};
use nessa_agent_ports::local_programs::{LocalPrograms, ProgramStart};
use nessa_agent_ports::agent_execution::providers::HarnessProcess;
use nessa_local_storage::{create_directory, sync_directory, PrivateTempFile};
use std::{path::PathBuf, sync::Arc};
use uuid::Uuid;

pub(super) struct Local {
    pub(super) executable: PathBuf,
    pub(super) audit: PathBuf,
    pub(super) programs: Arc<dyn LocalPrograms>,
}

impl Host for Local {
    fn executable(&self) -> &std::path::Path {
        &self.executable
    }

    fn start(&self) -> Result<HarnessProcess, Unavailable> {
        let directory = self.executable.parent().ok_or(Unavailable)?;
        self.programs
            .start(ProgramStart {
                executable: &self.executable,
                arguments: &[],
                workspace: directory,
                environment: &[],
            })
            .map_err(|_| Unavailable)
    }

    fn pending(&self, token: &str) -> Result<bool, Unavailable> {
        self.audit
            .join(format!("close-{token}.json"))
            .try_exists()
            .map_err(|_| Unavailable)
    }

    fn record(&self, evidence: Evidence) -> Result<(), Unavailable> {
        create_directory(&self.audit).map_err(|_| Unavailable)?;
        let mut file = PrivateTempFile::new_in(&self.audit).map_err(|_| Unavailable)?;
        serde_json::to_writer(file.as_file_mut(), &evidence).map_err(|_| Unavailable)?;
        file.as_file().sync_all().map_err(|_| Unavailable)?;
        let name = match &evidence.phase {
            super::Phase::Close(super::ClosePhase::Pending(token)) => format!("close-{token}.json"),
            _ => format!("{}.json", Uuid::new_v4()),
        };
        file.publish(&self.audit.join(name))
            .map_err(|_| Unavailable)?;
        sync_directory(&self.audit).map_err(|_| Unavailable)
    }
}

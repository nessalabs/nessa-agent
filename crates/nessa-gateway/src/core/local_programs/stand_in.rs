use super::{LocalPrograms, ProgramStart};
use nessa_sdk::application::agent_execution::{
    agents::AgentError,
    providers::{CloseOutcome, HarnessCleanupFuture, HarnessControl, HarnessProcess},
};
use std::{collections::HashMap, path::PathBuf, sync::Arc, time::Duration};

type Output = Arc<dyn Fn(ProgramStart<'_>) -> Vec<u8> + Send + Sync>;

/// Programs that run nowhere: each prints what its function returns and ends.
#[derive(Clone, Default)]
pub struct StandInPrograms {
    installed: HashMap<PathBuf, Output>,
}

impl StandInPrograms {
    #[must_use]
    pub fn install(
        mut self,
        executable: impl Into<PathBuf>,
        output: impl Fn(ProgramStart<'_>) -> Vec<u8> + Send + Sync + 'static,
    ) -> Self {
        self.installed.insert(executable.into(), Arc::new(output));
        self
    }
}

impl LocalPrograms for StandInPrograms {
    fn start(&self, program: ProgramStart<'_>) -> Result<HarnessProcess, AgentError> {
        let output = self
            .installed
            .get(program.executable)
            .ok_or_else(|| AgentError::Transport("no such program".into()))?;
        Ok(HarnessProcess {
            input: Box::new(tokio::io::sink()),
            output: Box::new(std::io::Cursor::new(output(program))),
            control: Box::new(Ended),
        })
    }
}

struct Ended;

impl HarnessControl for Ended {
    fn cleanup(&mut self, _grace: Duration, _kill_timeout: Duration) -> HarnessCleanupFuture<'_> {
        Box::pin(async { Ok(CloseOutcome { forced: false }) })
    }
}

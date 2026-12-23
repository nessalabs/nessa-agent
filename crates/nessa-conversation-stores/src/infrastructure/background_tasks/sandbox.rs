use crate::application::{
    background_tasks::{BackgroundRun, BackgroundRunner, BackgroundTarget, BackgroundTaskError},
    OrgSandboxes,
};
use crate::domain::{BackgroundCommand, TaskOutcome, TaskStop};
use std::sync::Arc;
use tokio::sync::watch;

pub struct RoutedBackgroundTasks {
    local: Arc<dyn BackgroundRunner>,
    sandboxes: Arc<dyn OrgSandboxes>,
}

impl RoutedBackgroundTasks {
    pub fn new(local: Arc<dyn BackgroundRunner>, sandboxes: Arc<dyn OrgSandboxes>) -> Self {
        Self { local, sandboxes }
    }
}

impl BackgroundRunner for RoutedBackgroundTasks {
    fn run(
        &self,
        command: BackgroundCommand,
        target: BackgroundTarget,
        stop: watch::Receiver<Option<TaskStop>>,
    ) -> BackgroundRun<'_, TaskOutcome> {
        match target {
            BackgroundTarget::Sandbox(conversation) => {
                self.sandboxes.task(conversation, command, stop)
            }
            local @ BackgroundTarget::Local(_) => self.local.run(command, local, stop),
        }
    }

    fn shutdown(&self) -> BackgroundRun<'_, Result<(), BackgroundTaskError>> {
        self.local.shutdown()
    }
}

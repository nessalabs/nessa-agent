use nessa_github_access::{Tasks, Work};
use tokio::task::AbortHandle;

pub struct RunTasks;

impl Tasks for RunTasks {
    fn spawn(&self, work: Work) -> AbortHandle {
        nessa_telemetry::spawn(work).abort_handle()
    }
}

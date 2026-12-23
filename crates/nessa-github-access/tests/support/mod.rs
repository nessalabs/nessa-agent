pub struct RunTasks;

impl nessa_github_access::Tasks for RunTasks {
    fn spawn(&self, work: nessa_github_access::Work) -> tokio::task::AbortHandle {
        nessa_telemetry::spawn(work).abort_handle()
    }
}

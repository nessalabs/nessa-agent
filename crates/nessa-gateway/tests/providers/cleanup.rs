use super::*;
use nessa_sdk::application::agent_execution::{
    agents::AgentError, providers::HarnessCleanupFuture,
};
use std::sync::atomic::{AtomicBool, Ordering};

struct FirstUncertain(Arc<dyn Host>, AtomicBool);
struct Retry(Box<dyn HarnessControl>, bool);

impl HarnessControl for Retry {
    fn cleanup(&mut self, grace: Duration, kill_timeout: Duration) -> HarnessCleanupFuture<'_> {
        if std::mem::take(&mut self.1) {
            return Box::pin(async { Err(AgentError::CleanupUncertain) });
        }
        Box::pin(async move {
            let mut outcome = self.0.cleanup(grace, kill_timeout).await?;
            outcome.forced = true;
            Ok(outcome)
        })
    }
}

impl Host for FirstUncertain {
    fn start(&self) -> Result<HarnessProcess, Unavailable> {
        let mut process = self.0.start()?;
        process.control = Box::new(Retry(process.control, self.1.swap(false, Ordering::SeqCst)));
        Ok(process)
    }

    fn record(&self, evidence: Evidence) -> Result<(), Unavailable> {
        self.0.record(evidence)
    }
}

impl Probe {
    pub(crate) fn first_cleanup_uncertain(mut self) -> Self {
        self.host = Arc::new(FirstUncertain(self.host, AtomicBool::new(true)));
        self
    }
}

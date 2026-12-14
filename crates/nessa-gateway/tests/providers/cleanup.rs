use super::*;
use nessa_sdk::application::agent_execution::{
    agents::AgentError, providers::HarnessCleanupFuture,
};
use std::sync::atomic::{AtomicUsize, Ordering};

struct FirstUncertain(Arc<dyn Host>, usize, Arc<AtomicUsize>);
struct Retry(Box<dyn HarnessControl>, usize, Arc<AtomicUsize>);

impl HarnessControl for Retry {
    fn cleanup(&mut self, grace: Duration, kill_timeout: Duration) -> HarnessCleanupFuture<'_> {
        if self.2.fetch_add(1, Ordering::SeqCst) < self.1 {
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
        process.control = Box::new(Retry(process.control, self.1, self.2.clone()));
        Ok(process)
    }

    fn record(&self, evidence: Evidence) -> Result<(), Unavailable> {
        self.0.record(evidence)
    }
}

impl Probe {
    pub(crate) fn uncertain_cleanups(mut self, count: usize) -> (Self, Arc<AtomicUsize>) {
        let calls = Arc::new(AtomicUsize::new(0));
        self.host = Arc::new(FirstUncertain(self.host, count, calls.clone()));
        (self, calls)
    }
}

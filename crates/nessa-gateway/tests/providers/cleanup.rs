use super::*;
use nessa_sdk::application::agent_execution::{
    agents::AgentError, providers::HarnessCleanupFuture,
};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Once,
};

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
    fn executable(&self) -> &std::path::Path {
        self.0.executable()
    }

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

struct Observed {
    host: Arc<dyn Host>,
    after_intent: Box<dyn Fn() + Send + Sync>,
    first: Once,
    launches: Arc<AtomicUsize>,
}

impl Host for Observed {
    fn executable(&self) -> &std::path::Path {
        self.host.executable()
    }

    fn start(&self) -> Result<HarnessProcess, Unavailable> {
        self.launches.fetch_add(1, Ordering::SeqCst);
        self.host.start()
    }

    fn record(&self, evidence: Evidence) -> Result<(), Unavailable> {
        let intent = matches!(
            evidence.phase,
            Phase::Started | Phase::Close(super::ClosePhase::Started)
        );
        self.host.record(evidence)?;
        if intent {
            self.first.call_once(|| (self.after_intent)());
        }
        Ok(())
    }
}

impl Probe {
    pub(crate) fn observe_first_intent(
        mut self,
        after_intent: impl Fn() + Send + Sync + 'static,
    ) -> (Self, Arc<AtomicUsize>) {
        let launches = Arc::new(AtomicUsize::new(0));
        self.host = Arc::new(Observed {
            host: self.host,
            after_intent: Box::new(after_intent),
            first: Once::new(),
            launches: launches.clone(),
        });
        (self, launches)
    }
}

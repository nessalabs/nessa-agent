use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_agent_engine::agent_execution::sessions::{
    MessageCommitClock, SessionManager, SessionStorage, StorageError,
};
use nessa_agent_ports::host_context::{CarriedContext, HostContext};
use nessa_telemetry::Held;
use std::sync::Arc;

pub(super) async fn open_session(
    id: SessionId,
    storage: Arc<dyn SessionStorage>,
    clock: Arc<dyn MessageCommitClock>,
) -> Result<SessionManager, StorageError> {
    let manager = SessionManager::open(Some(id), storage, clock).await?;
    Ok(manager.with_host_context(Arc::new(CallersRun)))
}

struct CallersRun;

impl HostContext for CallersRun {
    fn current(&self) -> Arc<dyn CarriedContext> {
        Arc::new(OfOneCaller(Held::now()))
    }
}

struct OfOneCaller(Held);

impl CarriedContext for OfOneCaller {
    fn enter(&self, step: &mut dyn FnMut()) {
        self.0.within(step);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_agent_ports::host_context::carried;
    use nessa_telemetry::{background, Run};

    #[tokio::test]
    async fn spec_devrun_002_work_an_agent_starts_keeps_the_run_or_the_name_of_who_asked() {
        let start = || {
            let run = carried(CallersRun.current(), async { Run::here() });
            async { tokio::spawn(run).await.unwrap() }
        };
        let asked = Run::of_work("asked");
        let told = asked.carry(async { start().await }).await;
        assert_eq!(told.id(), asked.id());
        let told = background("warm_up", async { start().await }).await;
        assert_eq!(told.started_by().name(), "warm_up");
    }
}

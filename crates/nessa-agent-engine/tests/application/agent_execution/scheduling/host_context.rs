//! What a host attached to a caller goes along with the work done for that caller only.
use super::*;
use nessa_agent_engine::host_context::{CarriedContext, HostContext};

tokio::task_local! {
    static CALLER: &'static str;
}

fn caller() -> Option<&'static str> {
    CALLER.try_with(|caller| *caller).ok()
}

struct NamedCallers;
struct NamedCaller(Option<&'static str>);
impl HostContext for NamedCallers {
    fn current(&self) -> Arc<dyn CarriedContext> {
        Arc::new(NamedCaller(caller()))
    }
}
impl CarriedContext for NamedCaller {
    fn enter(&self, step: &mut dyn FnMut()) {
        match self.0 {
            Some(caller) => CALLER.sync_scope(caller, step),
            None => step(),
        }
    }
}

#[derive(Default)]
struct ToldTo(Mutex<Vec<(&'static str, Option<&'static str>)>>);
impl ExecutionAudit for ToldTo {
    fn record(&self, record: ExecutionAuditRecord) -> AgentFuture<'_, ()> {
        let name = match record {
            ExecutionAuditRecord::Attachment(_) => "attachment",
            ExecutionAuditRecord::QueueAdmitted(_) => "admitted",
            ExecutionAuditRecord::QueueReordered(_) => "reordered",
            ExecutionAuditRecord::QueueSettled(_) => "settled",
            _ => "other",
        };
        Box::pin(async move {
            tokio::task::yield_now().await;
            self.0.lock().unwrap().push((name, caller()));
            Ok(())
        })
    }
}
impl ToldTo {
    fn take(&self) -> Vec<(&'static str, Option<&'static str>)> {
        std::mem::take(&mut self.0.lock().unwrap())
    }
}

async fn agent_of(
    provider: &Arc<GatedProvider>,
    host: Option<Arc<dyn HostContext>>,
) -> (Agent, Arc<ToldTo>) {
    let audit = Arc::new(ToldTo::default());
    let manager = provider.storage.manager().await;
    let manager = match host {
        Some(host) => manager.with_host_context(host),
        None => manager,
    };
    let agent = Agent::prepare(
        Arc::new(GatedFactory(provider.clone())),
        manager,
        audit.clone(),
    )
    .await
    .unwrap();
    (agent, audit)
}

async fn attach(agent: &Agent) {
    let authorization = agent
        .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
        .unwrap();
    let attached = agent.start_attachment(authorization).unwrap();
    within(attached.wait()).await.unwrap();
}

async fn enqueue(agent: &Agent, id: &str) -> QueueAdmission {
    agent
        .enqueue(request(id), Submitter::owner(actor()))
        .await
        .unwrap()
}

#[tokio::test]
async fn work_for_a_caller_keeps_what_the_host_attached_to_that_caller() {
    let (provider, mut calls) = gated(Ok(SteeringOutcome::Injected));
    let (agent, told) = agent_of(&provider, Some(Arc::new(NamedCallers))).await;

    CALLER.scope("starter", attach(&agent)).await;
    let starting = told.take();
    assert!(starting.len() >= 2);
    assert!(starting
        .iter()
        .all(|told| *told == ("attachment", Some("starter"))));

    let first = CALLER.scope("sender", enqueue(&agent, "first")).await;
    let running = started(&mut calls, "first").await;
    let second = CALLER
        .scope("other sender", enqueue(&agent, "second"))
        .await;
    let third = CALLER.scope("other sender", enqueue(&agent, "third")).await;
    let order = ["third", "second"].map(|id| ExecutionId::new(id).unwrap());
    CALLER
        .scope("sorter", agent.reorder_queued(order.to_vec(), actor()))
        .await
        .unwrap();
    let mut queued = told.take();
    queued.retain(|(name, _)| ["admitted", "reordered"].contains(name));
    assert_eq!(
        queued,
        [
            ("admitted", Some("sender")),
            ("admitted", Some("other sender")),
            ("admitted", Some("other sender")),
            ("reordered", Some("sorter")),
        ]
    );

    complete(running);
    within(first.wait()).await.unwrap();
    for (id, receipt) in [("third", third), ("second", second)] {
        complete(started(&mut calls, id).await);
        within(receipt.wait()).await.unwrap();
    }
    let turns = told.take();
    assert!(turns.iter().any(|(name, _)| *name == "settled"));
    assert!(
        turns.iter().all(|(_, caller)| caller.is_none()),
        "the runner serves every sender, so its work belongs to none: {turns:?}"
    );

    CALLER.scope("closer", agent.close(actor())).await.unwrap();
    let closing = told.take();
    assert!(!closing.is_empty());
    assert!(closing.iter().all(|(_, caller)| *caller == Some("closer")));
}

#[tokio::test]
async fn a_host_that_gives_no_context_changes_nothing() {
    let (provider, mut calls) = gated(Ok(SteeringOutcome::Injected));
    let (agent, told) = agent_of(&provider, None).await;
    CALLER.scope("starter", attach(&agent)).await;
    let first = CALLER.scope("sender", enqueue(&agent, "first")).await;
    complete(started(&mut calls, "first").await);
    within(first.wait()).await.unwrap();
    CALLER.scope("closer", agent.close(actor())).await.unwrap();
    assert!(told.take().iter().all(|(_, caller)| caller.is_none()));
}

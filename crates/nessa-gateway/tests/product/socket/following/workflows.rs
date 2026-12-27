use super::*;
use async_trait::async_trait;
use nessa_gateway_follows::contract_tests::{whole_contract, SourceHarness};
use nessa_gateway_work::following::{Workflows, WorkflowsOwner, WorkflowsPicture, WorkflowsView};
use std::sync::atomic::AtomicUsize;
use tokio::sync::watch;

pub(in crate::product) struct StandIn {
    written: watch::Sender<u64>,
    refuses: Mutex<Option<&'static str>>,
}

impl StandIn {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            written: watch::Sender::new(0),
            refuses: Mutex::default(),
        })
    }

    pub fn write(&self) -> u64 {
        self.written.send_modify(|count| *count += 1);
        *self.written.borrow()
    }

    fn refuse(&self, code: Option<&'static str>) {
        *self.refuses.lock().unwrap() = code;
        self.write();
    }
}

#[async_trait]
impl WorkflowsView for StandIn {
    fn changes(&self) -> watch::Receiver<u64> {
        self.written.subscribe()
    }

    async fn shown(
        &self,
        owner: &WorkflowsOwner,
        what: &WorkflowsPicture,
    ) -> Result<Value, &'static str> {
        if let Some(code) = *self.refuses.lock().unwrap() {
            return Err(code);
        }
        let of = format!("{}/{}", owner.organization, owner.person);
        Ok(json!({ "of": of, "what": format!("{what:?}"), "written": *self.written.borrow() }))
    }
}

struct Harness {
    inner: SubscriptionFixture,
    kept: Arc<StandIn>,
    written: AtomicUsize,
}

#[async_trait]
impl SourceHarness for Harness {
    type Source = Workflows;

    async fn follow(&self) -> Workflows {
        let context = self.inner.session.context();
        let owner = WorkflowsOwner {
            organization: context.organization_id().as_str().into(),
            person: context.principal_id().as_str().into(),
        };
        Workflows::new(Some(self.kept.clone()), owner, WorkflowsPicture::List)
    }

    fn caller(&self) -> AuthenticatedSession {
        self.inner.session.clone()
    }

    async fn change(&self) -> String {
        self.written.fetch_add(1, Ordering::SeqCst);
        format!("\"written\":{}", self.kept.write())
    }
}

async fn fixture() -> Harness {
    let mut inner = SubscriptionFixture::new().await;
    let kept = StandIn::new();
    inner.state =
        crate::product::library_door::tests::with_work_follows(inner.state, Some(kept.clone()));
    Harness {
        inner,
        kept,
        written: AtomicUsize::new(0),
    }
}

pub(in crate::product) fn asks() -> [(&'static str, Value, &'static str); 3] {
    [
        ("workflows.followList", json!({}), "List"),
        (
            "workflowRuns.followList",
            json!({ "workflowId": "refunds" }),
            "RunsOf(\"refunds\")",
        ),
        ("workflowRuns.followView", json!({ "runId": "run" }), "Run(\"run\")"),
    ]
}

pub(in crate::product) fn following(id: &str, params: &Value) -> Value {
    let mut params = params.clone();
    params["followId"] = id.into();
    params
}

#[tokio::test]
async fn spec_workflow_027_workflows_keep_what_every_source_promises() {
    whole_contract(&fixture().await).await;
}

#[tokio::test]
async fn spec_workflow_027_told_whole_and_again_when_it_differs() {
    let fixture = fixture().await;
    let context = fixture.inner.session.context();
    let of = format!(
        "{}/{}",
        context.organization_id().as_str(),
        context.principal_id().as_str()
    );
    let mut client = fixture.inner.connect();
    for (method, params, what) in asks() {
        let answered = client.ask(method, following(method, &params)).await;
        assert_eq!(answered["ok"], true, "{answered}");
        let told = client.told(method).await["payload"].clone();
        assert_eq!(told["whole"], true, "{told}");
        assert_eq!(told["change"]["what"], what, "{told}");
        assert_eq!(told["change"]["of"], of, "{told}");
        client.nothing_told(method).await;
        let written = fixture.kept.write();
        let told = client.told(method).await["payload"].clone();
        assert_eq!(told["change"]["written"], written, "{told}");
        client.ask("follows.stop", json!({ "followId": method })).await;
    }
    client.close().await;
}

#[tokio::test]
async fn spec_workflow_027_ends_with_the_reason_or_comes_back() {
    let fixture = fixture().await;
    let mut client = fixture.inner.connect();
    let (method, params, _) = asks()[1].clone();
    client.ask(method, following("runs", &params)).await;
    client.told("runs").await;
    fixture.kept.refuse(Some("unavailable"));
    let ended = client.told("runs").await;
    assert_eq!(ended["event"], "follows.ended", "{ended}");
    assert_eq!(ended["payload"]["again"], true, "{ended}");
    fixture.kept.refuse(None);
    client.ask(method, following("runs", &params)).await;
    client.told("runs").await;
    fixture.kept.refuse(Some("workflow_not_found"));
    assert_eq!(refusal(&client.told("runs").await), "workflow_not_found");
    client.close().await;
}

#[tokio::test]
async fn spec_workflow_027_a_gateway_without_workflows_says_so_for_good() {
    let fixture = SubscriptionFixture::new().await;
    let mut client = fixture.connect();
    for (method, params, _) in asks() {
        client.ask(method, following(method, &params)).await;
        assert_eq!(refusal(&client.told(method).await), "not_supported");
    }
    client.close().await;
}

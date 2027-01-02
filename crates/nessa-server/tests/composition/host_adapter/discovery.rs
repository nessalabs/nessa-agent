use super::{
    discovery, AgentId, Arc, BTreeMap, Capture, FakeRuntimes, HostLaunch, Path, SnapshotId,
};
use nessa_catalog::application::{
    AcceptedOverrideStore, CatalogAudit, CatalogAuditFailed, CatalogAuditRecord, CatalogPorts,
    CatalogReader, CatalogService, EnablementStore, NoLayer,
};
use nessa_catalog::infrastructure::{baseline, CompiledBaseline};
use nessa_gateway_machines::agents::application::{
    AgentProbe, AgentProbeEvidence, UncapturedEnvironment,
};
use nessa_gateway_machines::agents::domain::SignInVersion;
use nessa_sdk::acp::vendors::discovery::{read_model_choices, supported};
use nessa_sdk::models::ModelChoices;
use nessa_types::agents::EnabledLaunch;
use serde_json::json;
use std::time::Duration;
use tokio::sync::{mpsc, oneshot, Semaphore};

struct SignIn(Option<SignInVersion>);
impl AgentProbe for SignIn {
    fn evidence(&self, _: AgentId) -> Option<AgentProbeEvidence> {
        None
    }

    fn sign_in_version(&self, _: AgentId) -> Option<SignInVersion> {
        self.0.clone()
    }
}

#[test]
fn spec_catalog_037_claude_and_codex_are_asked_for_their_models() {
    assert_eq!(
        [
            AgentId::CLAUDE,
            AgentId::CODEX,
            AgentId::OPENCODE,
            AgentId::KIRO
        ]
        .map(supported),
        [true, true, false, false]
    );
}

#[tokio::test]
async fn spec_catalog_017_discovery_requires_a_stable_sign_in() {
    let agent = AgentId::CODEX;
    let host = HostLaunch::new(
        FakeRuntimes::ready(agent, "/home/person/.local/bin/cli"),
        Arc::new(baseline().unwrap()),
        Arc::new(UncapturedEnvironment::default()),
    );
    let reads = Arc::new(Semaphore::new(1));
    let observe = |version: Option<&str>| {
        discovery::Runtime::observe(
            &host,
            agent,
            Arc::new(SignIn(version.map(|v| SignInVersion::new(v.into())))),
            &reads,
        )
    };
    assert!(observe(None).await.is_none());
    let before = observe(Some("one")).await.unwrap();
    assert!(before == observe(Some("one")).await.unwrap());
    assert!(before != observe(Some("two")).await.unwrap());
    let _busy = reads.acquire().await.unwrap();
    assert!(observe(Some("one")).await.is_none());
}

struct Memory;

impl AcceptedOverrideStore for Memory {
    fn load(&self) -> Result<Option<Vec<u8>>, String> {
        Ok(None)
    }

    fn save(&self, _: Option<&[u8]>) -> Result<(), String> {
        panic!("discovery must not write the accepted override")
    }
}

impl EnablementStore for Memory {
    fn load(&self) -> Result<BTreeMap<AgentId, EnabledLaunch>, String> {
        Ok(BTreeMap::new())
    }

    fn save(&self, _: &BTreeMap<AgentId, EnabledLaunch>) -> Result<(), String> {
        panic!("discovery must not change agent enablement")
    }
}

impl CatalogAudit for Memory {
    fn record(&self, _: &CatalogAuditRecord) -> Result<(), CatalogAuditFailed> {
        Ok(())
    }
}

struct ControlledModels(mpsc::Sender<oneshot::Sender<Option<ModelChoices>>>);

#[async_trait::async_trait]
impl discovery::ModelDiscovery for ControlledModels {
    async fn choices(&self, agent: AgentId, cli: &Path, _: &Capture) -> Option<ModelChoices> {
        assert_eq!(agent, AgentId::CODEX);
        assert_eq!(cli, Path::new("/fake/codex"));
        let (reply, result) = oneshot::channel();
        self.0.send(reply).await.unwrap();
        result.await.unwrap()
    }
}

fn advertised(id: &str) -> Option<ModelChoices> {
    let session = json!({"configOptions":[{"id":"model","type":"select","options":[
        {"value":id,"name":id}
    ]}]});
    read_model_choices(AgentId::CODEX, &session, true, None)
}

#[tokio::test(start_paused = true)]
async fn spec_catalog_017_discovery_worker() {
    let service = Arc::new(
        CatalogService::start(CatalogPorts {
            inputs: Arc::new(CompiledBaseline::load().unwrap()),
            file: Arc::new(NoLayer),
            layer: Arc::new(NoLayer),
            accepted: Arc::new(Memory),
            audit: Arc::new(Memory),
            enablements: Arc::new(Memory),
        })
        .unwrap(),
    );
    let catalog = service.catalog().clone();
    let mut changes = catalog.changes();
    let agent = AgentId::CODEX;
    let runtimes = Arc::new(FakeRuntimes {
        follows_catalog: true,
        ..FakeRuntimes::installed(agent, "/fake/codex")
    });
    let (send, mut requests) = mpsc::channel(1);
    let worker = discovery::Discovery {
        host: HostLaunch::new(
            runtimes.clone(),
            Arc::new(catalog.clone()),
            Arc::new(UncapturedEnvironment::default()),
        ),
        agent,
        sign_in: Arc::new(SignIn(Some(SignInVersion::new("one".into())))),
        catalog: service,
        models: Box::new(ControlledModels(send)),
    };
    let task = tokio::spawn(async move { worker.follow().await });
    let listed = |id| catalog.current().models().select("openai", id).is_ok();
    nessa_timer::clock::timeout(Duration::from_secs(3600), async {
        let slow = requests.recv().await.unwrap();
        *runtimes.inode.lock().unwrap() = 2;
        slow.send(advertised("stale")).unwrap();
        let fresh = requests.recv().await.unwrap();
        assert_eq!(catalog.current().id(), SnapshotId::FIRST);
        fresh.send(advertised("current")).unwrap();
        changes.changed().await.unwrap();
        assert!(listed("current") && !listed("stale"));

        let retry = requests.recv().await.unwrap();
        assert!(listed("current"));
        retry.send(None).unwrap();
        changes.changed().await.unwrap();
        assert!(!listed("current") && listed("gpt-6-astra"));

        requests
            .recv()
            .await
            .unwrap()
            .send(advertised("restored"))
            .unwrap();
        changes.changed().await.unwrap();
        assert!(listed("restored"));
    })
    .await
    .unwrap();
    task.abort();
    assert!(task.await.unwrap_err().is_cancelled());
}

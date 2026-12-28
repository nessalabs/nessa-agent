use std::time::Duration;

use nessa_catalog::application::CatalogSnapshot;
use nessa_gateway_machines::agent_programs::AgentsListing;
use nessa_gateway_machines::agents::application::{
    AgentProbe, AgentProbeEvidence, NativeHooksAgent, NativeHooksChange,
};
use nessa_gateway_machines::agents::infrastructure::NativeHooksPreferences;

use super::*;
use serde_json::json;

struct Probe {
    breaks: bool,
}

impl AgentProbe for Probe {
    fn evidence(&self, _: AgentId) -> Option<AgentProbeEvidence> {
        assert!(!self.breaks, "this machine came apart while being asked");
        Some(AgentProbeEvidence {
            installed: Ok(true),
            authenticated: Some(Ok(true)),
        })
    }
}

struct Broken;

impl AgentsListing for Broken {
    fn list(&self, _: &CatalogSnapshot) -> Result<AgentsListResult, String> {
        Err("broken".into())
    }
}

fn agents(probe: Probe) -> GatewayAgents {
    let deadline = Duration::from_millis(500);
    GatewayAgents {
        shown: agent_programs::ShownAgents::default(),
        readiness: Arc::new(AgentReadinessCache::with_deadline(
            Arc::new(probe),
            deadline,
        )),
    }
}

#[tokio::test]
async fn no_agents_and_agents_that_can_not_be_listed_now_are_told_apart() {
    let mut agents = agents(Probe { breaks: false });
    let unset = agents.served().listed().err().unwrap();
    assert_eq!(unset, NotListed::NoneConfigured);
    assert_eq!(agents.known(), agents.startable().await.unwrap());

    agents.shown.listing = Some(Arc::new(Broken));
    assert_eq!(agents.known(), None);
    let broken = agents.served().listed().err().unwrap();
    assert_eq!(broken, NotListed::NotNow);
}

#[tokio::test]
async fn every_agent_of_the_catalog_is_known_described_and_read() {
    let agents = agents(Probe { breaks: false });
    let served = agents.served();
    assert!(served.knows(AgentId::CLAUDE));
    let described = served.described().items;
    assert!(described.iter().any(|agent| agent.name == "claude"));
    let unasked = served.readings().await;
    assert_eq!(unasked, Err(NoReadings::Undetermined));
    assert_eq!(agents.known(), None);
    agents.readiness.refresh();
    let claude = AgentReading {
        agent: AgentId::CLAUDE,
        readiness: "ready",
    };
    assert!(served.readings().await.unwrap().contains(&claude));
}

#[tokio::test]
async fn a_check_that_came_apart_is_lost_and_not_undetermined() {
    let agents = agents(Probe { breaks: true });
    agents.readiness.refresh();
    let lost = agents.served().readings().await;
    assert_eq!(lost, Err(NoReadings::Lost));
}

#[tokio::test]
async fn a_choice_wakes_whoever_follows_the_agents() {
    let folder = tempfile::tempdir().unwrap();
    let clock = Arc::new(super::super::local_auth::SystemClock);
    let hooks = NativeHooksPreferences::open(folder.path().join("hooks"), clock).unwrap();
    let mut agents = agents(Probe { breaks: false });
    agents.shown.native_hooks = Some(hooks.clone());
    let mut changes = agents.served().changes();
    let early = nessa_timer::clock::timeout(Duration::from_millis(20), changes.changed()).await;
    assert!(early.is_err());
    let change = NativeHooksChange {
        agent: NativeHooksAgent::named("claude").unwrap(),
        enabled: true,
        request_id: "request".into(),
        organization_id: "organization".into(),
        principal_id: "principal".into(),
        surface_id: "surface".into(),
        caller_kind: "person".into(),
    };
    hooks.set(change).await.unwrap();
    let told = nessa_timer::clock::timeout(Duration::from_secs(5), changes.changed()).await;
    assert!(matches!(told, Ok(Woken::Changed)));
}

struct SignedIn(AgentId);

impl AgentProbe for SignedIn {
    fn evidence(&self, agent: AgentId) -> Option<AgentProbeEvidence> {
        Some(AgentProbeEvidence {
            installed: Ok(true),
            authenticated: Some(Ok(agent == self.0)),
        })
    }
}

struct Listed;

fn option(agent: &str, model: &str) -> serde_json::Value {
    let mode = |id| json!({ "id": id, "name": id, "description": id });
    json!({
        "agent": agent,
        "defaultModel": model,
        "launchSource": "default",
        "models": [{
            "modelId": model,
            "displayName": format!("{model} name"),
            "maxContextWindowTokens": 1000,
            "reasoning": true,
            "imageInput": false,
            "approvalModes": [mode("ask"), mode("full")],
            "effortLevels": ["none", "medium", "high"],
            "startLevels": ["medium", "high"],
            "fastMode": false
        }]
    })
}

impl AgentsListing for Listed {
    fn list(&self, _: &CatalogSnapshot) -> Result<AgentsListResult, String> {
        serde_json::from_value(json!({
            "items": [
                option("claude", "claude-opus-5-6"),
                option("codex", "gpt-6.2-sol")
            ],
            "defaultAgent": "claude",
            "nativeHooks": { "claude": "on", "codex": "on" },
            "launchSources": [],
            "runtimes": [],
            "catalog": { "revision": 1, "source": "baseline", "overrideState": "none" },
            "snapshotId": 1,
            "gatewayEpoch": "00000000000000000000000000000000"
        }))
        .map_err(|error| error.to_string())
    }
}

#[tokio::test]
async fn spec_whodoes_002_only_agents_that_are_ready_can_start() {
    let mut agents = GatewayAgents {
        shown: agent_programs::ShownAgents::default(),
        readiness: Arc::new(AgentReadinessCache::with_deadline(
            Arc::new(SignedIn(AgentId::CLAUDE)),
            Duration::from_millis(500),
        )),
    };
    agents.shown.listing = Some(Arc::new(Listed));
    assert_eq!(agents.startable().await.unwrap(), None);
    agents.readiness.refresh();
    let model = ConversationModelId::new("claude-opus-5-6").unwrap();
    assert_eq!(
        agents.startable().await.unwrap(),
        Some(vec![StartableAgent {
            agent: AgentId::CLAUDE,
            default_model: model.clone(),
            models: vec![StartableModel {
                model,
                name: "claude-opus-5-6 name".to_owned(),
                listed: true,
                modes: vec![
                    ConversationApprovalMode::Ask,
                    ConversationApprovalMode::Full
                ],
                efforts: ["medium", "high"]
                    .map(|level| EffortLevel::new(level.to_owned()).unwrap())
                    .to_vec(),
            }],
        }])
    );

    agents.shown.listing = Some(Arc::new(Broken));
    assert_eq!(agents.startable().await.unwrap(), None);
}

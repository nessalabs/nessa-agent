use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use nessa_conversation::application::{
    ChannelsWiring, ConversationCaller, ConversationFuture, ConversationLimits,
    ConversationService, ConversationWiring, SettingsOutcome, StartableAgents,
};
use nessa_conversation::domain::{
    ChannelId, ChannelName, ChannelNotes, ChannelRequest, ChannelResources, StartableAgent,
    StepPick,
};
use nessa_conversation_stores::conversation_test_support::{
    fixture_with_wiring, RecordingSettingsAudit,
};
use nessa_conversation_stores::infrastructure::{LocalChannelFolders, LocalChannelStore};
use nessa_gateway_sessions::contract_tests::{step_agents_contract, StepAgentsHarness};
use nessa_gateway_sessions::stand_ins::KeptStepAgents;
use nessa_gateway_sessions::{ServiceStepAgents, StepAgentChoices};
use nessa_session_view::domain::ConversationModelId;
use nessa_types::agents::AgentId;

mod offered_agents;
use offered_agents::{offered, project};

struct Found;

impl StartableAgents for Found {
    fn startable(&self) -> ConversationFuture<'_, Option<Vec<StartableAgent>>> {
        Box::pin(async { Ok(Some(offered())) })
    }

    fn known(&self) -> Option<Vec<StartableAgent>> {
        Some(offered())
    }
}

fn pick(model: &str) -> StepPick {
    StepPick {
        agent: AgentId::CODEX,
        model: ConversationModelId::new(model).unwrap(),
        effort: None,
    }
}

fn person(principal: &str, action_id: &str) -> ConversationCaller {
    ConversationCaller {
        organization_id: OrganizationId::new("org").unwrap(),
        principal_id: PrincipalId::new(principal).unwrap(),
        surface_id: "panel".to_owned(),
        action_id: action_id.to_owned(),
        person: None,
    }
}

struct Real {
    service: ConversationService,
    steps: ServiceStepAgents,
    audit: Arc<RecordingSettingsAudit>,
    _directory: tempfile::TempDir,
}

impl Real {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("gateway");
        nessa_local_storage::create_directory(&root).unwrap();
        let kept = Arc::new(LocalChannelStore::open(&root.join("channels.sqlite3")).unwrap());
        let folders = LocalChannelFolders::with_system(&root, None, Vec::new()).unwrap();
        let audit = Arc::new(RecordingSettingsAudit::default());
        let (service, ..) = fixture_with_wiring(
            ConversationLimits::default(),
            ConversationWiring {
                reply_styles: Some(kept.clone()),
                step_agents: Some(kept.clone()),
                startable_agents: Some(Arc::new(Found)),
                channels: Some(ChannelsWiring {
                    store: kept,
                    folders: Arc::new(folders),
                }),
                settings_audit: Some(audit.clone()),
                ..Default::default()
            },
        );
        Self {
            steps: ServiceStepAgents(service.clone()),
            service,
            audit,
            _directory: directory,
        }
    }
}

#[async_trait]
impl StepAgentsHarness for Real {
    fn person(&self, principal: &str, action_id: &str) -> ConversationCaller {
        person(principal, action_id)
    }

    fn steps(&self) -> &dyn StepAgentChoices {
        &self.steps
    }

    async fn channel(&self, owner: &ConversationCaller) -> ChannelId {
        let request = ChannelRequest {
            name: ChannelName::new(&owner.action_id).unwrap(),
            folder: None,
            defaults: project(),
            notes: ChannelNotes::new("").unwrap(),
            resources: ChannelResources::new(Vec::new()).unwrap(),
            coordinator_on: true,
            twin_of: None,
            made_for: None,
        };
        self.service
            .create_channel(
                owner.clone(),
                owner.owner(),
                owner.action_id.clone(),
                request,
            )
            .await
            .unwrap()
            .id()
            .clone()
    }

    fn other(&self) -> StepPick {
        pick("gpt-6.2-sol")
    }

    fn not_offered(&self) -> StepPick {
        pick("claude-opus-5-6")
    }

    fn changed_by(&self) -> Vec<ConversationCaller> {
        let records = self.audit.records.lock().unwrap();
        records
            .iter()
            .filter(|record| matches!(record.outcome, SettingsOutcome::Applied { .. }))
            .map(|record| record.caller.clone())
            .collect()
    }
}

struct Fake(KeptStepAgents);

#[async_trait]
impl StepAgentsHarness for Fake {
    fn person(&self, principal: &str, action_id: &str) -> ConversationCaller {
        person(principal, action_id)
    }

    fn steps(&self) -> &dyn StepAgentChoices {
        &self.0
    }

    async fn channel(&self, owner: &ConversationCaller) -> ChannelId {
        let id = match owner.action_id.as_str() {
            "keep" => "ch_bbbbbbbbbb",
            "refuse" => "ch_dddddddddd",
            _ => "ch_cccccccccc",
        };
        let id = ChannelId::new(id).unwrap();
        self.0.put_channel(owner, &id);
        id
    }

    fn other(&self) -> StepPick {
        pick("gpt-6.2-sol")
    }

    fn not_offered(&self) -> StepPick {
        pick("claude-opus-5-6")
    }

    fn changed_by(&self) -> Vec<ConversationCaller> {
        self.0.changed_by()
    }
}

#[tokio::test]
async fn spec_whodoes_009_contract_on_the_stand_in() {
    step_agents_contract(&Fake(KeptStepAgents::new(project(), offered()))).await;
}

#[tokio::test]
async fn spec_whodoes_009_contract_on_the_service() {
    step_agents_contract(&Real::new()).await;
}

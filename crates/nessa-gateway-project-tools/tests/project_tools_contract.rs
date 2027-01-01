use std::sync::atomic::Ordering;
use std::sync::Arc;

use async_trait::async_trait;
use nessa_agent_domain::agent_execution::prompts::ViewId;
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use nessa_conversation::application::{
    ChannelsWiring, ConversationCaller, ConversationLimits, ConversationService,
    ConversationWiring, SettingsOutcome, ToolStore,
};
use nessa_conversation::domain::{
    ChannelDefaults, ChannelId, ChannelName, ChannelNotes, ChannelRequest, ChannelResources,
    ProjectTool, SuggestionStands, ToolSuggestion, ToolWay,
};
use nessa_conversation_stores::conversation_test_support::{
    fixture_with_wiring, RecordingSettingsAudit,
};
use nessa_conversation_stores::infrastructure::{LocalChannelFolders, LocalChannelStore};
use nessa_gateway_project_tools::contract_tests::{project_tools_contract, ProjectToolsHarness};
use nessa_gateway_project_tools::stand_ins::KeptTools;
use nessa_gateway_project_tools::{ServiceToolChoices, ToolChoices, ToolsFailed};
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};

fn view() -> ViewId {
    ViewId::from_bytes([7; 16])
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

fn open(tools: &[ProjectTool]) -> ToolSuggestion {
    ToolSuggestion {
        view: view(),
        tools: tools.to_vec(),
        stands: SuggestionStands::Open,
    }
}

struct Real {
    service: ConversationService,
    tools: ServiceToolChoices,
    kept: Arc<LocalChannelStore>,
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
                tools: Some(kept.clone()),
                channels: Some(ChannelsWiring {
                    store: kept.clone(),
                    folders: Arc::new(folders),
                }),
                settings_audit: Some(audit.clone()),
                ..Default::default()
            },
        );
        Self {
            tools: ServiceToolChoices(Some(service.clone())),
            service,
            kept,
            audit,
            _directory: directory,
        }
    }
}

#[async_trait]
impl ProjectToolsHarness for Real {
    fn person(&self, principal: &str, action_id: &str) -> ConversationCaller {
        person(principal, action_id)
    }

    fn tools(&self) -> &dyn ToolChoices {
        &self.tools
    }

    async fn channel(&self, owner: &ConversationCaller) -> ChannelId {
        let request = ChannelRequest {
            name: ChannelName::new(&owner.action_id).unwrap(),
            folder: None,
            defaults: ChannelDefaults {
                agent: nessa_types::agents::AgentId::CLAUDE,
                model: ConversationModelId::new("test-model").unwrap(),
                mode: ConversationApprovalMode::Ask,
            },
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

    async fn ask(
        &self,
        owner: &ConversationCaller,
        channel: &ChannelId,
        tools: &[ProjectTool],
    ) -> ViewId {
        let (organization, person) = (&owner.organization_id, &owner.principal_id);
        self.kept
            .set_suggestion(organization, person, channel, Some(open(tools)))
            .await
            .unwrap();
        view()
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

#[derive(Default)]
struct Fake(KeptTools);

#[async_trait]
impl ProjectToolsHarness for Fake {
    fn person(&self, principal: &str, action_id: &str) -> ConversationCaller {
        person(principal, action_id)
    }

    fn tools(&self) -> &dyn ToolChoices {
        &self.0
    }

    async fn channel(&self, owner: &ConversationCaller) -> ChannelId {
        let id = match owner.action_id.as_str() {
            "follow" => "ch_bbbbbbbbbb",
            "add" => "ch_cccccccccc",
            "not-now" => "ch_dddddddddd",
            _ => "ch_eeeeeeeeee",
        };
        let id = ChannelId::new(id).unwrap();
        self.0.put_channel(owner, &id);
        id
    }

    async fn ask(
        &self,
        owner: &ConversationCaller,
        channel: &ChannelId,
        tools: &[ProjectTool],
    ) -> ViewId {
        self.0.ask(owner, channel, open(tools));
        view()
    }

    fn changed_by(&self) -> Vec<ConversationCaller> {
        self.0.changed_by()
    }
}

#[tokio::test]
async fn spec_projtools_001_contract_on_the_stand_in() {
    project_tools_contract(&Fake::default()).await;
}

#[tokio::test]
async fn spec_projtools_001_contract_on_the_service() {
    project_tools_contract(&Real::new()).await;
}

#[tokio::test]
async fn spec_projtools_002_a_choice_that_cannot_be_recorded_is_not_kept() {
    let real = Real::new();
    let by = person("person", "set");
    let channel = real.channel(&by).await;
    let view = real.ask(&by, &channel, &[ProjectTool::Keys]).await;
    real.audit.failing.store(true, Ordering::SeqCst);
    let tools = &real.tools;
    let (tool, off) = (ProjectTool::Keys, Some(ToolWay::Off));
    let lost = Err(ToolsFailed::Unavailable);
    assert_eq!(tools.choose(by.clone(), None, tool, off).await, lost);
    assert_eq!(tools.let_suggest(by.clone(), false).await, lost);
    let added = tools.answer(by.clone(), channel.clone(), view, vec![tool]);
    assert_eq!(added.await, lost);
    let read = tools.read(by, Some(channel)).await.unwrap().stored;
    assert_eq!(read.way(tool), ToolWay::Helps);
    assert!(read.suggests);
    assert_eq!(read.suggestion, Some(open(&[tool])));
}

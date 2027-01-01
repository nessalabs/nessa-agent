#![cfg(unix)]
#![allow(dead_code)]

use nessa_agent_ports::agent_execution::providers::ApprovalMode;
use nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock;
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use nessa_conversation::application::{
    AgentBrief, AgentPlace, ChannelFolders, ChannelStore, ChannelsWiring,
    ConversationAccessPolicyEvaluator, ConversationAgent, ConversationAgentFuture,
    ConversationAgentSource, ConversationAgents, ConversationCaller, ConversationDependencies,
    ConversationError, ConversationLimits, ConversationService, ConversationWiring, Environments,
    FolderRefusal, ProjectNoticeStore, ProviderSessionErasers, ReplyStyleStore,
    RequestedConversation, SubmissionMode, SubmittedMessage, ToolStore,
};
use nessa_conversation::domain::{
    Channel, ChannelDefaults, ChannelId, ChannelName, ChannelNotes, ChannelPath, ChannelRequest,
    ChannelResources,
};
use nessa_conversation_core::ConversationId;
use nessa_conversation_stores::conversation_test_support::{
    absolute, unrooted, AcceptingAudit, AcceptingCreationAudit, AcceptingDeletionAudit,
    AcceptingModeAudit, Provider, ProviderFactory, RecordingFileLinkAudit, RecordingSettingsAudit,
    RecordingTurnOriginAudit, TestClock, DELETION_BUDGETS,
};
use nessa_conversation_stores::infrastructure::{
    LocalChannelStore, LocalConversationStore, LocalProjectNotices, LocalThreadReports,
};
use nessa_session_store::RecordStorage;
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
use nessa_types::agents::AgentId;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const CODEX_MODEL: &str = "gpt-5.6-terra";

type Asked = (AgentId, String, ConversationApprovalMode, Option<PathBuf>);

struct RecordingSource {
    factory: Arc<ProviderFactory>,
    asked: Mutex<Vec<Asked>>,
    styles: Mutex<Vec<Option<String>>>,
    briefs: Mutex<Vec<AgentBrief>>,
}

impl RecordingSource {
    fn agent(&self, model: &str, mode: ConversationApprovalMode) -> ConversationAgent {
        let mode = match mode {
            ConversationApprovalMode::Ask => ApprovalMode::Ask,
            ConversationApprovalMode::Auto => ApprovalMode::Auto,
            ConversationApprovalMode::Full => ApprovalMode::Full,
        };
        ConversationAgent {
            workspace: None,
            provider: Arc::new(
                Provider::new(self.factory.clone())
                    .with_model(model)
                    .with_mode(mode),
            ),
            execution_audit: Arc::new(AcceptingAudit),
            reserved_output_tokens: 4096,
            readiness: None,
            sandbox: nessa_agent_domain::agent_execution::leases::SandboxProfiles::HARNESS_DEFAULT,
        }
    }

    fn record(
        &self,
        agent: AgentId,
        model: &str,
        mode: ConversationApprovalMode,
        place: Option<&AgentPlace>,
    ) -> ConversationAgentFuture<'_> {
        self.asked.lock().unwrap().push((
            agent,
            model.to_owned(),
            mode,
            place.map(|place| place.folder.clone()),
        ));
        let configured = self.agent(model, mode);
        Box::pin(async move { Ok(Some(configured)) })
    }
}

impl ConversationAgentSource for RecordingSource {
    fn resolve(&self, _agent: AgentId) -> ConversationAgentFuture<'_> {
        let configured = self.agent("claude-default", ConversationApprovalMode::Ask);
        Box::pin(async move { Ok(Some(configured)) })
    }

    fn resolve_for<'a>(
        &'a self,
        agent: AgentId,
        model: &'a str,
        mode: ConversationApprovalMode,
    ) -> ConversationAgentFuture<'a> {
        self.record(agent, model, mode, None)
    }

    fn resolve_in<'a>(
        &'a self,
        agent: AgentId,
        model: &'a str,
        mode: ConversationApprovalMode,
        place: &'a AgentPlace,
    ) -> ConversationAgentFuture<'a> {
        assert!(
            place
                .instructions
                .starts_with("This conversation is in the person's channel"),
            "{}",
            place.instructions
        );
        self.record(agent, model, mode, Some(place))
    }

    fn resolve_briefed<'a>(
        &'a self,
        agent: AgentId,
        model: &'a str,
        mode: ConversationApprovalMode,
        brief: &'a AgentBrief,
    ) -> ConversationAgentFuture<'a> {
        self.styles.lock().unwrap().push(brief.style.clone());
        self.briefs.lock().unwrap().push(brief.clone());
        match &brief.place {
            None => self.resolve_for(agent, model, mode),
            Some(place) => self.resolve_in(agent, model, mode, place),
        }
    }
}

#[derive(Clone, Default)]
struct TableFolders {
    gone: Arc<Mutex<Vec<String>>>,
    holding: Arc<std::sync::atomic::AtomicBool>,
}

impl TableFolders {
    fn is_gone(&self, path: &ChannelPath) -> bool {
        self.gone
            .lock()
            .unwrap()
            .iter()
            .any(|gone| gone == path.as_str())
    }
}

impl ChannelFolders for TableFolders {
    fn accept_folder(&self, chosen: &ChannelPath) -> Result<ChannelPath, FolderRefusal> {
        if self.is_gone(chosen) {
            return Err(FolderRefusal::NotFound);
        }
        match unrooted(chosen.as_str()) {
            "/missing" => Err(FolderRefusal::NotFound),
            "/file" => Err(FolderRefusal::NotADirectory),
            "/refused" => Err(FolderRefusal::Refused),
            "/link" => Ok(ChannelPath::new(PathBuf::from(absolute("/work/repo"))).unwrap()),
            _ => Ok(chosen.clone()),
        }
    }

    fn accept_resource(&self, path: &ChannelPath) -> Result<ChannelPath, FolderRefusal> {
        if self.is_gone(path) {
            return Err(FolderRefusal::NotFound);
        }
        match unrooted(path.as_str()) {
            "/missing" => Err(FolderRefusal::NotFound),
            _ => Ok(path.clone()),
        }
    }

    fn make(&self, id: &ChannelId) -> Result<ChannelPath, FolderRefusal> {
        Ok(ChannelPath::new(PathBuf::from(absolute(&format!("/data/channels/{id}")))).unwrap())
    }

    fn let_go(&self, id: &ChannelId) -> Result<(), FolderRefusal> {
        if self.holding.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(FolderRefusal::Unavailable);
        }
        self.gone
            .lock()
            .unwrap()
            .push(absolute(&format!("/data/channels/{id}")));
        Ok(())
    }
}

struct Fixture {
    service: ConversationService,
    source: Arc<RecordingSource>,
    settings: Arc<RecordingSettingsAudit>,
    folders: TableFolders,
    metadata: Arc<LocalConversationStore>,
    origins: Arc<RecordingTurnOriginAudit>,
    _directory: tempfile::TempDir,
}

fn caller(who: &str, action: &str) -> ConversationCaller {
    ConversationCaller {
        organization_id: OrganizationId::new("org").unwrap(),
        principal_id: PrincipalId::new(who).unwrap(),
        surface_id: "panel".into(),
        action_id: action.into(),
        person: None,
    }
}

fn new_id() -> ConversationId {
    ConversationId::new(&uuid::Uuid::new_v4().to_string()).unwrap()
}

fn path(text: &str) -> ChannelPath {
    ChannelPath::new(PathBuf::from(text)).unwrap()
}

fn request(folder: Option<&str>) -> ChannelRequest {
    ChannelRequest {
        name: ChannelName::new("design-review").unwrap(),
        folder: folder.map(path),
        defaults: ChannelDefaults {
            agent: AgentId::CODEX,
            model: ConversationModelId::new(CODEX_MODEL).unwrap(),
            mode: ConversationApprovalMode::Auto,
        },
        notes: ChannelNotes::new("Check every export.").unwrap(),
        resources: ChannelResources::new(vec![path(&absolute("/work/brand-kit"))]).unwrap(),
        coordinator_on: true,
        twin_of: None,
        made_for: None,
    }
}

impl Fixture {
    fn new() -> Self {
        Self::with_wiring(|_| ConversationWiring::default())
    }

    fn with_wiring(extra: impl FnOnce(&std::path::Path) -> ConversationWiring) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let folders = TableFolders::default();
        Self::open_at(directory, folders, extra)
    }

    async fn reopen_with(self, extra: impl FnOnce(&std::path::Path) -> ConversationWiring) -> Self {
        self.service.shutdown().await.unwrap();
        Self::open_at(self._directory, self.folders, extra)
    }

    fn open_at(
        directory: tempfile::TempDir,
        folders: TableFolders,
        extra: impl FnOnce(&std::path::Path) -> ConversationWiring,
    ) -> Self {
        let root = &directory.path().join("gateway");
        nessa_local_storage::create_directory(root).unwrap();
        let source = Arc::new(RecordingSource {
            factory: Arc::new(ProviderFactory::default()),
            asked: Mutex::new(Vec::new()),
            styles: Mutex::new(Vec::new()),
            briefs: Mutex::new(Vec::new()),
        });
        let policy: Arc<dyn ConversationAccessPolicyEvaluator> =
            nessa_conversation_stores::conversation_test_support::access_policy();
        let environment: Environments =
            nessa_conversation_stores::infrastructure::in_process_environment().into();
        let storage = Arc::new(RecordStorage::new(root.join("records")).unwrap());
        let metadata = Arc::new(
            LocalConversationStore::open(&root.join("metadata.sqlite3"))
                .unwrap()
                .with_access_policy(policy.clone()),
        );
        let agents = ConversationAgents::from_source(
            HashSet::from([AgentId::CLAUDE, AgentId::CODEX]),
            AgentId::CLAUDE,
            source.clone(),
        )
        .unwrap();
        let origins = Arc::new(RecordingTurnOriginAudit::default());
        let kept: Arc<LocalChannelStore> =
            Arc::new(LocalChannelStore::open(&root.join("channels.sqlite3")).unwrap());
        let channel_store: Arc<dyn ChannelStore> = kept.clone();
        let settings = Arc::new(RecordingSettingsAudit::default());
        let mut wiring = extra(root);
        wiring.commands = Some(storage.clone());
        wiring.reply_styles = Some(kept.clone());
        wiring.tools = Some(kept);
        wiring.channels = Some(ChannelsWiring {
            store: channel_store,
            folders: Arc::new(folders.clone()),
        });
        wiring.settings_audit = Some(settings.clone());
        let service = ConversationService::with_wiring(
            ConversationDependencies {
                input_files: None,
                access_policy: policy,
                agents,
                storage,
                metadata: metadata.clone(),
                mode_audit: Arc::new(AcceptingModeAudit),
                creation_audit: Arc::new(AcceptingCreationAudit),
                file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
                turn_origin_audit: origins.clone(),
                attachments: None,
                summaries: metadata.clone(),
                listing: metadata.clone(),
                deletion_audit: Arc::new(AcceptingDeletionAudit),
                provider_sessions: ProviderSessionErasers::default(),
                deletion_budgets: DELETION_BUDGETS,
                message_commit_clock: Arc::new(RuntimeMessageCommitClock::new()),
                clock: Arc::new(TestClock),
                environment,
            },
            ConversationLimits::default(),
            Some(absolute("/work/default")),
            {
                let mut wiring = wiring;
                if wiring.chat_parts.is_none() {
                    let (_, chat_parts, _) =
                        nessa_conversation_stores::conversation_test_support::memory_chat_artifacts_wiring();
                    wiring.chat_parts = Some(chat_parts);
                }
                wiring
            },
        )
        .unwrap();
        Self {
            service,
            source,
            settings,
            folders,
            metadata,
            origins,
            _directory: directory,
        }
    }

    async fn channel(&self, request_id: &str, folder: Option<&str>) -> Channel {
        self.service
            .create_channel(
                caller("person", request_id),
                caller("person", request_id).owner(),
                request_id.into(),
                request(folder),
            )
            .await
            .unwrap()
    }

    async fn owned() -> Self {
        Self::owned_with(|_| ConversationWiring::default()).await
    }

    async fn owned_with(extra: impl FnOnce(&std::path::Path) -> ConversationWiring) -> Self {
        use nessa_agent_engine::agent_execution::subagents::{
            LiveCapacity, OwnershipCoordinator, OwnershipDependencies,
        };
        use nessa_conversation_stores::infrastructure::DurableOwnershipAudit;
        use nessa_session_store::SqliteOwnershipStore;

        let fixture = Self::with_wiring(|root| {
            let mut wiring = extra(root);
            let root = root.to_path_buf();
            wiring.ownership = Some(nessa_conversation::application::OwnershipWiring::new(
                move |factory| {
                    OwnershipCoordinator::new(OwnershipDependencies {
                        store: Arc::new(
                            SqliteOwnershipStore::open(&root.join("ownership.sqlite3")).unwrap(),
                        ),
                        audit: Arc::new(
                            DurableOwnershipAudit::new(
                                root.join("ownership-audit"),
                                Arc::new(TestClock),
                            )
                            .unwrap(),
                        ),
                        factory,
                        room: Arc::new(LiveCapacity::new(32)),
                    })
                },
                true,
                None,
            ));
            wiring
        });
        fixture
            .source
            .factory
            .turn_cancel
            .store(true, std::sync::atomic::Ordering::SeqCst);
        fixture.service.resume_owned_threads().await.unwrap();
        fixture
    }

    fn kept_in(&self, file: &str) -> std::path::PathBuf {
        self._directory.path().join("gateway").join(file)
    }

    fn project_notices(&self) -> Arc<dyn ProjectNoticeStore> {
        let path = self.kept_in("project-notices.sqlite3");
        Arc::new(LocalProjectNotices::open(&path).unwrap())
    }

    fn tools(&self) -> Arc<dyn ToolStore> {
        let path = self.kept_in("channels.sqlite3");
        Arc::new(LocalChannelStore::open(&path).unwrap())
    }

    fn reply_styles(&self) -> Arc<dyn ReplyStyleStore> {
        let path = self.kept_in("channels.sqlite3");
        Arc::new(LocalChannelStore::open(&path).unwrap())
    }
}

#[path = "conversation/person_words.rs"]
mod person_words;
#[path = "conversation/project_messages.rs"]
mod project_messages;
#[path = "conversation/project_notices.rs"]
mod project_notices;
#[path = "conversation/project_view.rs"]
mod project_view;
#[path = "conversation/suggested_tools.rs"]
mod suggested_tools;

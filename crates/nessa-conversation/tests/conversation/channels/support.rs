use super::super::*;
pub use crate::application::{
    ConversationAgent, ConversationAgentFuture, ConversationAgentSource, ConversationAgents,
    ConversationDependencies, ConversationLimits, ProviderSessionErasers, RequestedConversation,
    SubmissionMode, SubmittedMessage,
};
#[cfg(unix)]
pub use crate::conversation_test_support::channel_lookup::ChannelLookup;
pub use crate::conversation_test_support::{
    absolute, access_policy, publish_named, unrooted, AcceptingCreationAudit,
    AcceptingDeletionAudit, AcceptingModeAudit, Provider, ProviderFactory, RecordingFileLinkAudit,
    RecordingTurnOriginAudit, TestClock, DELETION_BUDGETS, LEVELLED_MODEL, TOOLLESS_MODEL,
};
pub use crate::domain::{
    ChannelDefaults, ChannelName, ChannelNotes, ChannelRefusal, ProviderSessionErasure,
};
pub use crate::infrastructure::{
    in_process_environment, CedarConversationAccessPolicy, DurableOwnershipAudit,
    LocalChannelStore, LocalConversationStore,
};
#[cfg(unix)]
pub use crate::infrastructure::{
    CedarDirectoryPolicyEvaluator, LocalDirectoryFiles, SqliteDirectoryGrants,
};
pub use nessa_agent_ports::agent_execution::providers::ApprovalMode;
pub use nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock;
pub use nessa_auth_ports::domain::OrganizationId;
pub use nessa_session_store::RecordStorage;
pub use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
pub use nessa_types::agents::AgentId;
pub use std::collections::HashSet;
pub use std::sync::Mutex;

pub const CODEX_MODEL: &str = "gpt-5.6-terra";

pub type Asked = (AgentId, String, ConversationApprovalMode, Option<PathBuf>);

pub struct RecordingSource {
    pub factory: Arc<ProviderFactory>,
    pub asked: Mutex<Vec<Asked>>,
    pub styles: Mutex<Vec<Option<String>>>,
    pub briefs: Mutex<Vec<crate::application::AgentBrief>>,
}

impl RecordingSource {
    pub fn agent(&self, model: &str, mode: ConversationApprovalMode) -> ConversationAgent {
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
            execution_audit: Arc::new(crate::conversation_test_support::AcceptingAudit),
            reserved_output_tokens: 4096,
            readiness: None,
            sandbox: nessa_agent_domain::agent_execution::leases::SandboxProfiles::HARNESS_DEFAULT,
        }
    }

    pub fn record(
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
        brief: &'a crate::application::AgentBrief,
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
pub struct TableFolders {
    pub gone: Arc<Mutex<Vec<String>>>,
    pub holding: Arc<std::sync::atomic::AtomicBool>,
}

impl TableFolders {
    pub fn is_gone(&self, path: &ChannelPath) -> bool {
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

pub struct Bound {
    pub channel_store: Option<Arc<dyn ChannelStore>>,
    pub policy: Arc<dyn crate::application::ConversationAccessPolicyEvaluator>,
    pub attachments: Option<Arc<dyn crate::application::ConversationAttachments>>,
}

pub struct Fixture {
    pub service: ConversationService,
    #[cfg(unix)]
    pub artifacts: Arc<nessa_chat_artifacts::ChatArtifacts>,
    pub artifact_store: nessa_artifacts::application::ArtifactStore,
    pub source: Arc<RecordingSource>,
    pub settings: Arc<crate::conversation_test_support::RecordingSettingsAudit>,
    pub folders: TableFolders,
    pub metadata: Arc<LocalConversationStore>,
    pub origins: Arc<RecordingTurnOriginAudit>,
    pub _directory: tempfile::TempDir,
}

pub fn caller(who: &str, action: &str) -> ConversationCaller {
    ConversationCaller {
        organization_id: OrganizationId::new("org").unwrap(),
        principal_id: PrincipalId::new(who).unwrap(),
        surface_id: "panel".into(),
        action_id: action.into(),
        person: None,
    }
}

pub fn new_id() -> ConversationId {
    ConversationId::new(&uuid::Uuid::new_v4().to_string()).unwrap()
}

pub fn path(text: &str) -> ChannelPath {
    ChannelPath::new(PathBuf::from(text)).unwrap()
}

pub fn request(folder: Option<&str>) -> ChannelRequest {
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
    pub fn new() -> Self {
        Self::with_erasers(ProviderSessionErasers::default())
    }

    pub fn with_erasers(provider_sessions: ProviderSessionErasers) -> Self {
        Self::with_channel_store(provider_sessions, None)
    }

    pub fn with_channel_store(
        provider_sessions: ProviderSessionErasers,
        channel_store: Option<Arc<dyn ChannelStore>>,
    ) -> Self {
        Self::built(provider_sessions, channel_store, |_| {
            crate::infrastructure::in_process_environment().into()
        })
    }

    pub fn with_policy(
        policy: Arc<dyn crate::application::ConversationAccessPolicyEvaluator>,
    ) -> Self {
        Self::built_with(
            ProviderSessionErasers::default(),
            None,
            |_| crate::infrastructure::in_process_environment().into(),
            policy,
        )
    }

    pub async fn says(&self, id: &ConversationId, action: &str) -> Vec<String> {
        self.service
            .submit(
                id.clone(),
                caller("person", action),
                action.to_owned(),
                crate::application::SubmittedMessage {
                    text: action.to_owned(),
                    ..Default::default()
                },
                crate::application::SubmissionMode::Queue,
            )
            .await
            .unwrap();
        let turn =
            nessa_agent_domain::agent_execution::executions::ExecutionId::new(action).unwrap();
        let live = self
            .service
            .resolve(id, &caller("person", action))
            .await
            .unwrap();
        tokio::time::timeout(std::time::Duration::from_secs(20), async {
            loop {
                let snapshot = live.agent.session().snapshot().await.unwrap();
                if snapshot
                    .invocations
                    .iter()
                    .any(|turned| turned.request.execution_id == turn && turned.result.is_some())
                {
                    return snapshot
                        .notes
                        .iter()
                        .zip(snapshot.note_states())
                        .filter(|(_, state)| *state == nessa_agent_ports::agent_execution::sessions::NoteState::Assigned(turn.clone()))
                        .map(|(note, _)| note.text.as_str().to_owned())
                        .collect();
                }
                tokio::time::sleep(std::time::Duration::from_millis(5)).await;
            }
        })
        .await
        .expect("the turn ends")
    }

    pub fn with_wiring(
        configure: impl FnOnce(
            &std::path::Path,
            &Arc<LocalConversationStore>,
            &mut crate::application::ConversationWiring,
        ),
    ) -> Self {
        Self::built_with_wiring(
            ProviderSessionErasers::default(),
            None,
            |_| crate::infrastructure::in_process_environment().into(),
            crate::conversation_test_support::access_policy(),
            configure,
        )
    }

    pub fn knowing_apps_with_wiring<T>(
        apps: Arc<T>,
        configure: impl FnOnce(
            &std::path::Path,
            &Arc<LocalConversationStore>,
            &mut crate::application::ConversationWiring,
        ),
    ) -> Self
    where
        T: nessa_auth_ports::application::app_credential::AppReaches
            + nessa_auth_ports::application::group_admin::GroupClosureReader
            + 'static,
    {
        let policy = crate::infrastructure::CedarConversationAccessPolicy::new().unwrap();
        let policy = policy.with_apps(apps.clone()).with_groups(apps.clone());
        Self::built_with_wiring(
            ProviderSessionErasers::default(),
            None,
            |_| crate::infrastructure::in_process_environment().into(),
            Arc::new(policy),
            |root, metadata, wiring| {
                wiring.app_reaches = Some(apps);
                configure(root, metadata, wiring);
            },
        )
    }

    pub fn built(
        provider_sessions: ProviderSessionErasers,
        channel_store: Option<Arc<dyn ChannelStore>>,
        environment: impl FnOnce(&std::path::Path) -> crate::application::Environments,
    ) -> Self {
        Self::built_with(
            provider_sessions,
            channel_store,
            environment,
            crate::conversation_test_support::access_policy(),
        )
    }

    pub fn built_with(
        provider_sessions: ProviderSessionErasers,
        channel_store: Option<Arc<dyn ChannelStore>>,
        environment: impl FnOnce(&std::path::Path) -> crate::application::Environments,
        policy: Arc<dyn crate::application::ConversationAccessPolicyEvaluator>,
    ) -> Self {
        Self::built_with_wiring(
            provider_sessions,
            channel_store,
            environment,
            policy,
            |_, _, _| {},
        )
    }

    pub fn built_with_wiring(
        provider_sessions: ProviderSessionErasers,
        channel_store: Option<Arc<dyn ChannelStore>>,
        environment: impl FnOnce(&std::path::Path) -> crate::application::Environments,
        policy: Arc<dyn crate::application::ConversationAccessPolicyEvaluator>,
        configure: impl FnOnce(
            &std::path::Path,
            &Arc<LocalConversationStore>,
            &mut crate::application::ConversationWiring,
        ),
    ) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let root = &directory.path().join("gateway");
        nessa_local_storage::create_directory(root).unwrap();
        let source = Arc::new(RecordingSource {
            factory: Arc::new(ProviderFactory::default()),
            asked: Mutex::new(Vec::new()),
            styles: Mutex::new(Vec::new()),
            briefs: Mutex::new(Vec::new()),
        });
        Self::over_with(
            directory,
            source,
            TableFolders::default(),
            provider_sessions,
            environment,
            Bound {
                channel_store,
                policy,
                attachments: None,
            },
            configure,
        )
    }

    pub fn restarted(self) -> Self {
        self.restarted_under(crate::conversation_test_support::access_policy())
    }

    pub fn restarted_with_wiring(
        self,
        configure: impl FnOnce(
            &std::path::Path,
            &Arc<LocalConversationStore>,
            &mut crate::application::ConversationWiring,
        ),
    ) -> Self {
        self.restarted_under_with_wiring(
            crate::conversation_test_support::access_policy(),
            configure,
        )
    }

    pub fn restarted_under(
        self,
        policy: Arc<dyn crate::application::ConversationAccessPolicyEvaluator>,
    ) -> Self {
        self.restarted_under_with_wiring(policy, |_, _, _| {})
    }

    pub fn restarted_under_with_wiring(
        self,
        policy: Arc<dyn crate::application::ConversationAccessPolicyEvaluator>,
        configure: impl FnOnce(
            &std::path::Path,
            &Arc<LocalConversationStore>,
            &mut crate::application::ConversationWiring,
        ),
    ) -> Self {
        Self::over_with(
            self._directory,
            self.source,
            self.folders,
            ProviderSessionErasers::default(),
            |_| crate::infrastructure::in_process_environment().into(),
            Bound {
                channel_store: None,
                policy,
                attachments: None,
            },
            configure,
        )
    }

    #[cfg(unix)]
    pub fn holding(attachments: Arc<dyn crate::application::ConversationAttachments>) -> Self {
        Self::holding_under(
            crate::conversation_test_support::access_policy(),
            attachments,
        )
    }

    #[cfg(unix)]
    pub fn holding_with_wiring(
        attachments: Arc<dyn crate::application::ConversationAttachments>,
        configure: impl FnOnce(
            &std::path::Path,
            &Arc<LocalConversationStore>,
            &mut crate::application::ConversationWiring,
        ),
    ) -> Self {
        Self::holding_under_with_wiring(
            crate::conversation_test_support::access_policy(),
            attachments,
            configure,
        )
    }

    #[cfg(unix)]
    pub fn holding_under(
        policy: Arc<dyn crate::application::ConversationAccessPolicyEvaluator>,
        attachments: Arc<dyn crate::application::ConversationAttachments>,
    ) -> Self {
        Self::holding_under_with_wiring(policy, attachments, |_, _, _| {})
    }

    #[cfg(unix)]
    pub fn holding_under_with_wiring(
        policy: Arc<dyn crate::application::ConversationAccessPolicyEvaluator>,
        attachments: Arc<dyn crate::application::ConversationAttachments>,
        configure: impl FnOnce(
            &std::path::Path,
            &Arc<LocalConversationStore>,
            &mut crate::application::ConversationWiring,
        ),
    ) -> Self {
        let directory = tempfile::tempdir().unwrap();
        nessa_local_storage::create_directory(&directory.path().join("gateway")).unwrap();
        let source = Arc::new(RecordingSource {
            factory: Arc::new(ProviderFactory::default()),
            asked: Mutex::new(Vec::new()),
            styles: Mutex::new(Vec::new()),
            briefs: Mutex::new(Vec::new()),
        });
        Self::over_with(
            directory,
            source,
            TableFolders::default(),
            ProviderSessionErasers::default(),
            |_| crate::infrastructure::in_process_environment().into(),
            Bound {
                channel_store: None,
                policy,
                attachments: Some(attachments),
            },
            configure,
        )
    }

    pub fn over_with(
        directory: tempfile::TempDir,
        source: Arc<RecordingSource>,
        folders: TableFolders,
        provider_sessions: ProviderSessionErasers,
        environment: impl FnOnce(&std::path::Path) -> crate::application::Environments,
        Bound {
            channel_store,
            policy,
            attachments,
        }: Bound,
        configure: impl FnOnce(
            &std::path::Path,
            &Arc<LocalConversationStore>,
            &mut crate::application::ConversationWiring,
        ),
    ) -> Self {
        let root = &directory.path().join("gateway");
        let environment = environment(root);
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
        let kept = Arc::new(LocalChannelStore::open(&root.join("channels.sqlite3")).unwrap());
        let settings =
            Arc::new(crate::conversation_test_support::RecordingSettingsAudit::default());
        let (artifact_store, chat_parts, built_artifacts) =
            crate::conversation_test_support::memory_chat_artifacts_wiring();
        let mut wiring = crate::application::ConversationWiring {
            commands: Some(storage.clone()),
            reply_styles: Some(kept.clone()),
            channels: Some(crate::application::ChannelsWiring {
                store: channel_store.unwrap_or(kept),
                folders: Arc::new(folders.clone()),
            }),
            settings_audit: Some(settings.clone()),
            chat_parts: Some(chat_parts),
            ..Default::default()
        };
        configure(root, &metadata, &mut wiring);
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
                attachments,
                summaries: metadata.clone(),
                listing: metadata.clone(),
                deletion_audit: Arc::new(AcceptingDeletionAudit),
                provider_sessions,
                deletion_budgets: DELETION_BUDGETS,
                message_commit_clock: Arc::new(RuntimeMessageCommitClock::new()),
                clock: Arc::new(TestClock),
                environment,
            },
            ConversationLimits::default(),
            Some(absolute("/work/default")),
            wiring,
        )
        .unwrap();
        #[cfg(unix)]
        let artifacts = built_artifacts.get();
        #[cfg(not(unix))]
        drop(built_artifacts);
        Self {
            service,
            #[cfg(unix)]
            artifacts,
            artifact_store,
            source,
            settings,
            folders,
            metadata,
            origins,
            _directory: directory,
        }
    }

    pub async fn channel(&self, request_id: &str, folder: Option<&str>) -> Channel {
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

    pub async fn role_and_style(
        &self,
        id: &ConversationId,
    ) -> Result<(Option<String>, Option<String>), ConversationError> {
        let start = self.service.pinned_start(id).await?;
        Ok(start
            .map(|start| (start.job, start.style.instructions(start.role)))
            .unwrap_or_default())
    }

    pub fn asked(&self) -> Vec<Asked> {
        std::mem::take(&mut self.source.asked.lock().unwrap())
    }
}

pub struct AppKeeps(pub u64);

impl crate::application::PrincipalAdmission for AppKeeps {
    fn governs(&self, principal: &PrincipalId) -> bool {
        principal.as_str().starts_with("app:")
    }
    fn admit<'a>(
        &'a self,
        _: &'a ConversationCaller,
        usage: crate::application::PrincipalUsage,
    ) -> nessa_auth_ports::application::ports::PortFuture<'a, bool, ()> {
        let admitted = !usage.creates || usage.kept < self.0;
        Box::pin(async move { Ok(admitted) })
    }
}

pub async fn app_project(fixture: &Fixture, app: &PrincipalId) -> Channel {
    fixture
        .service
        .create_channel(
            caller("person", "setup-i1"),
            caller("person", "setup-i1").owner(),
            "setup-i1".into(),
            ChannelRequest {
                made_for: Some(app.clone()),
                ..request(None)
            },
        )
        .await
        .unwrap()
}

pub async fn create_in(
    fixture: &Fixture,
    who: &str,
    channel: Option<&Channel>,
) -> Result<ConversationId, ConversationError> {
    let id = new_id();
    fixture
        .service
        .create(
            id.clone(),
            caller(who, "create"),
            RequestedConversation {
                channel: channel.map(|channel| channel.id().clone()),
                ..RequestedConversation::default()
            },
        )
        .await
        .map(|_| id)
}

pub struct InstalledIn(pub ChannelId);

impl crate::application::AppHoldings for InstalledIn {
    fn holds<'a>(
        &'a self,
        _: &'a PrincipalId,
    ) -> ConversationFuture<'a, Vec<nessa_types::app_rights::PluginRight>> {
        Box::pin(async { Ok(Vec::new()) })
    }
    fn project_of<'a>(&'a self, _: &'a PrincipalId) -> ConversationFuture<'a, Option<ChannelId>> {
        let project = self.0.clone();
        Box::pin(async move { Ok(Some(project)) })
    }
}

pub fn in_channel(channel: &Channel) -> RequestedConversation {
    RequestedConversation {
        channel: Some(channel.id().clone()),
        ..RequestedConversation::default()
    }
}

#[cfg(unix)]
pub fn arriving(channel: &Channel) -> crate::application::Arrival {
    crate::application::Arrival {
        choice: crate::application::SettledChoice {
            agent: AgentId::CODEX,
            model: ConversationModelId::new(CODEX_MODEL).unwrap(),
            approval_mode: ConversationApprovalMode::Auto,
        },
        channel: Some(channel.id().clone()),
    }
}

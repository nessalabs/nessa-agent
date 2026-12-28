use super::*;
use crate::application::{
    ConversationAgent, ConversationAgentFuture, ConversationAgentSource, ConversationAgents,
    ConversationDependencies, ConversationLimits, ProviderSessionErasers, RequestedConversation,
    SubmissionMode, SubmittedMessage,
};
#[cfg(unix)]
use crate::conversation_test_support::channel_lookup::ChannelLookup;
use crate::conversation_test_support::{absolute, unrooted};
use crate::conversation_test_support::{
    AcceptingCreationAudit, AcceptingDeletionAudit, AcceptingModeAudit, Provider, ProviderFactory,
    RecordingFileLinkAudit, RecordingTurnOriginAudit, TestClock, DELETION_BUDGETS, TOOLLESS_MODEL,
};
use crate::domain::{
    ChannelDefaults, ChannelName, ChannelNotes, ChannelRefusal, ProviderSessionErasure,
};
use crate::infrastructure::{LocalChannelStore, LocalConversationStore};
use nessa_agent_ports::agent_execution::providers::ApprovalMode;
use nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock;
use nessa_auth_ports::domain::OrganizationId;
use nessa_session_store::RecordStorage;
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
use nessa_types::agents::AgentId;
use std::collections::HashSet;
use std::sync::Mutex;

#[path = "who_does_what.rs"]
mod who_does_what;

const CODEX_MODEL: &str = "gpt-5.6-terra";

type Asked = (AgentId, String, ConversationApprovalMode, Option<PathBuf>);

struct RecordingSource {
    factory: Arc<ProviderFactory>,
    asked: Mutex<Vec<Asked>>,
    styles: Mutex<Vec<Option<String>>>,
    briefs: Mutex<Vec<crate::application::AgentBrief>>,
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
            execution_audit: Arc::new(crate::conversation_test_support::AcceptingAudit),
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

struct Bound {
    policy: Arc<dyn crate::application::ConversationAccessPolicyEvaluator>,
    attachments: Option<Arc<dyn crate::application::ConversationAttachments>>,
}

struct Fixture {
    service: ConversationService,
    artifacts: Arc<nessa_chat_artifacts::ChatArtifacts>,
    artifact_store: nessa_artifacts::application::ArtifactStore,
    source: Arc<RecordingSource>,
    settings: Arc<crate::conversation_test_support::RecordingSettingsAudit>,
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
        Self::with_erasers(ProviderSessionErasers::default())
    }

    fn with_erasers(provider_sessions: ProviderSessionErasers) -> Self {
        Self::with_channel_store(provider_sessions, None)
    }

    fn with_channel_store(
        provider_sessions: ProviderSessionErasers,
        channel_store: Option<Arc<dyn ChannelStore>>,
    ) -> Self {
        Self::built(provider_sessions, channel_store, |_| {
            crate::infrastructure::in_process_environment().into()
        })
    }

    fn with_policy(policy: Arc<dyn crate::application::ConversationAccessPolicyEvaluator>) -> Self {
        Self::built_with(
            ProviderSessionErasers::default(),
            None,
            |_| crate::infrastructure::in_process_environment().into(),
            policy,
        )
    }

    async fn says(&self, id: &ConversationId, action: &str) -> Vec<String> {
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

    fn with_wiring(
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

    fn knowing_apps<T>(apps: Arc<T>) -> Self
    where
        T: nessa_auth_ports::application::app_credential::AppReaches
            + nessa_auth_ports::application::group_admin::GroupClosureReader
            + 'static,
    {
        Self::knowing_apps_with_wiring(apps, |_, _, _| {})
    }

    fn knowing_apps_with_wiring<T>(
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

    fn built(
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

    fn built_with(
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

    fn built_with_wiring(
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
            channel_store,
            environment,
            Bound {
                policy,
                attachments: None,
            },
            configure,
        )
    }

    fn restarted(self) -> Self {
        self.restarted_under(crate::conversation_test_support::access_policy())
    }

    fn restarted_with_wiring(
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

    fn restarted_under(
        self,
        policy: Arc<dyn crate::application::ConversationAccessPolicyEvaluator>,
    ) -> Self {
        self.restarted_under_with_wiring(policy, |_, _, _| {})
    }

    fn restarted_under_with_wiring(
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
            None,
            |_| crate::infrastructure::in_process_environment().into(),
            Bound {
                policy,
                attachments: None,
            },
            configure,
        )
    }

    #[cfg(unix)]
    fn holding(attachments: Arc<dyn crate::application::ConversationAttachments>) -> Self {
        Self::holding_under(
            crate::conversation_test_support::access_policy(),
            attachments,
        )
    }

    #[cfg(unix)]
    fn holding_with_wiring(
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
    fn holding_under(
        policy: Arc<dyn crate::application::ConversationAccessPolicyEvaluator>,
        attachments: Arc<dyn crate::application::ConversationAttachments>,
    ) -> Self {
        Self::holding_under_with_wiring(policy, attachments, |_, _, _| {})
    }

    #[cfg(unix)]
    fn holding_under_with_wiring(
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
            None,
            |_| crate::infrastructure::in_process_environment().into(),
            Bound {
                policy,
                attachments: Some(attachments),
            },
            configure,
        )
    }

    fn over_with(
        directory: tempfile::TempDir,
        source: Arc<RecordingSource>,
        folders: TableFolders,
        provider_sessions: ProviderSessionErasers,
        channel_store: Option<Arc<dyn ChannelStore>>,
        environment: impl FnOnce(&std::path::Path) -> crate::application::Environments,
        Bound {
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
        let artifacts = built_artifacts.get();
        Self {
            service,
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

    async fn role_and_style(
        &self,
        id: &ConversationId,
    ) -> Result<(Option<String>, Option<String>), ConversationError> {
        let start = self.service.pinned_start(id).await?;
        Ok(start
            .map(|start| (start.job, start.style.instructions(start.role)))
            .unwrap_or_default())
    }

    fn asked(&self) -> Vec<Asked> {
        std::mem::take(&mut self.source.asked.lock().unwrap())
    }
}

#[cfg(unix)]
#[tokio::test]
async fn settings_authorization_refuses_another_channels_valid_owner_facts() {
    let real = Fixture::new();
    let found = real.channel("owned-channel", None).await;
    let id = found.id().clone();
    let other = ChannelId::from_random([99; 10]);
    assert_ne!(id, other);
    let fixture = Fixture::with_channel_store(
        ProviderSessionErasers::default(),
        Some(Arc::new(ChannelLookup {
            channel: Box::new(found),
        })),
    );
    assert!(fixture
        .service
        .authorize_channel_settings(&caller("person", "settings"), &id)
        .await
        .is_ok());
    assert!(matches!(
        fixture
            .service
            .authorize_channel_settings(&caller("person", "settings"), &other)
            .await,
        Err(ConversationError::Unavailable)
    ));
}

#[test]
fn a_channel_id_is_the_same_for_a_retry_and_differs_by_owner() {
    let one = channel_id_for(&caller("person", "a").owner(), "request-1");
    assert_eq!(
        one,
        channel_id_for(&caller("person", "b").owner(), "request-1")
    );
    assert_ne!(
        one,
        channel_id_for(&caller("other", "a").owner(), "request-1")
    );
    assert_ne!(
        one,
        channel_id_for(&caller("person", "a").owner(), "request-2")
    );
    let group = nessa_auth_ports::domain::Owner::new(
        OrganizationId::new("org").unwrap(),
        nessa_auth_ports::domain::OwnerRef::Group(
            nessa_auth_ports::domain::GroupId::new("person").unwrap(),
        ),
    );
    assert_ne!(one, channel_id_for(&group, "request-1"));
    assert_eq!(ChannelId::new(one.as_str()), Ok(one));
    assert_eq!(ChannelId::new("ch_"), Err(ChannelRefusal::Id));
}

#[tokio::test]
async fn a_channel_with_no_folder_gets_one_made_and_a_retry_answers_it() {
    let fixture = Fixture::new();
    let made = fixture.channel("request-1", None).await;
    assert!(made.folder().made);
    assert_eq!(
        made.folder().path.as_str(),
        absolute(&format!("/data/channels/{}", made.id()))
    );
    assert_eq!(fixture.channel("request-1", None).await, made);
    let mut other = request(None);
    other.name = ChannelName::new("renamed").unwrap();
    assert_eq!(
        fixture
            .service
            .create_channel(
                caller("person", "again"),
                caller("person", "again").owner(),
                "request-1".into(),
                other
            )
            .await,
        Err(ChannelError::RequestConflict)
    );
    let listing = fixture
        .service
        .list_channels(&caller("person", "list"))
        .await
        .unwrap();
    assert_eq!(listing.channels, vec![made]);
}

#[tokio::test]
async fn a_chosen_folder_is_kept_resolved_and_a_refused_one_says_why() {
    let fixture = Fixture::new();
    let linked = fixture
        .channel("request-1", Some(absolute("/link").as_str()))
        .await;
    assert!(!linked.folder().made);
    assert_eq!(linked.folder().path.as_str(), absolute("/work/repo"));
    assert_eq!(
        fixture
            .channel("request-1", Some(absolute("/work/repo").as_str()))
            .await,
        linked
    );
    let shared = fixture
        .channel("request-2", Some(absolute("/work/repo").as_str()))
        .await;
    assert_ne!(shared.id(), linked.id());
    for (folder, refusal) in [
        (absolute("/missing"), FolderRefusal::NotFound),
        (absolute("/file"), FolderRefusal::NotADirectory),
        (absolute("/refused"), FolderRefusal::Refused),
    ] {
        assert_eq!(
            fixture
                .service
                .create_channel(
                    caller("person", &folder),
                    caller("person", &folder).owner(),
                    folder.clone(),
                    request(Some(&folder))
                )
                .await,
            Err(ChannelError::Folder(refusal)),
            "{folder}"
        );
    }
    let mut missing = request(None);
    missing.resources = ChannelResources::new(vec![path(&absolute("/missing"))]).unwrap();
    assert_eq!(
        fixture
            .service
            .create_channel(
                caller("person", "r"),
                caller("person", "r").owner(),
                "resources".into(),
                missing
            )
            .await,
        Err(ChannelError::ResourceNotFound)
    );
}

#[tokio::test]
async fn a_channel_is_only_for_an_agent_this_gateway_has() {
    let fixture = Fixture::new();
    let mut opencode = request(None);
    opencode.defaults.agent = AgentId::OPENCODE;
    assert_eq!(
        fixture
            .service
            .create_channel(
                caller("person", "o"),
                caller("person", "o").owner(),
                "opencode".into(),
                opencode
            )
            .await,
        Err(ChannelError::InvalidInput)
    );
}

#[tokio::test]
async fn a_conversation_in_a_channel_starts_with_its_defaults_in_its_folder() {
    let fixture = Fixture::new();
    let channel = fixture
        .channel("request-1", Some(absolute("/work/repo").as_str()))
        .await;
    fixture.asked();
    let id = new_id();
    fixture
        .service
        .create(
            id.clone(),
            caller("person", "create"),
            RequestedConversation {
                channel: Some(channel.id().clone()),
                ..RequestedConversation::default()
            },
        )
        .await
        .unwrap();
    let asked = fixture.asked();
    assert!(!asked.is_empty());
    for each in asked {
        assert_eq!(
            each,
            (
                AgentId::CODEX,
                CODEX_MODEL.to_owned(),
                ConversationApprovalMode::Auto,
                Some(PathBuf::from(absolute("/work/repo")))
            )
        );
    }
    assert_eq!(
        fixture.service.channel_id_of(&id).await.unwrap(),
        Some(channel.id().clone())
    );
    fixture
        .service
        .submit(
            id.clone(),
            caller("person", "say"),
            "say".to_owned(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: "hello".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    let entry = tokio::time::timeout(std::time::Duration::from_secs(3), async {
        loop {
            let list = fixture
                .service
                .list(caller("person", "list"), false)
                .await
                .unwrap();
            if let Some(entry) = list
                .conversations
                .into_iter()
                .find(|entry| entry.conversation_id == id.to_string())
            {
                return entry;
            }
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the conversation is listed");
    assert_eq!(entry.channel_id.as_deref(), Some(channel.id().as_str()));
    let other = new_id();
    fixture
        .service
        .create(
            other,
            caller("person", "create-2"),
            RequestedConversation {
                agent: Some(crate::application::RequestedAgent::Known(AgentId::CLAUDE)),
                approval_mode: Some(ConversationApprovalMode::Ask),
                channel: Some(channel.id().clone()),
                ..RequestedConversation::default()
            },
        )
        .await
        .unwrap();
    let asked = fixture.asked();
    assert!(!asked.is_empty());
    for each in asked {
        assert_eq!(
            each,
            (
                AgentId::CLAUDE,
                "claude-default".to_owned(),
                ConversationApprovalMode::Ask,
                Some(PathBuf::from(absolute("/work/repo")))
            )
        );
    }
}

#[tokio::test]
async fn a_conversation_in_no_channel_is_in_the_default_one() {
    let fixture = Fixture::new();
    let id = new_id();
    fixture
        .service
        .create(
            id.clone(),
            caller("person", "create"),
            RequestedConversation {
                channel: Some(ChannelId::default_channel()),
                ..RequestedConversation::default()
            },
        )
        .await
        .unwrap();
    assert!(fixture.asked().iter().all(|asked| asked.3.is_none()));
    assert_eq!(fixture.service.channel_id_of(&id).await.unwrap(), None);
}

#[tokio::test]
async fn nobody_else_can_start_a_conversation_in_a_channel() {
    let fixture = Fixture::new();
    let channel = fixture.channel("request-1", None).await;
    for (who, channel) in [
        ("other", channel.id().clone()),
        ("person", ChannelId::from_random([9; 10])),
    ] {
        let refused = fixture
            .service
            .create(
                new_id(),
                caller(who, "create"),
                RequestedConversation {
                    channel: Some(channel),
                    ..RequestedConversation::default()
                },
            )
            .await;
        assert!(
            matches!(refused, Err(ConversationError::ChannelNotFound)),
            "{who}: {refused:?}"
        );
    }
    assert!(matches!(
        fixture
            .service
            .create(
                new_id(),
                caller("person", "create"),
                RequestedConversation {
                    channel: Some(channel.id().clone()),
                    environment: Some("builder".into()),
                    ..RequestedConversation::default()
                },
            )
            .await,
        Err(ConversationError::InvalidInput)
    ));
    assert!(fixture
        .service
        .list_channels(&caller("other", "list"))
        .await
        .unwrap()
        .channels
        .is_empty());
}

#[tokio::test]
async fn a_creation_that_names_no_preset_is_judged_by_its_channels() {
    let fixture = Fixture::new();
    let channel = fixture.channel("request-1", None).await;
    let asks = |who: &'static str, channel: Option<ChannelId>| {
        let service = &fixture.service;
        async move {
            service
                .creation_default_mode(&caller(who, "create"), channel.as_ref())
                .await
        }
    };
    assert_eq!(
        asks("person", Some(channel.id().clone())).await.unwrap(),
        ConversationApprovalMode::Auto
    );
    assert_eq!(
        asks("person", None).await.unwrap(),
        ConversationApprovalMode::Ask
    );
    assert_eq!(
        asks("person", Some(ChannelId::default_channel()))
            .await
            .unwrap(),
        ConversationApprovalMode::Ask
    );
    assert!(matches!(
        asks("other", Some(channel.id().clone())).await,
        Err(ConversationError::ChannelNotFound)
    ));
}

#[tokio::test]
async fn a_thread_an_agent_starts_keeps_its_conversations_preset_not_the_channels() {
    let fixture = Fixture::new();
    let channel = fixture
        .channel("request-1", Some(absolute("/work/repo").as_str()))
        .await;
    let id = new_id();
    fixture
        .service
        .create(
            id.clone(),
            caller("person", "create"),
            RequestedConversation {
                channel: Some(channel.id().clone()),
                ..RequestedConversation::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(
        fixture.service.thread_start(&id).await.unwrap(),
        (
            Some(channel.id().clone()),
            Some(ConversationApprovalMode::Auto)
        )
    );
    fixture.asked();
    fixture
        .service
        .set_approval_mode(
            id.clone(),
            caller("person", "ask"),
            ConversationApprovalMode::Ask,
        )
        .await
        .unwrap();
    assert!(fixture
        .asked()
        .iter()
        .all(|asked| asked.3.as_deref() == Some(std::path::Path::new(&absolute("/work/repo")))));
    assert_eq!(
        fixture.service.thread_start(&id).await.unwrap(),
        (
            Some(channel.id().clone()),
            Some(ConversationApprovalMode::Ask)
        )
    );
    let outside = new_id();
    fixture
        .service
        .create(
            outside.clone(),
            caller("person", "plain"),
            RequestedConversation::default(),
        )
        .await
        .unwrap();
    assert_eq!(
        fixture.service.thread_start(&outside).await.unwrap(),
        (None, None)
    );
}

#[tokio::test]
async fn a_retry_is_answered_with_the_kept_channel_after_what_it_named_is_gone() {
    let fixture = Fixture::new();
    let made = fixture
        .channel("request-1", Some(absolute("/work/repo").as_str()))
        .await;
    fixture.folders.gone.lock().unwrap().extend([
        absolute("/work/brand-kit").to_owned(),
        absolute("/work/repo").to_owned(),
    ]);
    assert_eq!(
        fixture
            .channel("request-1", Some(absolute("/work/repo").as_str()))
            .await,
        made
    );
    assert_eq!(
        fixture
            .service
            .create_channel(
                caller("person", "new"),
                caller("person", "new").owner(),
                "request-2".into(),
                request(None)
            )
            .await,
        Err(ChannelError::ResourceNotFound)
    );
}

struct PlaceEraser {
    channels: Mutex<Option<ConversationService>>,
    asked: Mutex<Vec<(Option<PathBuf>, bool)>>,
    conversation: Mutex<Option<ConversationId>>,
}

impl PlaceEraser {
    fn ask(&self, place: Option<PathBuf>) -> ConversationFuture<'_, ProviderSessionErasure> {
        Box::pin(async move {
            let service = self.channels.lock().unwrap().clone().unwrap();
            let id = self.conversation.lock().unwrap().clone().unwrap();
            let placed = service.channel_id_of(&id).await.unwrap().is_some();
            self.asked.lock().unwrap().push((place, placed));
            Ok(ProviderSessionErasure::Deleted)
        })
    }
}

impl crate::application::ProviderSessionEraser for PlaceEraser {
    fn erase(
        &self,
        _session: nessa_agent_domain::agent_execution::sessions::ExecutionSessionId,
    ) -> ConversationFuture<'_, ProviderSessionErasure> {
        self.ask(None)
    }
    fn erase_in(
        &self,
        _session: nessa_agent_domain::agent_execution::sessions::ExecutionSessionId,
        place: AgentPlace,
    ) -> ConversationFuture<'_, ProviderSessionErasure> {
        self.ask(Some(place.folder))
    }
    fn cleanup_outstanding(&self) -> bool {
        false
    }
}

#[tokio::test]
async fn a_deleted_conversation_is_erased_from_its_channels_folder_then_let_go() {
    let eraser = Arc::new(PlaceEraser {
        channels: Mutex::new(None),
        asked: Mutex::new(Vec::new()),
        conversation: Mutex::new(None),
    });
    let mut erasers = ProviderSessionErasers::default();
    erasers.register(AgentId::CODEX, eraser.clone());
    let fixture = Fixture::with_erasers(erasers);
    *eraser.channels.lock().unwrap() = Some(fixture.service.clone());
    let channel = fixture
        .channel("request-1", Some(absolute("/work/repo").as_str()))
        .await;
    let id = new_id();
    *eraser.conversation.lock().unwrap() = Some(id.clone());
    fixture
        .service
        .create(
            id.clone(),
            caller("person", "create"),
            RequestedConversation {
                channel: Some(channel.id().clone()),
                ..RequestedConversation::default()
            },
        )
        .await
        .unwrap();
    fixture
        .service
        .submit(
            id.clone(),
            caller("person", "say"),
            "say".to_owned(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: "hello".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(15), async {
        loop {
            let view = fixture
                .service
                .read(id.clone(), caller("person", "read"))
                .await
                .unwrap();
            if view.messages.iter().any(|message| {
                message.status == nessa_session_view::view::ConversationMessageStatus::Completed
            }) {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the turn completes");
    fixture
        .service
        .delete(id.clone(), caller("person", "delete"))
        .await
        .unwrap();
    assert_eq!(
        eraser.asked.lock().unwrap().clone(),
        vec![(Some(PathBuf::from(absolute("/work/repo"))), true)]
    );
    assert_eq!(fixture.service.channel_id_of(&id).await.unwrap(), None);
}

#[tokio::test]
async fn a_person_keeps_at_most_the_channels_the_rules_allow() {
    let fixture = Fixture::new();
    for n in 0..MAX_CHANNELS_PER_OWNER {
        fixture.channel(&format!("request-{n}"), None).await;
    }
    assert_eq!(
        fixture
            .service
            .create_channel(
                caller("person", "one-more"),
                caller("person", "one-more").owner(),
                "one-more".into(),
                request(None)
            )
            .await,
        Err(ChannelError::LimitReached)
    );
    fixture.channel("request-0", None).await;
    fixture
        .service
        .create_channel(
            caller("other", "first"),
            caller("other", "first").owner(),
            "first".into(),
            request(None),
        )
        .await
        .unwrap();
}

#[tokio::test]
async fn owned_threads_use_channel_start_and_an_asked_access_but_no_channel_override() {
    use crate::application::AgentToolSource;
    use crate::infrastructure::DurableOwnershipAudit;
    use nessa_agent_engine::agent_execution::subagents::{
        LiveCapacity, OwnershipCoordinator, OwnershipDependencies,
    };
    use nessa_agent_ports::agent_execution::commands::CreationFailure;
    use nessa_session_store::SqliteOwnershipStore;
    use std::time::Duration;

    for mode in [
        ConversationApprovalMode::Auto,
        ConversationApprovalMode::Ask,
    ] {
        let built_ownership = Arc::new(Mutex::new(None));
        let ownership_sink = built_ownership.clone();
        let fixture = Fixture::built_with_wiring(
            ProviderSessionErasers::default(),
            None,
            |_| crate::infrastructure::in_process_environment().into(),
            crate::conversation_test_support::access_policy(),
            |root, _, wiring| {
                let root = root.to_path_buf();
                wiring.ownership = Some(crate::application::OwnershipWiring::new(
                    move |factory| {
                        let coordinator = OwnershipCoordinator::new(OwnershipDependencies {
                            store: Arc::new(
                                SqliteOwnershipStore::open(&root.join("ownership.sqlite3"))
                                    .unwrap(),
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
                        });
                        *ownership_sink.lock().unwrap() = Some(coordinator.clone());
                        coordinator
                    },
                    true,
                    None,
                ));
            },
        );
        let ownership = built_ownership.lock().unwrap().take().unwrap();
        fixture.service.resume_owned_threads().await.unwrap();
        let channel = fixture.channel("owned-channel", None).await;
        let parent = new_id();
        fixture
            .service
            .create(
                parent.clone(),
                caller("person", "parent"),
                RequestedConversation {
                    channel: Some(channel.id().clone()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        fixture
            .service
            .set_approval_mode(parent.clone(), caller("person", "parent-mode"), mode)
            .await
            .unwrap();
        let live = fixture
            .service
            .resolve(&parent, &caller("person", "parent"))
            .await
            .unwrap();
        live.join_attachment_owner().await.unwrap();
        drop(live);
        let (release, gate) = tokio::sync::oneshot::channel();
        *fixture.source.factory.execution_gate.lock().unwrap() = Some(gate);
        let started = fixture.source.factory.execution_started.notified();
        fixture
            .service
            .submit(
                parent.clone(),
                caller("person", "active"),
                "active".into(),
                SubmittedMessage {
                    text: "active".into(),
                    ..Default::default()
                },
                SubmissionMode::Queue,
            )
            .await
            .unwrap();
        tokio::time::timeout(Duration::from_secs(60), started)
            .await
            .unwrap();
        let source = |action| AgentToolSource {
            asked_of: caller("person", action).principal_id,
            made_for: None,
            owned_by: None,
            owner_initiated: true,
            caller: caller("person", action),
            source: parent.clone(),
            execution: nessa_agent_domain::agent_execution::executions::ExecutionId::new("active")
                .unwrap(),
            lease: nessa_agent_domain::agent_execution::leases::LeaseId::new("lease-1").unwrap(),
        };
        let child = new_id();
        let original = fixture
            .service
            .create_owned_thread(
                source("owned-child"),
                child.clone(),
                RequestedConversation::default(),
            )
            .await
            .unwrap();
        assert_eq!(
            fixture.service.channel_id_of(&child).await.unwrap(),
            Some(channel.id().clone())
        );
        let record =
            super::super::super::load_conversation(fixture.service.inner.metadata.as_ref(), &child)
                .await
                .unwrap()
                .unwrap();
        assert_eq!(
            record.approval_mode(),
            mode,
            "the channel start owner's current preset survives owned preparation"
        );
        let named = new_id();
        fixture
            .service
            .create_owned_thread(
                source("owned-named"),
                named.clone(),
                RequestedConversation {
                    environment: Some("here".into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        assert_eq!(
            fixture.service.channel_id_of(&named).await.unwrap(),
            Some(channel.id().clone())
        );
        let record =
            super::super::super::load_conversation(fixture.service.inner.metadata.as_ref(), &named)
                .await
                .unwrap()
                .unwrap();
        assert_eq!(record.approval_mode(), mode);
        let child_lifetime = ownership
            .child_lifetime_for_session(&super::super::super::conversation_session(&child))
            .unwrap();
        let binding = ownership
            .spawn_binding_for_lifetime(&child_lifetime)
            .unwrap();
        assert_eq!(
            binding.policy.mode(),
            mode.as_str(),
            "the SDK binding and actual ordinary child retain the same preset"
        );
        if mode == ConversationApprovalMode::Auto {
            let opened = fixture
                .source
                .factory
                .open_calls
                .load(std::sync::atomic::Ordering::SeqCst);
            fixture
                .service
                .set_approval_mode(
                    parent.clone(),
                    caller("person", "later-ask"),
                    ConversationApprovalMode::Ask,
                )
                .await
                .unwrap();
            let live = fixture
                .service
                .resolve(&parent, &caller("person", "inspect-active"))
                .await
                .unwrap();
            assert_eq!(
                live.agent.state().running().map(|id| id.as_str()),
                Some("active"),
                "the original source execution remains active across the in-place mode change"
            );
            drop(live);
            let replayed = fixture
                .service
                .create_owned_thread(
                    source("owned-child"),
                    child.clone(),
                    RequestedConversation::default(),
                )
                .await;
            assert_eq!(
                replayed.unwrap(),
                original,
                "exact replay retains its original Ready receipt after the parent's preset changes"
            );
            let retained = super::super::super::load_conversation(
                fixture.service.inner.metadata.as_ref(),
                &child,
            )
            .await
            .unwrap()
            .unwrap();
            assert_eq!(retained.approval_mode(), ConversationApprovalMode::Auto);
            assert_eq!(
                ownership
                    .spawn_binding_for_lifetime(&child_lifetime)
                    .unwrap()
                    .policy
                    .mode(),
                "auto"
            );
            assert_eq!(
                fixture
                    .source
                    .factory
                    .open_calls
                    .load(std::sync::atomic::Ordering::SeqCst),
                opened,
                "replay does not prepare the provider again"
            );
        }
        let asked = new_id();
        fixture
            .service
            .create_owned_thread(
                source("asked-access"),
                asked.clone(),
                RequestedConversation {
                    approval_mode: Some(ConversationApprovalMode::Full),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        let started =
            super::super::super::load_conversation(fixture.service.inner.metadata.as_ref(), &asked)
                .await
                .unwrap()
                .unwrap();
        assert_eq!(started.approval_mode(), ConversationApprovalMode::Full);
        for requested in [RequestedConversation {
            channel: Some(channel.id().clone()),
            ..Default::default()
        }] {
            let refused = new_id();
            let before = fixture
                .source
                .factory
                .open_calls
                .load(std::sync::atomic::Ordering::SeqCst);
            assert!(matches!(
                fixture
                    .service
                    .create_owned_thread(source("refused-override"), refused.clone(), requested)
                    .await,
                Err(CreationFailure::Target(ConversationError::InvalidInput))
            ));
            assert!(super::super::super::load_conversation(
                fixture.service.inner.metadata.as_ref(),
                &refused
            )
            .await
            .unwrap()
            .is_none());
            assert_eq!(
                fixture
                    .source
                    .factory
                    .open_calls
                    .load(std::sync::atomic::Ordering::SeqCst),
                before
            );
        }
        drop(release);
        fixture.service.shutdown().await.unwrap();
    }
}

#[tokio::test]
async fn only_the_owner_switches_a_coordinator_and_on_again_is_the_same_chat() {
    use crate::application::{ChannelError, SettingsChange, SettingsOutcome};
    let fixture = Fixture::new();
    let made = fixture.channel("request-1", None).await;
    assert!(made.coordinator_on());
    for (who, id) in [
        ("person", ChannelId::default_channel()),
        ("other", made.id().clone()),
        ("person", ChannelId::from_random([9; 10])),
    ] {
        assert_eq!(
            fixture
                .service
                .set_channel_coordinator(&caller(who, "switch"), &id, false)
                .await,
            Err(ChannelError::Forbidden),
            "{who} switched {id:?}"
        );
    }
    let same = fixture
        .service
        .set_channel_coordinator(&caller("person", "switch"), made.id(), true)
        .await
        .unwrap();
    assert_eq!(same, made);
    assert!(fixture.settings.records.lock().unwrap().is_empty());
    let off = fixture
        .service
        .set_channel_coordinator(&caller("person", "switch"), made.id(), false)
        .await
        .unwrap();
    assert!(!off.coordinator_on());
    assert_eq!(off.coordinator_id(), made.coordinator_id());
    let on = fixture
        .service
        .set_channel_coordinator(&caller("person", "switch"), made.id(), true)
        .await
        .unwrap();
    assert!(on.coordinator_on());
    assert_eq!(on.coordinator_id(), made.coordinator_id());
    let listed = fixture
        .service
        .list_channels(&caller("person", "list"))
        .await
        .unwrap();
    assert!(listed
        .channels
        .iter()
        .any(|each| each.id() == made.id() && each.coordinator_on()));
    let records = fixture.settings.records.lock().unwrap().clone();
    assert_eq!(records.len(), 4);
    assert_eq!(records[0].caller, caller("person", "switch"));
    assert_eq!(
        records[0].change,
        SettingsChange::ChannelCoordinator {
            channel: made.id().clone(),
            before: true,
            after: false,
            coordinator: made.coordinator_id(),
        }
    );
    assert_eq!(
        records[2].change,
        SettingsChange::ChannelCoordinator {
            channel: made.id().clone(),
            before: false,
            after: true,
            coordinator: made.coordinator_id(),
        }
    );
    assert_eq!(
        fixture.settings.outcomes()[..2],
        [
            SettingsOutcome::Requested,
            SettingsOutcome::Applied {
                changed: true,
                coordinator: Some(made.coordinator_id()),
            },
        ]
    );
}

#[tokio::test]
async fn a_channel_made_without_a_coordinator_keeps_one_ready_to_turn_on() {
    let fixture = Fixture::new();
    let made = fixture
        .service
        .create_channel(
            caller("person", "quiet"),
            caller("person", "quiet").owner(),
            "quiet".into(),
            ChannelRequest {
                coordinator_on: false,
                ..request(None)
            },
        )
        .await
        .unwrap();
    assert!(!made.coordinator_on());
    let again = fixture
        .service
        .create_channel(
            caller("person", "quiet"),
            caller("person", "quiet").owner(),
            "quiet".into(),
            ChannelRequest {
                coordinator_on: false,
                ..request(None)
            },
        )
        .await
        .unwrap();
    assert_eq!(again, made);
    let on = fixture
        .service
        .set_channel_coordinator(&caller("person", "switch"), made.id(), true)
        .await
        .unwrap();
    assert!(on.coordinator_on());
    assert_eq!(on.coordinator_id(), made.coordinator_id());
}

#[tokio::test]
async fn a_switch_that_cannot_be_recorded_is_refused_and_changes_nothing() {
    use crate::application::ChannelError;
    let fixture = Fixture::new();
    let made = fixture.channel("request-1", None).await;
    fixture
        .settings
        .failing
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(
        fixture
            .service
            .set_channel_coordinator(&caller("person", "switch"), made.id(), false)
            .await,
        Err(ChannelError::Unavailable)
    );
    let listed = fixture
        .service
        .list_channels(&caller("person", "list"))
        .await
        .unwrap();
    assert!(listed
        .channels
        .iter()
        .any(|each| each.id() == made.id() && each.coordinator_on()));
}

#[tokio::test]
async fn a_coordinator_switch_that_cannot_be_recorded_is_refused_and_changes_nothing() {
    use crate::application::ChannelError;
    let fixture = Fixture::new();
    let made = fixture.channel("request-1", None).await;
    fixture
        .settings
        .failing
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(
        fixture
            .service
            .set_channel_coordinator(&caller("person", "switch"), made.id(), false)
            .await,
        Err(ChannelError::Unavailable)
    );
    let listed = fixture
        .service
        .list_channels(&caller("person", "list"))
        .await
        .unwrap();
    let kept = listed
        .channels
        .iter()
        .find(|each| each.id() == made.id())
        .unwrap();
    assert!(kept.coordinator_on());
    assert_eq!(kept.coordinator_id(), made.coordinator_id());
}

#[tokio::test]
async fn a_channels_threads_run_here_and_are_told_its_folder() {
    let fixture = Fixture::new();
    let made = fixture
        .service
        .create_channel(
            caller("person", "make"),
            caller("person", "make").owner(),
            "make".into(),
            request(None),
        )
        .await
        .unwrap();
    let thread = new_id();
    fixture
        .service
        .create(
            thread.clone(),
            caller("person", "thread"),
            RequestedConversation {
                channel: Some(made.id().clone()),
                ..RequestedConversation::default()
            },
        )
        .await
        .unwrap();
    let told = fixture
        .service
        .agent_place(&thread)
        .await
        .unwrap()
        .expect("a channel's thread")
        .instructions;
    assert!(told.contains(made.folder().path.as_str()), "{told}");
    fixture.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_conversation_keeps_the_style_it_started_with_and_only_the_owner_sets_a_channels() {
    use crate::domain::{ReplyStyle, StyleRole};
    let fixture = Fixture::new();
    let channel = fixture.channel("styles", None).await;
    let person = caller("person", "style");
    let read = fixture
        .service
        .reply_styles(&person, Some(channel.id().clone()))
        .await
        .unwrap();
    assert_eq!(read.effective(StyleRole::Thread), ReplyStyle::Plain);
    let one_line = ReplyStyle::custom("Answer in one line.").unwrap();
    fixture
        .service
        .set_reply_style(&person, None, StyleRole::Thread, Some(one_line.clone()))
        .await
        .unwrap();
    let read = fixture
        .service
        .set_reply_style(
            &person,
            Some(channel.id().clone()),
            StyleRole::Coordinator,
            Some(ReplyStyle::Off),
        )
        .await
        .unwrap();
    assert_eq!(read.effective(StyleRole::Thread), one_line);
    assert_eq!(read.effective(StyleRole::Coordinator), ReplyStyle::Off);
    assert_eq!(
        fixture.settings.outcomes(),
        [
            crate::application::SettingsOutcome::Requested,
            crate::application::SettingsOutcome::Applied {
                changed: true,
                coordinator: None
            },
            crate::application::SettingsOutcome::Requested,
            crate::application::SettingsOutcome::Applied {
                changed: true,
                coordinator: None
            },
        ]
    );
    fixture.source.styles.lock().unwrap().clear();
    let id = new_id();
    fixture
        .service
        .create(
            id.clone(),
            caller("person", "create"),
            RequestedConversation {
                channel: Some(channel.id().clone()),
                ..RequestedConversation::default()
            },
        )
        .await
        .unwrap();
    let told = std::mem::take(&mut *fixture.source.styles.lock().unwrap());
    assert!(
        told.contains(&Some("Answer in one line.".to_owned())),
        "{told:?}"
    );
    fixture
        .service
        .set_reply_style(&person, None, StyleRole::Thread, None)
        .await
        .unwrap();
    assert_eq!(
        fixture.role_and_style(&id).await.unwrap(),
        (None, Some("Answer in one line.".to_owned()))
    );
    let coordinator = channel.coordinator_id();
    fixture
        .service
        .create(
            coordinator.clone(),
            caller("person", "create-main"),
            RequestedConversation {
                channel: Some(channel.id().clone()),
                ..RequestedConversation::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(
        fixture.role_and_style(&coordinator).await.unwrap(),
        (StyleRole::Coordinator.job().map(str::to_owned), None)
    );
    assert!(StyleRole::Coordinator.job().is_some());
    for (chat, posts_only) in [(&coordinator, Some(true)), (&id, None)] {
        let view = fixture
            .service
            .read(chat.clone(), caller("person", "read"))
            .await
            .unwrap();
        assert_eq!(view.posts_only, posts_only);
    }
    let other = caller("someone-else", "style");
    assert!(matches!(
        fixture
            .service
            .set_reply_style(&other, Some(channel.id().clone()), StyleRole::Thread, None)
            .await,
        Err(ConversationError::ChannelNotFound)
    ));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn style_changes_at_once_each_record_what_they_replaced() {
    use crate::application::{SettingsChange, SettingsOutcome};
    use crate::domain::{ReplyStyle, StyleRole};
    let fixture = Fixture::new();
    let person = caller("person", "style");
    for round in 0..8 {
        fixture.settings.records.lock().unwrap().clear();
        let (first, second) = if round % 2 == 0 {
            (ReplyStyle::Off, ReplyStyle::Plain)
        } else {
            (ReplyStyle::Plain, ReplyStyle::Off)
        };
        let set = |choice: ReplyStyle| {
            let service = fixture.service.clone();
            let person = person.clone();
            tokio::spawn(async move {
                service
                    .set_reply_style(&person, None, StyleRole::Thread, Some(choice))
                    .await
                    .unwrap()
            })
        };
        let (a, b) = tokio::join!(set(first), set(second));
        a.unwrap();
        b.unwrap();
        let befores: Vec<_> = fixture
            .settings
            .records
            .lock()
            .unwrap()
            .iter()
            .filter(|record| record.outcome == SettingsOutcome::Requested)
            .map(|record| match &record.change {
                SettingsChange::ReplyStyle { before, .. } => before.clone(),
                other => panic!("not a style change: {other:?}"),
            })
            .collect();
        let unique: std::collections::HashSet<_> =
            befores.iter().map(|before| format!("{before:?}")).collect();
        assert_eq!(unique.len(), befores.len(), "round {round}: {befores:?}");
        fixture
            .service
            .set_reply_style(&person, None, StyleRole::Thread, None)
            .await
            .unwrap();
    }
    fixture.service.shutdown().await.unwrap();
}

#[derive(Default)]
struct HeldBoxes(Mutex<HashSet<String>>);

impl crate::application::HomeBoxes for HeldBoxes {
    fn hold<'a>(
        &'a self,
        box_id: &'a crate::domain::PlaceBox,
    ) -> crate::application::ConversationFuture<'a, Option<crate::application::HomeBoxHold>> {
        let held = self.0.lock().unwrap().contains(box_id.as_str());
        Box::pin(async move { Ok(held.then(|| crate::application::HomeBoxHold::new(()))) })
    }
}

const HELD_BOX: &str = "0b9d2f3e-1c4a-4f6b-8a7d-2e5c9f1b3a40";
const OTHER_BOX: &str = "7a1e4c2d-9b3f-4e8a-b6c5-1d2f3a4b5c60";

fn home(box_id: &str, seed: u8) -> crate::domain::ChannelTwin {
    crate::domain::ChannelTwin::new(
        crate::domain::PlaceBox::new(box_id).unwrap(),
        ChannelId::from_random([seed; 10]),
    )
    .unwrap()
}

fn fixture_with_held() -> (Fixture, Arc<HeldBoxes>) {
    let boxes = Arc::new(HeldBoxes::default());
    boxes.0.lock().unwrap().insert(HELD_BOX.to_owned());
    let boxes_for_wiring = boxes.clone();
    let fixture = Fixture::built_with_wiring(
        ProviderSessionErasers::default(),
        None,
        |_| crate::infrastructure::in_process_environment().into(),
        crate::conversation_test_support::access_policy(),
        |_, _, wiring| {
            wiring.home_boxes = Some(boxes_for_wiring);
        },
    );
    (fixture, boxes)
}

fn placed(result: crate::application::PlacedChannel) -> crate::domain::ChannelPlace {
    result.place
}

#[tokio::test]
async fn a_channels_home_moves_only_from_the_version_read_and_only_to_a_held_box() {
    use crate::application::{ChannelError, HomeAt, SettingsChange, SettingsOutcome};
    let (fixture, boxes) = fixture_with_held();
    let made = fixture.channel("project", None).await;
    let who = caller("person", "home");
    assert_eq!(
        fixture
            .service
            .set_channel_home(&who, made.id(), 0, Some(home(OTHER_BOX, 1)))
            .await,
        Err(ChannelError::BoxNotFound)
    );
    assert_eq!(
        fixture
            .service
            .set_channel_home(&who, made.id(), 1, Some(home(HELD_BOX, 1)))
            .await,
        Err(ChannelError::PlaceChanged)
    );
    assert!(fixture.settings.records.lock().unwrap().is_empty());
    let first = placed(
        fixture
            .service
            .set_channel_home(&who, made.id(), 0, Some(home(HELD_BOX, 1)))
            .await
            .unwrap(),
    );
    assert_eq!(first.version(), 1);
    assert_eq!(first.home_twin(), Some(&home(HELD_BOX, 1)));
    boxes.0.lock().unwrap().insert(OTHER_BOX.to_owned());
    let second = placed(
        fixture
            .service
            .set_channel_home(&who, made.id(), 1, Some(home(HELD_BOX, 2)))
            .await
            .unwrap(),
    );
    assert_eq!(second.version(), 2);
    assert_eq!(second.twins(), [home(HELD_BOX, 2)]);
    let back = placed(
        fixture
            .service
            .set_channel_home(&who, made.id(), 2, None)
            .await
            .unwrap(),
    );
    assert_eq!((back.version(), back.home()), (3, None));
    assert_eq!(back.twins(), [home(HELD_BOX, 2)]);
    assert_eq!(
        fixture
            .service
            .set_channel_home(&who, made.id(), 2, None)
            .await,
        Err(ChannelError::PlaceChanged)
    );
    let listed = fixture.service.list_channels(&who).await.unwrap();
    assert_eq!(listed.places.get(made.id()), Some(&back));
    let records = fixture.settings.records.lock().unwrap().clone();
    assert_eq!(records.len(), 6);
    assert_eq!(
        records[2].change,
        SettingsChange::ChannelHome {
            channel: made.id().clone(),
            before: HomeAt {
                version: 1,
                home: Some(home(HELD_BOX, 1)),
            },
            after: HomeAt {
                version: 2,
                home: Some(home(HELD_BOX, 2)),
            },
        }
    );
    assert_eq!(
        fixture.settings.outcomes()[..2],
        [
            SettingsOutcome::Requested,
            SettingsOutcome::Applied {
                changed: true,
                coordinator: None,
            },
        ]
    );
    assert_eq!(
        fixture
            .service
            .set_channel_home(&caller("stranger", "home"), made.id(), 3, None)
            .await,
        Err(ChannelError::Forbidden)
    );
}

#[tokio::test]
async fn spec_noproject_002_no_project_has_no_settings_and_is_not_listed() {
    use crate::application::ChannelError;
    let (fixture, _) = fixture_with_held();
    let who = caller("person", "home");
    let none = ChannelId::default_channel();
    let listed = fixture.service.list_channels(&who).await.unwrap();
    assert!(listed.channels.is_empty() && listed.places.is_empty());
    assert_eq!(
        fixture
            .service
            .set_channel_home(&who, &none, 0, Some(home(HELD_BOX, 1)))
            .await,
        Err(ChannelError::Forbidden)
    );
    assert_eq!(
        fixture
            .service
            .set_channel_coordinator(&who, &none, false)
            .await,
        Err(ChannelError::Forbidden)
    );
    assert_eq!(
        fixture
            .service
            .channel_icon(&who, &none, |_| None::<()>)
            .await,
        Err(ChannelError::Forbidden)
    );
    assert_eq!(
        fixture.service.pack_channel_folder(&who, &none).await.err(),
        Some(ChannelError::Forbidden)
    );
    assert!(fixture.settings.records.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_home_is_never_moved_to_a_box_with_no_box_store_bound() {
    let fixture = Fixture::new();
    let made = fixture.channel("project", None).await;
    assert_eq!(
        fixture
            .service
            .set_channel_home(
                &caller("person", "home"),
                made.id(),
                0,
                Some(home(HELD_BOX, 1)),
            )
            .await,
        Err(crate::application::ChannelError::BoxNotFound)
    );
}

#[tokio::test]
async fn a_home_switch_is_recorded_before_and_after_and_an_audit_failure_blocks_it() {
    use crate::application::{ChannelError, SettingsOutcome};
    use std::sync::atomic::Ordering;
    let (fixture, _) = fixture_with_held();
    let made = fixture.channel("project", None).await;
    let who = caller("person", "home");
    fixture.settings.failing.store(true, Ordering::SeqCst);
    assert_eq!(
        fixture
            .service
            .set_channel_home(&who, made.id(), 0, Some(home(HELD_BOX, 1)))
            .await,
        Err(ChannelError::Unavailable)
    );
    fixture.settings.failing.store(false, Ordering::SeqCst);
    let listed = fixture.service.list_channels(&who).await.unwrap();
    assert_eq!(
        listed
            .places
            .get(made.id())
            .map_or(0, |place| place.version()),
        0
    );
    let file = fixture
        ._directory
        .path()
        .join("gateway")
        .join("channels.sqlite3");
    nessa_data::local::rusqlite::Connection::open(&file)
        .unwrap()
        .execute_batch(
            "CREATE TRIGGER refuse_places BEFORE INSERT ON channel_places \
             BEGIN SELECT RAISE(ABORT, 'refused'); END;",
        )
        .unwrap();
    assert_eq!(
        fixture
            .service
            .set_channel_home(&who, made.id(), 0, Some(home(HELD_BOX, 1)))
            .await,
        Err(ChannelError::Storage)
    );
    assert_eq!(
        fixture.settings.outcomes(),
        [SettingsOutcome::Requested, SettingsOutcome::Failed]
    );
}

struct NoTeams;

impl nessa_auth_ports::application::group_admin::GroupClosureReader for NoTeams {
    fn closure(
        &self,
        _: &nessa_auth_ports::domain::OrganizationId,
        _: &nessa_auth_ports::domain::PrincipalId,
    ) -> Result<
        nessa_auth_ports::application::group_admin::GroupClosure,
        nessa_auth_ports::application::ports::AccessError,
    > {
        Ok(nessa_auth_ports::application::group_admin::GroupClosure {
            revision: 1,
            groups: Vec::new(),
            stands_for: None,
        })
    }
}

#[derive(Default)]
struct SharesFor {
    shared: Mutex<Vec<String>>,
    channel_of: Mutex<std::collections::HashMap<String, String>>,
}

impl nessa_auth_ports::application::resource_shares::ShareRows for SharesFor {
    fn reaching(
        &self,
        _: &nessa_auth_ports::domain::OrganizationId,
        resource: nessa_auth_ports::application::resource_shares::SharedResource<'_>,
    ) -> Result<
        Vec<nessa_auth_ports::application::resource_shares::ShareRow>,
        nessa_auth_ports::application::ports::AccessError,
    > {
        let shared = self.shared.lock().unwrap();
        let channel = self.channel_of.lock().unwrap().get(resource.id).cloned();
        Ok(shared
            .iter()
            .filter(|id| id.as_str() == resource.id || Some(id.as_str()) == channel.as_deref())
            .map(
                |_| nessa_auth_ports::application::resource_shares::ShareRow {
                    subject: nessa_auth_ports::domain::OwnerRef::Person(
                        nessa_auth_ports::domain::PrincipalId::new("kai").unwrap(),
                    ),
                    role: nessa_auth_ports::application::resource_shares::ShareRole::Read,
                    ends_at_ms: None,
                },
            )
            .collect())
    }
}

async fn said_in(fixture: &Fixture, channel: &Channel, request: &str) -> ConversationId {
    let id = new_id();
    fixture
        .service
        .create(
            id.clone(),
            caller("person", request),
            RequestedConversation {
                channel: Some(channel.id().clone()),
                ..RequestedConversation::default()
            },
        )
        .await
        .unwrap();
    fixture
        .service
        .submit(
            id.clone(),
            caller("person", &format!("{request}-say")),
            "say".to_owned(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: "hello".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    id
}

async fn kai_sees(fixture: &Fixture, channel: &Channel) -> Vec<String> {
    let mut seen: Vec<String> = fixture
        .service
        .shared_chats(&caller("kai", "chats"), channel.id().as_str())
        .await
        .unwrap()
        .chats
        .into_iter()
        .map(|entry| entry.conversation_id)
        .collect();
    seen.sort();
    seen
}

#[tokio::test]
async fn a_projects_chats_are_listed_to_a_person_only_as_each_ones_share_reaches_them() {
    let shares = Arc::new(SharesFor::default());
    let policy = crate::infrastructure::CedarConversationAccessPolicy::new()
        .unwrap()
        .with_groups(Arc::new(NoTeams))
        .with_shares(shares.clone());
    let fixture = Fixture::with_policy(Arc::new(policy));
    let channel = fixture.channel("project", None).await;
    let first = said_in(&fixture, &channel, "first").await;
    let second = said_in(&fixture, &channel, "second").await;
    for id in [&first, &second] {
        shares
            .channel_of
            .lock()
            .unwrap()
            .insert(id.to_string(), channel.id().as_str().to_owned());
    }
    let mut both = vec![first.to_string(), second.to_string()];
    both.sort();
    tokio::time::timeout(std::time::Duration::from_secs(3), async {
        loop {
            let listed = fixture
                .service
                .shared_chats(&caller("person", "chats"), channel.id().as_str())
                .await
                .unwrap();
            if listed.chats.len() == 2 {
                assert!(listed.complete);
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the owner reads both chats of their project");

    assert!(
        kai_sees(&fixture, &channel).await.is_empty(),
        "nothing is shared"
    );
    shares.shared.lock().unwrap().push(first.to_string());
    assert_eq!(
        kai_sees(&fixture, &channel).await,
        vec![first.to_string()],
        "a share of one chat reaches that chat and not its project's other one"
    );
    shares
        .shared
        .lock()
        .unwrap()
        .push(channel.id().as_str().to_owned());
    assert_eq!(
        kai_sees(&fixture, &channel).await,
        both,
        "a project share reaches every chat"
    );
    shares.shared.lock().unwrap().clear();
    assert!(
        kai_sees(&fixture, &channel).await.is_empty(),
        "a stopped share lists none"
    );
    assert!(fixture
        .service
        .shared_chats(&caller("kai", "chats"), "not-a-project")
        .await
        .unwrap()
        .chats
        .is_empty());
}

#[tokio::test]
async fn spec_projdef_001_the_owner_sets_a_projects_agent_and_model_for_new_chats() {
    let fixture = Fixture::new();
    let made = fixture.channel("request-1", None).await;
    let model = ConversationModelId::new("claude-default").unwrap();
    let changed = fixture
        .service
        .set_channel_defaults(
            &caller("person", "defaults"),
            made.id(),
            AgentId::CLAUDE,
            model.clone(),
        )
        .await
        .unwrap();
    assert_eq!(changed.defaults().agent, AgentId::CLAUDE);
    assert_eq!(changed.defaults().model, model);
    assert_eq!(changed.defaults().mode, made.defaults().mode);
    let listed = fixture
        .service
        .list_channels(&caller("person", "list"))
        .await
        .unwrap();
    let kept = listed
        .channels
        .iter()
        .find(|each| each.id() == made.id())
        .unwrap();
    assert_eq!(kept.defaults(), changed.defaults());

    fixture.asked();
    fixture
        .service
        .create(
            new_id(),
            caller("person", "create"),
            RequestedConversation {
                channel: Some(made.id().clone()),
                ..RequestedConversation::default()
            },
        )
        .await
        .unwrap();
    let asked = fixture.asked();
    assert!(!asked.is_empty());
    assert!(asked
        .iter()
        .all(|each| each.0 == AgentId::CLAUDE && each.1 == "claude-default"));
}

#[tokio::test]
async fn spec_projdef_001_an_agent_this_gateway_does_not_offer_is_refused_and_nothing_is_kept() {
    use crate::application::ChannelError;
    let fixture = Fixture::new();
    let made = fixture.channel("request-1", None).await;
    assert_eq!(
        fixture
            .service
            .set_channel_defaults(
                &caller("person", "defaults"),
                made.id(),
                AgentId::OPENCODE,
                ConversationModelId::new("some-model").unwrap(),
            )
            .await,
        Err(ChannelError::InvalidInput)
    );
    assert!(fixture.settings.records.lock().unwrap().is_empty());
}

#[tokio::test]
async fn spec_projdef_002_each_change_is_audited_and_only_the_owner_of_a_made_project_may() {
    use crate::application::{ChannelError, SettingsChange, SettingsOutcome};
    let fixture = Fixture::new();
    let made = fixture.channel("request-1", None).await;
    let model = ConversationModelId::new("claude-default").unwrap();
    for (who, id) in [
        ("person", ChannelId::default_channel()),
        ("other", made.id().clone()),
        ("person", ChannelId::from_random([9; 10])),
    ] {
        assert_eq!(
            fixture
                .service
                .set_channel_defaults(
                    &caller(who, "defaults"),
                    &id,
                    AgentId::CLAUDE,
                    model.clone()
                )
                .await,
            Err(ChannelError::Forbidden),
            "{who} changed {id:?}"
        );
    }
    let same = fixture
        .service
        .set_channel_defaults(
            &caller("person", "same"),
            made.id(),
            made.defaults().agent,
            made.defaults().model.clone(),
        )
        .await
        .unwrap();
    assert_eq!(same, made);
    assert!(fixture.settings.records.lock().unwrap().is_empty());

    fixture
        .service
        .set_channel_defaults(
            &caller("person", "defaults"),
            made.id(),
            AgentId::CLAUDE,
            model.clone(),
        )
        .await
        .unwrap();
    let records = fixture.settings.records.lock().unwrap().clone();
    assert_eq!(records.len(), 2);
    assert_eq!(records[0].caller, caller("person", "defaults"));
    assert_eq!(
        records[0].change,
        SettingsChange::ChannelDefaults {
            channel: made.id().clone(),
            before: made.defaults().clone(),
            after: crate::domain::ChannelDefaults {
                agent: AgentId::CLAUDE,
                model,
                mode: made.defaults().mode,
            },
        }
    );
    assert_eq!(fixture.settings.outcomes()[0], SettingsOutcome::Requested);
    assert!(matches!(
        fixture.settings.outcomes()[1],
        SettingsOutcome::Applied { .. }
    ));
}

#[tokio::test]
async fn spec_plugin_016_an_apps_project_chats_count_as_its_own_work() {
    let fixture = Fixture::new();
    let app = PrincipalId::new("app:person:notes").unwrap();
    let project = fixture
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
        .unwrap();
    fixture
        .service
        .create(
            new_id(),
            caller("person", "own"),
            RequestedConversation::default(),
        )
        .await
        .unwrap();
    for name in ["first", "second"] {
        fixture
            .service
            .create(
                new_id(),
                caller(app.as_str(), name),
                RequestedConversation {
                    channel: Some(project.id().clone()),
                    ..RequestedConversation::default()
                },
            )
            .await
            .unwrap();
    }
    let activity = fixture
        .service
        .principal_activity(&caller(app.as_str(), "activity"))
        .await
        .unwrap();
    assert_eq!(activity.kept, 2);
    let other = fixture
        .service
        .principal_activity(&caller("app:person:tasks", "activity"))
        .await
        .unwrap();
    assert_eq!(other.kept, 0);
}

#[tokio::test]
async fn spec_plugin_016_an_app_starts_and_acts_on_a_chat_in_its_own_project() {
    let fixture = Fixture::new();
    let app = PrincipalId::new("app:person:notes").unwrap();
    let project = fixture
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
        .unwrap();
    let id = new_id();
    fixture
        .service
        .create(
            id.clone(),
            caller(app.as_str(), "create"),
            RequestedConversation {
                channel: Some(project.id().clone()),
                ..RequestedConversation::default()
            },
        )
        .await
        .unwrap();
    fixture
        .service
        .submit(
            id.clone(),
            caller(app.as_str(), "say"),
            "say".to_owned(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: "hello".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    fixture
        .service
        .read(id.clone(), caller(app.as_str(), "read"))
        .await
        .unwrap();
    fixture
        .service
        .read(id.clone(), caller("person", "read"))
        .await
        .unwrap();
    assert!(matches!(
        fixture
            .service
            .read(id.clone(), caller("app:person:tasks", "read"))
            .await,
        Err(ConversationError::NotFound)
    ));
    assert!(matches!(
        fixture
            .service
            .create(
                new_id(),
                caller("app:person:tasks", "create"),
                RequestedConversation {
                    channel: Some(project.id().clone()),
                    ..RequestedConversation::default()
                },
            )
            .await,
        Err(ConversationError::ChannelNotFound)
    ));
}

#[tokio::test]
async fn spec_plugin_016_an_app_cannot_act_on_a_chat_outside_its_project() {
    let fixture = Fixture::new();
    let plain = fixture.channel("request-1", None).await;
    let id = new_id();
    fixture
        .service
        .create(
            id.clone(),
            caller("person", "create"),
            RequestedConversation {
                channel: Some(plain.id().clone()),
                ..RequestedConversation::default()
            },
        )
        .await
        .unwrap();
    assert!(matches!(
        fixture
            .service
            .read(id, caller("app:person:notes", "read"))
            .await,
        Err(ConversationError::NotFound)
    ));
}

struct AppKeeps(u64);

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

async fn app_project(fixture: &Fixture, app: &PrincipalId) -> Channel {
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

async fn create_in(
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

struct InstalledIn(ChannelId);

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

#[tokio::test]
async fn spec_plugin_016_a_workflows_step_the_app_began_counts_as_its_work() {
    let fixture = Fixture::new();
    let app = PrincipalId::new("app:person:notes").unwrap();
    let project = app_project(&fixture, &app).await;
    fixture.service.shutdown().await.unwrap();
    let fixture = fixture.restarted_with_wiring(|_, _, wiring| {
        wiring.principal_admission = Some(Arc::new(AppKeeps(1)));
        wiring.app_holdings = Some(Arc::new(InstalledIn(project.id().clone())));
    });
    let step = new_id();
    let asked = RequestedConversation {
        begun_by: Some(app.clone()),
        ..RequestedConversation::default()
    };
    let by_a_workflow = ConversationCaller {
        surface_id: "workflow:refunds".into(),
        ..caller("person", "open")
    };
    let made = fixture.service.create(step.clone(), by_a_workflow, asked);
    made.await.unwrap();
    let kept = fixture.service.channel_id_of(&step).await.unwrap();
    assert_eq!(kept.as_ref(), Some(project.id()));
    let activity = caller(app.as_str(), "activity");
    let activity = fixture.service.principal_activity(&activity).await.unwrap();
    assert_eq!(activity.kept, 1);
    assert!(matches!(
        create_in(&fixture, app.as_str(), Some(&project)).await,
        Err(ConversationError::PrincipalLimitReached)
    ));
}

#[tokio::test]
async fn spec_plugin_016_chats_in_an_apps_project_count_toward_what_the_app_may_keep() {
    let fixture = Fixture::with_wiring(|_, _, wiring| {
        wiring.principal_admission = Some(Arc::new(AppKeeps(2)));
    });
    let app = PrincipalId::new("app:person:notes").unwrap();
    let project = app_project(&fixture, &app).await;
    let by_app = create_in(&fixture, app.as_str(), Some(&project))
        .await
        .unwrap();
    create_in(&fixture, "person", None).await.unwrap();
    assert_eq!(
        fixture
            .service
            .principal_activity(&caller(app.as_str(), "activity"))
            .await
            .unwrap(),
        crate::application::PrincipalActivity { kept: 1, busy: 0 }
    );
    create_in(&fixture, "person", Some(&project)).await.unwrap();
    for channel in [Some(&project), None] {
        assert!(matches!(
            create_in(&fixture, app.as_str(), channel).await,
            Err(ConversationError::PrincipalLimitReached)
        ));
    }
    assert_eq!(
        fixture
            .service
            .principal_activity(&caller(app.as_str(), "activity"))
            .await
            .unwrap()
            .kept,
        2
    );
    let erasing = caller(app.as_str(), "erase");
    fixture.service.fence_principal(&erasing).await;
    assert_eq!(fixture.service.delete_principal(&erasing).await.unwrap(), 0);
    fixture
        .service
        .read(by_app, caller("person", "read"))
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_plugin_016_work_a_restart_left_in_an_apps_project_chat_is_counted_and_stopped() {
    use nessa_agent_ports::agent_execution::providers::{
        CleanupReport, CloseOutcome, ExecutionReport, ObservationFailure, ObservationFailureCause,
        ProviderExecutionReply, ProviderSessionState,
    };
    let backoff = crate::application::FailureBackoff {
        first: std::time::Duration::ZERO,
        most: std::time::Duration::ZERO,
        attempts: 8,
    };
    let fixture = Fixture::with_wiring(|_, metadata, wiring| {
        wiring.unfinished_turns = Some(crate::application::UnfinishedTurnsWiring {
            marks: metadata.clone(),
            backoff,
        });
        wiring.principal_admission = Some(Arc::new(AppKeeps(10)));
    });
    let app = PrincipalId::new("app:person:notes").unwrap();
    let project = app_project(&fixture, &app).await;
    let id = create_in(&fixture, app.as_str(), Some(&project))
        .await
        .unwrap();
    let error = nessa_agent_ports::agent_execution::agents::AgentError::Deadline;
    *fixture.source.factory.execution_reply.lock().unwrap() =
        Some(ProviderExecutionReply::Finished(ExecutionReport::new(
            Some(Err(error.clone())),
            None,
            ProviderSessionState::CleanupReported(CleanupReport::confirmed(CloseOutcome {
                forced: false,
            })),
        )));
    *fixture
        .source
        .factory
        .execution_observation_failure
        .lock()
        .unwrap() = Some(ObservationFailure::new(
        error,
        ObservationFailureCause::ExecutionFailed,
    ));
    fixture
        .service
        .submit(
            id.clone(),
            caller(app.as_str(), "work"),
            "work".to_owned(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: "Refactor the parser".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    let owed = |fixture: &Fixture| {
        let metadata = fixture.metadata.clone();
        let id = id.clone();
        async move {
            crate::application::UnfinishedTurns::marked(metadata.as_ref())
                .await
                .unwrap()
                .iter()
                .any(|mark| mark.conversation_id == id && mark.failures > 0)
        }
    };
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while !owed(&fixture).await {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the failed turn is owed a retry");
    fixture.service.shutdown().await.unwrap();

    let fixture = fixture.restarted_with_wiring(|_, metadata, wiring| {
        wiring.unfinished_turns = Some(crate::application::UnfinishedTurnsWiring {
            marks: metadata.clone(),
            backoff,
        });
        wiring.principal_admission = Some(Arc::new(AppKeeps(10)));
    });
    let watching = caller(app.as_str(), "activity");
    let activity = || fixture.service.principal_activity(&watching);
    assert_eq!(
        activity().await.unwrap(),
        crate::application::PrincipalActivity { kept: 1, busy: 1 }
    );
    assert_eq!(
        fixture
            .service
            .stop_principal(&caller(app.as_str(), "stop"))
            .await
            .unwrap(),
        1
    );
    assert_eq!(activity().await.unwrap().busy, 0);
    assert!(!owed(&fixture).await);
    fixture
        .service
        .read(id, caller("person", "read"))
        .await
        .unwrap();
}

#[tokio::test]
async fn spec_plugin_016_work_the_person_starts_in_an_apps_project_after_its_gate_is_seeded_is_counted_and_stopped(
) {
    use nessa_agent_ports::agent_execution::providers::{
        CleanupReport, CloseOutcome, ExecutionReport, ObservationFailure, ObservationFailureCause,
        ProviderExecutionReply, ProviderSessionState,
    };
    let backoff = crate::application::FailureBackoff {
        first: std::time::Duration::from_secs(3600),
        most: std::time::Duration::from_secs(3600),
        attempts: 8,
    };
    let fixture = Fixture::with_wiring(|_, metadata, wiring| {
        wiring.unfinished_turns = Some(crate::application::UnfinishedTurnsWiring {
            marks: metadata.clone(),
            backoff,
        });
        wiring.principal_admission = Some(Arc::new(AppKeeps(10)));
    });
    let app = PrincipalId::new("app:person:notes").unwrap();
    let project = app_project(&fixture, &app).await;
    let watching = caller(app.as_str(), "activity");
    assert_eq!(
        fixture
            .service
            .principal_activity(&watching)
            .await
            .unwrap()
            .busy,
        0
    );
    let id = create_in(&fixture, "person", Some(&project)).await.unwrap();
    let error = nessa_agent_ports::agent_execution::agents::AgentError::Deadline;
    *fixture.source.factory.execution_reply.lock().unwrap() =
        Some(ProviderExecutionReply::Finished(ExecutionReport::new(
            Some(Err(error.clone())),
            None,
            ProviderSessionState::CleanupReported(CleanupReport::confirmed(CloseOutcome {
                forced: false,
            })),
        )));
    *fixture
        .source
        .factory
        .execution_observation_failure
        .lock()
        .unwrap() = Some(ObservationFailure::new(
        error,
        ObservationFailureCause::ExecutionFailed,
    ));
    fixture
        .service
        .submit(
            id.clone(),
            caller("person", "work"),
            "work".to_owned(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: "Refactor the parser".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    let owed = |fixture: &Fixture| {
        let metadata = fixture.metadata.clone();
        let id = id.clone();
        async move {
            crate::application::UnfinishedTurns::marked(metadata.as_ref())
                .await
                .unwrap()
                .iter()
                .any(|mark| mark.conversation_id == id && mark.failures > 0)
        }
    };
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while !owed(&fixture).await {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the failed turn is owed a retry");
    assert_eq!(
        fixture
            .service
            .principal_activity(&watching)
            .await
            .unwrap()
            .busy,
        1
    );
    assert_eq!(
        fixture
            .service
            .stop_principal(&caller(app.as_str(), "stop"))
            .await
            .unwrap(),
        1
    );
}

#[tokio::test]
async fn spec_plugin_011_deleting_an_apps_project_removes_it_and_only_its_chats() {
    let mut erasers = ProviderSessionErasers::default();
    erasers.register(AgentId::CODEX, Arc::new(Erased));
    let fixture = Fixture::with_erasers(erasers);
    let app = PrincipalId::new("app:person:notes").unwrap();
    let project = fixture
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
        .unwrap();
    let other = fixture.channel("request-2", None).await;
    let in_project = |channel: &Channel| RequestedConversation {
        channel: Some(channel.id().clone()),
        ..RequestedConversation::default()
    };
    let (by_app, by_person, elsewhere) = (new_id(), new_id(), new_id());
    for (id, who, channel) in [
        (&by_app, app.as_str(), &project),
        (&by_person, "person", &project),
        (&elsewhere, "person", &other),
    ] {
        fixture
            .service
            .create(id.clone(), caller(who, "create"), in_project(channel))
            .await
            .unwrap();
    }
    let store = fixture.artifact_store.clone();
    for (index, chat) in [&by_app, &by_person, &elsewhere].into_iter().enumerate() {
        let record = crate::application::load_conversation(fixture.metadata.as_ref(), chat)
            .await
            .unwrap()
            .unwrap();
        crate::conversation_test_support::publish_named(&store, &record, index as u8 + 1).await;
    }
    assert!(matches!(
        fixture
            .service
            .delete_app_project(
                caller("person", "uninstall"),
                project.id(),
                &PrincipalId::new("app:person:tasks").unwrap(),
            )
            .await,
        Err(ConversationError::RequestConflict)
    ));
    assert!(matches!(
        fixture
            .service
            .delete_app_project(caller("someone-else", "uninstall"), project.id(), &app)
            .await,
        Ok(0)
    ));
    assert!(fixture.folders.gone.lock().unwrap().is_empty());
    assert_eq!(
        fixture
            .service
            .delete_app_project(caller("person", "uninstall"), project.id(), &app)
            .await
            .unwrap(),
        2
    );
    for gone in [&by_app, &by_person] {
        assert!(fixture
            .service
            .read(gone.clone(), caller("person", "read"))
            .await
            .is_err());
    }
    fixture
        .service
        .read(elsewhere.clone(), caller("person", "read"))
        .await
        .unwrap();
    let mut left = Vec::new();
    for index in 1..=3 {
        let id = nessa_agent_ports::agent_execution::sessions::ArtifactId::from_bytes([index; 16]);
        left.push(store.artifact(id).await.unwrap().is_some());
    }
    assert_eq!(
        left,
        [false, false, true],
        "the project's artifacts go with it and no others"
    );
    assert!(fixture
        .service
        .channel_for_creation(&caller("person", "x"), Some(project.id()))
        .await
        .is_err());
    assert!(fixture.folders.is_gone(
        &ChannelPath::new(PathBuf::from(absolute(&format!(
            "/data/channels/{}",
            project.id()
        ))))
        .unwrap()
    ));
    assert_eq!(
        fixture
            .service
            .delete_app_project(caller("person", "uninstall"), project.id(), &app)
            .await
            .unwrap(),
        0
    );
}

#[tokio::test]
async fn spec_plugin_003_an_apps_issue_lead_is_the_persons_chat_made_for_the_app() {
    let mut erasers = ProviderSessionErasers::default();
    erasers.register(AgentId::CODEX, Arc::new(Erased));
    let fixture = Fixture::with_erasers(erasers);
    let app = PrincipalId::new("app:person:notes").unwrap();
    let project = app_project(&fixture, &app).await;
    let lead = new_id();
    let store = fixture.service.commands().expect("the creation store");
    fixture
        .service
        .create_command(
            store,
            lead.clone(),
            caller(app.as_str(), "issue-lead-start"),
            RequestedConversation {
                approval_mode: Some(ConversationApprovalMode::Auto),
                channel: Some(project.id().clone()),
                ..RequestedConversation::default()
            },
        )
        .await
        .unwrap();
    let stored =
        super::super::super::load_conversation(fixture.service.inner.metadata.as_ref(), &lead)
            .await
            .unwrap()
            .expect("the lead is kept");
    assert_eq!(stored.owner(), &caller("person", "x").owner());
    assert_eq!(stored.made_for(), Some(&app));
    fixture
        .service
        .read(lead.clone(), caller("person", "open"))
        .await
        .unwrap();
    assert_eq!(
        fixture
            .service
            .principal_activity(&caller(app.as_str(), "activity"))
            .await
            .unwrap()
            .kept,
        1
    );
    assert!(fixture
        .service
        .delete(lead.clone(), caller(app.as_str(), "issue-lead-delete"))
        .await
        .is_err());
    fixture
        .service
        .read(lead.clone(), caller("person", "open"))
        .await
        .unwrap();
    assert_eq!(
        fixture
            .service
            .delete_app_project(caller("person", "uninstall"), project.id(), &app)
            .await
            .unwrap(),
        1
    );
    assert!(fixture
        .service
        .read(lead, caller("person", "open"))
        .await
        .is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn spec_plugin_003_a_governed_apps_issue_lead_starts_before_its_gate_and_not_once_fenced() {
    use nessa_agent_ports::agent_execution::commands::CreationFailure;
    let fixture = Fixture::with_wiring(|_, _, wiring| {
        wiring.principal_admission = Some(Arc::new(AppKeeps(10)));
    });
    let app = PrincipalId::new("app:person:notes").unwrap();
    let project = app_project(&fixture, &app).await;
    let requested = || RequestedConversation {
        approval_mode: Some(ConversationApprovalMode::Auto),
        channel: Some(project.id().clone()),
        ..RequestedConversation::default()
    };
    let filed = std::sync::atomic::AtomicUsize::new(0);
    let file = || async {
        filed.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    };
    let start = |lead: &ConversationId| caller(app.as_str(), &format!("issue-lead-start-{lead}"));
    let within = std::time::Duration::from_secs(10);
    let lead = new_id();
    let late = new_id();

    tokio::time::timeout(
        within,
        fixture.service.create_then_while_unfenced(
            lead.clone(),
            start(&lead),
            requested(),
            &caller(app.as_str(), "issue-1"),
            file(),
        ),
    )
    .await
    .expect("the issue is not held behind its own lead's gate")
    .unwrap()
    .unwrap();
    assert_eq!(filed.load(std::sync::atomic::Ordering::SeqCst), 1);
    let stored =
        super::super::super::load_conversation(fixture.service.inner.metadata.as_ref(), &lead)
            .await
            .unwrap()
            .expect("the lead is kept");
    assert_eq!(stored.made_for(), Some(&app));

    fixture
        .service
        .fence_principal(&caller(app.as_str(), "erase"))
        .await;
    assert!(matches!(
        tokio::time::timeout(
            within,
            fixture.service.create_then_while_unfenced(
                late.clone(),
                start(&late),
                requested(),
                &caller(app.as_str(), "issue-2"),
                file(),
            ),
        )
        .await
        .unwrap(),
        Err(CreationFailure::Target(ConversationError::PrincipalFenced))
    ));
    assert!(matches!(
        tokio::time::timeout(
            within,
            fixture.service.create_then_while_unfenced(
                lead.clone(),
                start(&lead),
                requested(),
                &caller(app.as_str(), "issue-3"),
                file(),
            ),
        )
        .await
        .unwrap(),
        Ok(Err(ConversationError::PrincipalFenced))
    ));
    assert_eq!(filed.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert!(
        super::super::super::load_conversation(fixture.service.inner.metadata.as_ref(), &late)
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn spec_plugin_011_a_made_folder_that_stays_is_let_go_on_the_retry() {
    let mut erasers = ProviderSessionErasers::default();
    erasers.register(AgentId::CODEX, Arc::new(Erased));
    let fixture = Fixture::with_erasers(erasers);
    let app = PrincipalId::new("app:person:notes").unwrap();
    let project = fixture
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
        .unwrap();
    let folder = ChannelPath::new(PathBuf::from(absolute(&format!(
        "/data/channels/{}",
        project.id()
    ))))
    .unwrap();
    fixture
        .folders
        .holding
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(matches!(
        fixture
            .service
            .delete_app_project(caller("person", "uninstall"), project.id(), &app)
            .await,
        Err(ConversationError::Unavailable)
    ));
    assert!(!fixture.folders.is_gone(&folder));
    assert!(fixture
        .service
        .channel_for_creation(&caller("person", "x"), Some(project.id()))
        .await
        .is_err());
    fixture
        .folders
        .holding
        .store(false, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(
        fixture
            .service
            .delete_app_project(caller("person", "uninstall"), project.id(), &app)
            .await
            .unwrap(),
        0
    );
    assert!(fixture.folders.is_gone(&folder));
}

#[tokio::test]
async fn spec_plugin_011_a_placement_a_failed_create_left_does_not_hold_the_project() {
    let fixture = Fixture::new();
    let app = PrincipalId::new("app:person:notes").unwrap();
    let project = fixture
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
        .unwrap();
    fixture
        .service
        .place_in_channel(&new_id(), Some(&project))
        .await
        .unwrap();
    assert_eq!(
        fixture
            .service
            .delete_app_project(caller("person", "uninstall"), project.id(), &app)
            .await
            .unwrap(),
        0
    );
    assert!(fixture
        .service
        .channel_for_creation(&caller("person", "x"), Some(project.id()))
        .await
        .is_err());
}

struct Erased;

impl crate::application::ProviderSessionEraser for Erased {
    fn erase(
        &self,
        _session: nessa_agent_domain::agent_execution::sessions::ExecutionSessionId,
    ) -> ConversationFuture<'_, ProviderSessionErasure> {
        Box::pin(async { Ok(ProviderSessionErasure::Deleted) })
    }
    fn erase_in(
        &self,
        _session: nessa_agent_domain::agent_execution::sessions::ExecutionSessionId,
        _place: AgentPlace,
    ) -> ConversationFuture<'_, ProviderSessionErasure> {
        Box::pin(async { Ok(ProviderSessionErasure::Deleted) })
    }
    fn cleanup_outstanding(&self) -> bool {
        false
    }
}

#[tokio::test]
async fn spec_plugin_011_a_project_whose_chats_are_not_yet_erased_stays_for_a_retry() {
    let fixture = Fixture::new();
    let app = PrincipalId::new("app:person:notes").unwrap();
    let project = fixture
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
        .unwrap();
    fixture
        .service
        .create(
            new_id(),
            caller(app.as_str(), "create"),
            RequestedConversation {
                channel: Some(project.id().clone()),
                ..RequestedConversation::default()
            },
        )
        .await
        .unwrap();
    assert!(matches!(
        fixture
            .service
            .delete_app_project(caller("person", "uninstall"), project.id(), &app)
            .await,
        Err(ConversationError::Unavailable)
    ));
    fixture
        .service
        .channel_for_creation(&caller("person", "x"), Some(project.id()))
        .await
        .unwrap();
}

#[tokio::test]
async fn spec_plugin_011_deleting_an_apps_project_clears_its_rules_and_decisions() {
    use crate::application::{
        ConversationSummaries, HelperSettingsChange, HelperSettingsKey, RuleChangeOp,
        RuleChangeRequest,
    };

    let mut erasers = ProviderSessionErasers::default();
    erasers.register(AgentId::CODEX, Arc::new(Erased));
    let fixture = Fixture::with_erasers(erasers);
    let org = OrganizationId::new("org").unwrap();
    let person = PrincipalId::new("person").unwrap();
    let app = PrincipalId::new("app:person:notes").unwrap();
    let project = fixture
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
        .unwrap();
    let other = fixture.channel("request-2", None).await;
    let chat = new_id();
    fixture
        .service
        .create(
            chat.clone(),
            caller(app.as_str(), "create"),
            RequestedConversation {
                channel: Some(project.id().clone()),
                ..RequestedConversation::default()
            },
        )
        .await
        .unwrap();

    for (project_id, text) in [
        (project.id().as_str(), "Keep notes sorted by date"),
        (other.id().as_str(), "Keep other project rule"),
        (ChannelId::DEFAULT, "Keep default project rule"),
    ] {
        fixture
            .service
            .change_rule(
                caller("person", "rule-confirm"),
                RuleChangeRequest {
                    project_id: project_id.to_owned(),
                    op: RuleChangeOp::Confirm,
                    rule_id: None,
                    proposal_id: None,
                    base_rev: None,
                    text: Some(text.to_owned()),
                    source: None,
                },
            )
            .await
            .unwrap();
    }
    fixture
        .service
        .change_rule(
            caller("person", "rule-propose"),
            RuleChangeRequest {
                project_id: project.id().as_str().to_owned(),
                op: RuleChangeOp::Propose,
                rule_id: None,
                proposal_id: None,
                base_rev: None,
                text: Some("Proposed note format".to_owned()),
                source: None,
            },
        )
        .await
        .unwrap();
    fixture
        .service
        .set_helper_settings(
            caller("person", "helper-set"),
            Some(project.id().as_str().to_owned()),
            HelperSettingsChange::Set {
                key: HelperSettingsKey::RuleQuestions,
                value: false,
            },
            1,
        )
        .await
        .unwrap();

    assert!(matches!(
        fixture
            .service
            .delete_app_project(
                caller("person", "uninstall"),
                &ChannelId::default_channel(),
                &app,
            )
            .await,
        Err(ConversationError::RequestConflict)
    ));
    assert_eq!(
        fixture
            .service
            .delete_app_project(caller("person", "uninstall"), project.id(), &app)
            .await
            .unwrap(),
        1
    );

    let rules_after = ConversationSummaries::list_project_rules(
        fixture.metadata.as_ref(),
        &org,
        project.id().as_str(),
        "",
        true,
        true,
    )
    .await
    .unwrap();
    assert!(rules_after.is_empty());
    let proposals_after = ConversationSummaries::list_project_rule_proposals(
        fixture.metadata.as_ref(),
        &org,
        Some(project.id().as_str()),
        person.as_str(),
    )
    .await
    .unwrap();
    assert!(proposals_after.is_empty());
    let helper_after = ConversationSummaries::helper_settings(
        fixture.metadata.as_ref(),
        &org,
        &person,
        Some(project.id().as_str()),
    )
    .await
    .unwrap();
    assert_eq!(helper_after.rev, 1);
    assert!(helper_after.own.is_none());
    assert!(helper_after.defaults.rule_questions);

    let other_rules = ConversationSummaries::list_project_rules(
        fixture.metadata.as_ref(),
        &org,
        other.id().as_str(),
        "",
        true,
        true,
    )
    .await
    .unwrap();
    assert_eq!(other_rules.len(), 1);
    let default_rules = ConversationSummaries::list_project_rules(
        fixture.metadata.as_ref(),
        &org,
        ChannelId::DEFAULT,
        person.as_str(),
        true,
        true,
    )
    .await
    .unwrap();
    assert_eq!(default_rules.len(), 1);
}

#[cfg(unix)]
#[tokio::test]
async fn spec_plugin_010_an_app_saves_an_artifact_for_the_person_in_a_chat_made_for_it() {
    let held = nessa_attachments::test_support::Fixture::new(
        nessa_attachments::application::AttachmentLimits::default(),
    );
    let fixture = Fixture::holding(Arc::new(crate::attachments::ConversationHolds::new(
        held.service.clone(),
        held.reads(),
    )));
    let app = PrincipalId::new("app:person:notes").unwrap();
    let app_id = || nessa_types::app_identity::ExtensionAppId::new("notes").unwrap();
    let save = |person: &str, content: &[u8]| crate::application::AppArtifactSave {
        app: app_id(),
        person: PrincipalId::new(person).unwrap(),
        name: "Cells study sheet.md".into(),
        media_type: "text/markdown".into(),
        content: content.to_vec(),
    };
    let project = app_project(&fixture, &app).await;
    let chat = create_in(&fixture, app.as_str(), Some(&project))
        .await
        .unwrap();
    held.ownership.give(&chat.to_string(), "org", "person");

    let written = fixture
        .service
        .save_for_app(
            chat.clone(),
            caller(app.as_str(), "save-1"),
            save("person", b"# Cells\n"),
        )
        .await
        .unwrap();
    assert_eq!(written.version, 1);
    let again = nessa_artifacts::application::Written {
        added: false,
        ..written.clone()
    };
    let list = fixture
        .service
        .list(caller("person", "list"), false)
        .await
        .unwrap();
    assert_eq!(list.conversations.len(), 1);
    assert_eq!(list.conversations[0].conversation_id, chat.to_string());
    assert_eq!(
        list.conversations[0].title.as_deref(),
        Some("Cells study sheet.md")
    );
    let listing = fixture
        .artifacts
        .artifact_versions(
            &nessa_chat_artifacts::ArtifactReach::Chat(
                chat.clone(),
                nessa_chat_artifacts::CommentReader::Checked,
            ),
            &nessa_chat_ports::ChatCaller::from(&caller("person", "read")),
            &written.id,
        )
        .await
        .unwrap();
    assert_eq!(listing.versions.len(), 1);
    let record = &listing.versions[0];
    assert_eq!(
        record.source,
        nessa_agent_ports::agent_execution::sessions::ArtifactSource::App { app: app_id() }
    );
    assert_eq!(record.author.principal_id(), "person");
    assert_eq!(record.file.media_type().as_str(), "text/markdown");
    assert_eq!(record.file.size(), 8);
    assert_eq!(
        fixture
            .service
            .save_for_app(
                chat.clone(),
                caller(app.as_str(), "save-1"),
                save("person", b"# Cells\n")
            )
            .await
            .unwrap(),
        again
    );

    crate::application::ConversationSummaries::erase(fixture.metadata.as_ref(), &chat)
        .await
        .unwrap();
    for title in ["Cells study sheet.md", "Renamed"] {
        assert_eq!(
            fixture
                .service
                .save_for_app(
                    chat.clone(),
                    caller(app.as_str(), "save-1"),
                    save("person", b"# Cells\n"),
                )
                .await
                .unwrap(),
            again
        );
        let listed = fixture
            .service
            .list(caller("person", "list-again"), false)
            .await
            .unwrap();
        assert_eq!(listed.conversations[0].title.as_deref(), Some(title));
        fixture
            .service
            .rename(
                chat.clone(),
                caller("person", "rename"),
                nessa_session_view::domain::ConversationTitle::new("Renamed").unwrap(),
            )
            .await
            .unwrap();
    }

    let other = PrincipalId::new("app:person:other").unwrap();
    assert!(fixture
        .service
        .save_for_app(
            chat.clone(),
            caller(other.as_str(), "save-2"),
            save("person", b"x")
        )
        .await
        .is_err());
    assert!(fixture
        .service
        .save_for_app(
            chat.clone(),
            caller(app.as_str(), "save-3"),
            save("someone", b"x")
        )
        .await
        .is_err());
    assert!(matches!(
        fixture
            .service
            .save_for_app(chat.clone(), caller(app.as_str(), "save-4"), {
                let mut big = save("person", b"");
                big.content = vec![b'a'; crate::application::MAX_APP_ARTIFACT_BYTES + 1];
                big
            })
            .await,
        Err(ConversationError::InvalidInput)
    ));
    let plain = create_in(&fixture, "person", None).await.unwrap();
    held.ownership.give(&plain.to_string(), "org", "person");
    assert!(fixture
        .service
        .save_for_app(plain, caller(app.as_str(), "save-5"), save("person", b"x"))
        .await
        .is_err());
    assert_eq!(
        fixture
            .artifacts
            .artifact_versions(
                &nessa_chat_artifacts::ArtifactReach::Chat(
                    chat.clone(),
                    nessa_chat_artifacts::CommentReader::Checked
                ),
                &nessa_chat_ports::ChatCaller::from(&caller("person", "read")),
                &written.id
            )
            .await
            .unwrap()
            .versions
            .len(),
        1
    );

    held.ownership.give(&chat.to_string(), "org", "owner");
    let mine = held
        .upload(&chat.to_string(), b"# Cells\n\nmine\n", "text/markdown")
        .await;
    held.held.hold(
        "org",
        &chat.to_string(),
        b"# Cells\n\nmine\n",
        "text/markdown",
    );
    held.ownership.give(&chat.to_string(), "org", "person");
    let revised = fixture
        .service
        .revise(
            chat.clone(),
            caller("person", "save-1"),
            crate::application::ArtifactRevise {
                artifact: written.id,
                base_version: 1,
                digest: mine.digest().to_string(),
                size: mine.size(),
                replace: false,
            },
        )
        .await
        .unwrap();
    assert_eq!((revised.id, revised.version), (written.id, 2));
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn spec_plugin_010_a_governed_app_saves_into_a_chat_it_creates_and_not_once_fenced() {
    let held = nessa_attachments::test_support::Fixture::new(
        nessa_attachments::application::AttachmentLimits::default(),
    );
    let fixture = Fixture::holding_with_wiring(
        Arc::new(crate::attachments::ConversationHolds::new(
            held.service.clone(),
            held.reads(),
        )),
        |_, _, wiring| {
            wiring.principal_admission = Some(Arc::new(AppKeeps(10)));
        },
    );
    let app = PrincipalId::new("app:person:notes").unwrap();
    let project = app_project(&fixture, &app).await;
    let save = |content: &[u8]| crate::application::AppArtifactSave {
        app: nessa_types::app_identity::ExtensionAppId::new("notes").unwrap(),
        person: PrincipalId::new("person").unwrap(),
        name: "Cells study sheet.md".into(),
        media_type: "text/markdown".into(),
        content: content.to_vec(),
    };
    let requested = || RequestedConversation {
        approval_mode: Some(ConversationApprovalMode::Auto),
        channel: Some(project.id().clone()),
        ..RequestedConversation::default()
    };
    let chat = new_id();
    held.ownership.give(&chat.to_string(), "org", "person");
    let within = std::time::Duration::from_secs(10);

    let written = tokio::time::timeout(
        within,
        fixture.service.save_for_app_in_chat(
            chat.clone(),
            caller(app.as_str(), "artifact-save-chat"),
            requested(),
            caller(app.as_str(), "save-1"),
            save(b"# Cells\n"),
        ),
    )
    .await
    .expect("the save is not held behind its own principal gate")
    .unwrap()
    .unwrap();
    assert_eq!(written.version, 1);

    fixture
        .service
        .fence_principal(&caller(app.as_str(), "erase"))
        .await;
    assert!(matches!(
        tokio::time::timeout(
            within,
            fixture.service.save_for_app_in_chat(
                chat.clone(),
                caller(app.as_str(), "artifact-save-chat"),
                requested(),
                caller(app.as_str(), "save-2"),
                save(b"# Late\n"),
            ),
        )
        .await
        .unwrap(),
        Ok(Err(ConversationError::PrincipalFenced))
    ));
    assert_eq!(
        fixture
            .artifacts
            .artifact_versions(
                &nessa_chat_artifacts::ArtifactReach::Chat(
                    chat.clone(),
                    nessa_chat_artifacts::CommentReader::Checked
                ),
                &nessa_chat_ports::ChatCaller::from(&caller("person", "read")),
                &written.id
            )
            .await
            .unwrap()
            .versions
            .len(),
        1
    );
}

#[cfg(unix)]
#[tokio::test]
async fn spec_plugin_010_the_longest_save_request_is_kept_and_answered_again() {
    let held = nessa_attachments::test_support::Fixture::new(
        nessa_attachments::application::AttachmentLimits::default(),
    );
    let fixture = Fixture::holding(Arc::new(crate::attachments::ConversationHolds::new(
        held.service.clone(),
        held.reads(),
    )));
    let app = PrincipalId::new("app:person:notes").unwrap();
    let project = app_project(&fixture, &app).await;
    let save = || crate::application::AppArtifactSave {
        app: nessa_types::app_identity::ExtensionAppId::new("notes").unwrap(),
        person: PrincipalId::new("person").unwrap(),
        name: "Cells study sheet.md".into(),
        media_type: "text/markdown".into(),
        content: b"# Cells\n".to_vec(),
    };
    let requested = || RequestedConversation {
        approval_mode: Some(ConversationApprovalMode::Auto),
        channel: Some(project.id().clone()),
        ..RequestedConversation::default()
    };
    let chat = new_id();
    held.ownership.give(&chat.to_string(), "org", "person");
    let longest = "r".repeat(crate::domain::Conversation::MAX_CREATOR_CONTEXT_BYTES);
    let attempt = || {
        fixture.service.save_for_app_in_chat(
            chat.clone(),
            caller(app.as_str(), "artifact-save-chat"),
            requested(),
            caller(app.as_str(), &longest),
            save(),
        )
    };

    let first = attempt().await.unwrap().unwrap();
    let again = attempt().await.unwrap().unwrap();
    assert_eq!(first.version, 1);
    assert_eq!(again.id, first.id);
    assert_eq!(again.version, 1);
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn spec_plugin_010_a_save_refused_before_its_chat_says_why_and_leaves_no_chat() {
    use nessa_agent_ports::agent_execution::commands::CreationFailure;
    let held = nessa_attachments::test_support::Fixture::new(
        nessa_attachments::application::AttachmentLimits::default(),
    );
    let fixture = Fixture::holding_with_wiring(
        Arc::new(crate::attachments::ConversationHolds::new(
            held.service.clone(),
            held.reads(),
        )),
        |_, _, wiring| {
            wiring.principal_admission = Some(Arc::new(AppKeeps(0)));
        },
    );
    let app = PrincipalId::new("app:person:notes").unwrap();
    let project = app_project(&fixture, &app).await;
    let save = || crate::application::AppArtifactSave {
        app: nessa_types::app_identity::ExtensionAppId::new("notes").unwrap(),
        person: PrincipalId::new("person").unwrap(),
        name: "Cells study sheet.md".into(),
        media_type: "text/markdown".into(),
        content: b"# Cells\n".to_vec(),
    };
    let requested = || RequestedConversation {
        approval_mode: Some(ConversationApprovalMode::Auto),
        channel: Some(project.id().clone()),
        ..RequestedConversation::default()
    };
    let attempt = |request: &'static str| {
        let chat = new_id();
        held.ownership.give(&chat.to_string(), "org", "person");
        let service = &fixture.service;
        let requested = requested();
        let app = &app;
        async move {
            let answer = service
                .save_for_app_in_chat(
                    chat.clone(),
                    caller(app.as_str(), "artifact-save-chat"),
                    requested,
                    caller(app.as_str(), request),
                    save(),
                )
                .await;
            (chat, answer)
        }
    };

    let (full, answer) = attempt("save-1").await;
    assert!(matches!(
        answer,
        Err(CreationFailure::Target(
            ConversationError::PrincipalLimitReached
        ))
    ));
    for request in ["\n", "   "] {
        let (blank, answer) = attempt(request).await;
        assert!(matches!(
            answer,
            Err(CreationFailure::Target(ConversationError::InvalidInput))
        ));
        assert!(matches!(
            fixture.service.read(blank, caller("person", "read")).await,
            Err(ConversationError::NotFound)
        ));
    }
    assert!(matches!(
        fixture.service.read(full, caller("person", "read")).await,
        Err(ConversationError::NotFound)
    ));
}

#[path = "app_chats.rs"]
mod app_chats;
#[path = "companion_calls.rs"]
mod companion_calls;

struct Offered;

impl crate::application::StartableAgents for Offered {
    fn startable(
        &self,
    ) -> crate::application::ConversationFuture<'_, Option<Vec<crate::domain::StartableAgent>>>
    {
        let known = self.known();
        Box::pin(async move { Ok(known) })
    }

    fn known(&self) -> Option<Vec<crate::domain::StartableAgent>> {
        let model = ConversationModelId::new(CODEX_MODEL).unwrap();
        let offered = crate::domain::StartableAgent {
            agent: AgentId::CODEX,
            default_model: model.clone(),
            models: vec![crate::domain::StartableModel {
                model,
                name: "Offered".to_owned(),
                modes: vec![ConversationApprovalMode::Auto],
                efforts: Vec::new(),
            }],
        };
        Some(vec![offered])
    }
}

fn in_channel(channel: &Channel) -> RequestedConversation {
    RequestedConversation {
        channel: Some(channel.id().clone()),
        ..RequestedConversation::default()
    }
}

#[tokio::test]
async fn spec_whodoes_005_the_main_agent_starts_with_it() {
    let fixture = Fixture::with_wiring(|root, _, wiring| {
        let kept = LocalChannelStore::open(&root.join("channels.sqlite3")).unwrap();
        wiring.step_agents = Some(Arc::new(kept));
        wiring.startable_agents = Some(Arc::new(Offered));
    });
    let channel = fixture.channel("steps", None).await;
    for id in [channel.coordinator_id(), new_id()] {
        fixture.source.briefs.lock().unwrap().clear();
        fixture
            .service
            .create(id.clone(), caller("person", "open"), in_channel(&channel))
            .await
            .unwrap();
        let briefs = std::mem::take(&mut *fixture.source.briefs.lock().unwrap());
        let last = briefs.last().unwrap();
        if id == channel.coordinator_id() {
            let told = last.steps.as_deref().unwrap();
            assert!(told.contains("agent \"codex\""), "{told}");
            assert!(told.contains(CODEX_MODEL), "{told}");
            assert!(last.job.is_some());
        } else {
            assert_eq!(last.steps, None);
        }
    }
}

#[tokio::test]
async fn spec_whodoes_008_starts_at_the_level() {
    use crate::conversation_test_support::LEVELLED_MODEL;
    use nessa_agent_domain::model_metadata::value_objects::EffortLevel;
    let fixture = Fixture::new();
    let channel = fixture.channel("levels", None).await;
    let level = |name: &str| Some(EffortLevel::new(name.to_owned()).unwrap());
    let asking = |model: &str, name: &str| RequestedConversation {
        model: Some(model.to_owned()),
        effort: level(name),
        ..in_channel(&channel)
    };
    for (model, name) in [
        (LEVELLED_MODEL, "xhigh"),
        (LEVELLED_MODEL, "none"),
        (CODEX_MODEL, "high"),
    ] {
        let id = new_id();
        let refused = fixture
            .service
            .create(id.clone(), caller("person", "refused"), asking(model, name))
            .await;
        assert!(matches!(refused, Err(ConversationError::InvalidInput)));
        assert!(super::super::super::load_conversation(
            fixture.service.inner.metadata.as_ref(),
            &id
        )
        .await
        .unwrap()
        .is_none());
    }
    let id = new_id();
    fixture.source.briefs.lock().unwrap().clear();
    fixture
        .service
        .create(
            id.clone(),
            caller("person", "levelled"),
            asking(LEVELLED_MODEL, "high"),
        )
        .await
        .unwrap();
    let last = |fixture: &Fixture| {
        let briefs = std::mem::take(&mut *fixture.source.briefs.lock().unwrap());
        briefs.last().unwrap().effort.clone()
    };
    assert_eq!(last(&fixture), level("high"));
    fixture.service.shutdown().await.unwrap();
    let fixture = fixture.restarted();
    fixture
        .service
        .resolve(&id, &caller("person", "again"))
        .await
        .unwrap();
    assert_eq!(last(&fixture), level("high"));
}

fn arriving(channel: &Channel) -> crate::application::Arrival {
    crate::application::Arrival {
        choice: crate::application::SettledChoice {
            agent: AgentId::CODEX,
            model: ConversationModelId::new(CODEX_MODEL).unwrap(),
            approval_mode: ConversationApprovalMode::Auto,
        },
        channel: Some(channel.id().clone()),
    }
}

#[cfg(unix)]
#[tokio::test]
async fn spec_chatmove_007_a_chat_that_arrives_again_works_where_its_files_are_now() {
    let real = Fixture::new();
    let before = real
        .channel("before", Some(&absolute("/work/design-system")))
        .await;
    let now = real
        .channel("now", Some(&absolute("/work/brand-kit")))
        .await;
    let chat = new_id();
    for channel in [&before, &now, &now] {
        real.service
            .arrives(chat.clone(), caller("person", "arrives"), arriving(channel))
            .await
            .unwrap();
        let placed = real.service.channel_id_of(&chat).await.unwrap();
        assert_eq!(placed.as_ref(), Some(channel.id()));
    }
    real.service.shutdown().await.unwrap();
}

struct Fetches(Mutex<Vec<String>>);

impl crate::application::OpenPreparation for Fetches {
    fn prepare(&self, conversation_id: &str) -> Result<(), ConversationError> {
        self.0.lock().unwrap().push(conversation_id.into());
        Ok(())
    }
}

#[tokio::test]
async fn spec_chatmove_002_a_restored_chat_fetches_its_history_before_it_leaves() {
    let real = Fixture::new();
    let chat = new_id();
    real.service
        .create(
            chat.clone(),
            caller("person", "make"),
            RequestedConversation::default(),
        )
        .await
        .unwrap();
    real.service.shutdown().await.unwrap();
    let fetches = Arc::new(Fetches(Mutex::default()));
    let real = real.restarted_with_wiring(|_, _, wiring| {
        wiring.before_open = Some(fetches.clone());
    });
    real.service.may_leave(&chat).await.unwrap();
    assert_eq!(*fetches.0.lock().unwrap(), [chat.to_string()]);
    real.service.shutdown().await.unwrap();
}

#[cfg(unix)]
mod linked_folders {
    use super::*;
    use crate::{
        application::{
            DirectoryAccess, DirectoryChange, DirectoryFiles, FolderAsk, FolderGrantError,
            FolderRequest, FolderUser, LinkedFolder, WalkRefusal, WalkedPath,
        },
        infrastructure::{
            CedarDirectoryPolicyEvaluator, LocalDirectoryFiles, SqliteDirectoryGrants,
        },
    };
    use std::{os::unix::fs::PermissionsExt, time::Duration};

    struct Now;

    impl nessa_auth_ports::application::ports::Clock for Now {
        fn unix_milliseconds(&self) -> u64 {
            1
        }
    }

    struct Project {
        real: Fixture,
        chat: ConversationId,
        project: crate::domain::ChannelId,
        folder: String,
        dir: tempfile::TempDir,
        gate: Arc<tokio::sync::Mutex<()>>,
    }

    struct Gated(Arc<tokio::sync::Mutex<()>>);

    impl DirectoryFiles for Gated {
        fn folder(&self, path: &str) -> Result<String, WalkRefusal> {
            let _open = self.0.blocking_lock();
            LocalDirectoryFiles.folder(path)
        }

        fn place(&self, path: &str) -> Option<String> {
            LocalDirectoryFiles.place(path)
        }

        fn walk(&self, root: &str, path: &str) -> Result<Box<dyn WalkedPath>, WalkRefusal> {
            LocalDirectoryFiles.walk(root, path)
        }
    }

    type Asking = tokio::task::JoinHandle<Result<String, String>>;

    fn change(request: &str) -> DirectoryChange {
        DirectoryChange {
            initiator: "person".into(),
            surface: "desktop".into(),
            request: request.into(),
        }
    }

    impl Project {
        async fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let base = std::fs::canonicalize(dir.path()).unwrap();
            let store = base.join("store");
            let folder = base.join("notes");
            for path in [&store, &folder] {
                std::fs::create_dir(path).unwrap();
                std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700)).unwrap();
            }
            let clock = Arc::new(Now);
            let grants = SqliteDirectoryGrants::open(&store.join("grants.sqlite3"), clock);
            let access = DirectoryAccess::new(
                Arc::new(grants.unwrap()),
                Arc::new(CedarDirectoryPolicyEvaluator),
            );
            let gate = Arc::default();
            let files = Arc::new(Gated(Arc::clone(&gate)));
            let real = Fixture::with_wiring(|_, _, wiring| {
                wiring.directory_access = Some(crate::application::DirectoryAccessWiring {
                    access: Arc::new(access),
                    files,
                });
            });
            let project = real.channel("folders", None).await;
            let chat = new_id();
            real.service
                .arrives(
                    chat.clone(),
                    caller("person", "arrives"),
                    arriving(&project),
                )
                .await
                .unwrap();
            Self {
                real,
                chat,
                project: project.id().clone(),
                folder: folder.to_str().unwrap().to_owned(),
                dir,
                gate,
            }
        }

        fn asks(&self, path: &str) -> Asking {
            let service = self.real.service.clone();
            let by = FolderUser {
                conversation: self.chat.clone(),
                machine: "box".into(),
                person: "person".into(),
                call: "call".into(),
            };
            let (path, why) = (path.to_owned(), "to read them".to_owned());
            tokio::spawn(async move {
                let ask = FolderRequest::Ask { path, why };
                service.use_linked_folder(by, ask).await
            })
        }

        fn answers(
            &self,
            ask: &FolderAsk,
            allow: bool,
        ) -> tokio::task::JoinHandle<Result<(), FolderGrantError>> {
            let (service, ask) = (self.real.service.clone(), ask.id.clone());
            tokio::spawn(async move {
                let who = caller("person", "answer");
                service
                    .answer_folder_ask(&who, &ask, allow, change("answer"), false)
                    .await
            })
        }

        async fn notes_reach(&self, count: usize) {
            let reached = async {
                while self.notes().len() < count {
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
            };
            let reached = tokio::time::timeout(Duration::from_secs(30), reached).await;
            assert!(reached.is_ok(), "{:?}", self.notes());
        }

        fn last_note(&self) -> Option<String> {
            self.notes().pop().unwrap().2
        }

        fn notes(&self) -> Vec<(String, bool, Option<String>)> {
            let store = self.dir.path().join("store/grants.sqlite3");
            let store = nessa_data::local::rusqlite::Connection::open(store).unwrap();
            let mut notes = store
                .prepare(
                    "SELECT target, allowed, reason FROM directory_decisions ORDER BY sequence",
                )
                .unwrap();
            let notes = notes
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
                .unwrap();
            notes.collect::<Result<_, _>>().unwrap()
        }

        async fn waits(&self) -> (Asking, FolderAsk) {
            let asking = self.asks(&self.folder);
            loop {
                if let Some(ask) = self.real.service.folder_ask(&self.chat.to_string()) {
                    return (asking, ask);
                }
                assert!(!asking.is_finished());
                tokio::task::yield_now().await;
            }
        }

        async fn links(&self, paired: bool) -> Result<Vec<LinkedFolder>, FolderGrantError> {
            let who = caller("person", "list");
            let service = &self.real.service;
            service
                .linked_folders(&who, &self.project, change("list"), paired)
                .await
        }
    }

    #[tokio::test]
    async fn spec_folderlink_003_a_question_nobody_answered_is_noted() {
        let at = Project::new().await;
        let (asking, _) = at.waits().await;
        asking.abort();
        assert!(asking.await.unwrap_err().is_cancelled());
        let (asking, _) = at.waits().await;
        tokio::time::pause();
        let silent = asking.await.unwrap().unwrap_err();
        assert!(silent.starts_with("no_answer"));
        let note = |allowed, why: Option<&str>| (at.folder.clone(), allowed, why.map(Into::into));
        let back = Some("taken back before the person answered");
        let silent = Some("the person didn't answer");
        let kept = [
            note(true, None),
            note(false, back),
            note(true, None),
            note(false, silent),
        ];
        assert_eq!(at.notes(), kept);
        tokio::time::resume();
        at.real.service.shutdown().await.unwrap();
    }

    #[tokio::test]
    async fn spec_folderlink_003_a_question_stopped_while_the_folder_is_looked_up_is_noted() {
        let at = Project::new().await;
        let held = at.gate.lock().await;
        let asking = at.asks(&at.folder);
        at.notes_reach(1).await;
        asking.abort();
        assert!(asking.await.unwrap_err().is_cancelled());
        drop(held);
        at.notes_reach(2).await;
        assert_eq!(at.last_note(), Some("the person wasn't asked".into()));
        at.real.service.shutdown().await.unwrap();
    }

    #[tokio::test]
    async fn spec_folderlink_003_an_answer_given_as_the_agent_stops_is_how_it_ended() {
        let at = Project::new().await;
        let (asking, ask) = at.waits().await;
        assert_eq!(at.answers(&ask, false).await.unwrap(), Ok(()));
        asking.abort();
        let _ = asking.await;
        assert_eq!(at.notes().len(), 2);
        assert_eq!(at.last_note(), None);

        let (asking, ask) = at.waits().await;
        let held = at.gate.lock().await;
        let yes = at.answers(&ask, true);
        at.notes_reach(4).await;
        asking.abort();
        let _ = asking.await;
        let why = "taken back while the person's answer was carried out";
        assert_eq!(at.last_note(), Some(why.into()));
        drop(held);
        assert_eq!(yes.await.unwrap(), Ok(()));
        assert_eq!(at.links(false).await.unwrap().len(), 1);
        at.real.service.shutdown().await.unwrap();
    }

    #[tokio::test]
    async fn spec_folderlink_003_a_chat_that_left_the_project_is_not_told_the_person_said_no() {
        let at = Project::new().await;
        let (asking, ask) = at.waits().await;
        let store = at.real.service.channel_store().unwrap();
        store.forget(&at.chat).await.unwrap();
        assert_eq!(
            at.answers(&ask, true).await.unwrap(),
            Err(FolderGrantError::Gone)
        );
        let told = asking.await.unwrap().unwrap_err();
        assert!(told.starts_with("left_project"));
        assert_eq!(at.last_note(), Some("the chat left the project".into()));
        at.real.service.shutdown().await.unwrap();
    }

    #[tokio::test]
    async fn spec_folderlink_004_a_yes_that_takes_long_still_counts_and_only_once() {
        let at = Project::new().await;
        let (asking, ask) = at.waits().await;
        let held = at.gate.lock().await;
        let first = at.answers(&ask, true);
        at.notes_reach(2).await;
        let second = at.answers(&ask, false);
        tokio::time::pause();
        tokio::time::advance(crate::application::FOLDER_ASK_WAIT * 2).await;
        for _ in 0..100 {
            tokio::task::yield_now().await;
        }
        tokio::time::resume();
        assert!(!asking.is_finished());
        drop(held);
        assert_eq!(first.await.unwrap(), Ok(()));
        assert_eq!(second.await.unwrap(), Err(FolderGrantError::Gone));
        assert!(asking.await.unwrap().is_ok());
        assert_eq!(at.notes().len(), 2);
        assert!(at.asks(&at.folder).await.unwrap().is_ok());
        let why = "the person wasn't asked: the folder is linked already";
        assert_eq!(at.last_note(), Some(why.into()));
        at.real.service.shutdown().await.unwrap();
    }

    #[tokio::test]
    async fn spec_folderlink_004_a_yes_links_only_the_folder_that_was_shown() {
        let at = Project::new().await;
        let (asking, ask) = at.waits().await;
        let private = at.dir.path().join("private");
        std::fs::create_dir(&private).unwrap();
        std::fs::remove_dir(&at.folder).unwrap();
        std::os::unix::fs::symlink(&private, &at.folder).unwrap();
        let who = caller("person", "answer");
        let service = &at.real.service;
        let yes = || service.answer_folder_ask(&who, &ask.id, true, change("yes"), false);
        assert_eq!(
            yes().await,
            Err(FolderGrantError::Unusable(WalkRefusal::Missing))
        );
        let store = at.dir.path().join("store/grants.sqlite3");
        let store = nessa_data::local::rusqlite::Connection::open(store).unwrap();
        let of = "SELECT conversation FROM directory_decisions ORDER BY sequence DESC LIMIT 1";
        let of: String = store.query_row(of, [], |row| row.get(0)).unwrap();
        assert_eq!(of, at.chat.to_string());
        let notes = at.notes();
        assert!(notes[1].2.as_ref().unwrap().contains("leads elsewhere"));
        assert!(notes.iter().all(|(named, ..)| *named == at.folder));
        assert_eq!(at.links(false).await, Ok(Vec::new()));
        assert!(!asking.is_finished());
        std::fs::remove_file(&at.folder).unwrap();
        std::fs::create_dir(&at.folder).unwrap();
        assert_eq!(yes().await, Ok(()));
        assert!(asking.await.unwrap().is_ok());
        service.shutdown().await.unwrap();
    }

    #[tokio::test]
    async fn folders_linked_at_once_still_fit_one_list() {
        let at = Project::new().await;
        let deep = format!("{}/{}", at.folder, vec!["x".repeat(200); 4].join("/"));
        let links = (0..80).map(|number| {
            let path = format!("{deep}/{number}");
            std::fs::create_dir_all(&path).unwrap();
            let (service, project) = (at.real.service.clone(), at.project.clone());
            tokio::spawn(async move {
                let who = caller("person", "link");
                let change = change(&format!("link-{number}"));
                service
                    .link_folder(&who, &project, path, change, false)
                    .await
            })
        });
        let links = futures_util::future::join_all(links).await;
        let is_full = |one: &Result<_, _>| *one == Err(FolderGrantError::TooMany);
        let links: Vec<_> = links.into_iter().map(Result::unwrap).collect();
        assert!(links.iter().any(is_full));
        assert!(links.iter().all(|one| one.is_ok() || is_full(one)));
        let listed = at.links(false).await.unwrap();
        assert!(crate::application::fit_one_list(
            listed.iter().map(|one| &one.path)
        ));
        at.real.service.shutdown().await.unwrap();
    }

    #[tokio::test]
    async fn spec_folderlink_009_only_the_projects_owner_here_answers_and_links() {
        let at = Project::new().await;
        let service = &at.real.service;
        let (asking, ask) = at.waits().await;
        for (who, paired) in [("person", true), ("other", false)] {
            for allow in [true, false] {
                let who = caller(who, "answer");
                let answered = service
                    .answer_folder_ask(&who, &ask.id, allow, change("no"), paired)
                    .await;
                assert_eq!(answered, Err(FolderGrantError::NotAllowed));
            }
            let who = caller(who, "link");
            let linked = service
                .link_folder(&who, &at.project, at.folder.clone(), change("no"), paired)
                .await;
            assert_eq!(linked, Err(FolderGrantError::NotAllowed));
        }
        assert_eq!(at.links(false).await, Ok(Vec::new()));
        assert_eq!(at.links(true).await, Err(FolderGrantError::NotAllowed));
        assert!(!asking.is_finished());

        let owner = caller("person", "answer");
        let no = service.answer_folder_ask(&owner, &ask.id, false, change("deny"), false);
        no.await.unwrap();
        assert!(asking.await.unwrap().unwrap_err().starts_with("denied"));
        at.real.service.shutdown().await.unwrap();
    }

    #[tokio::test]
    async fn spec_folderlink_004_yes_links_the_folder_until_it_is_taken_back() {
        let at = Project::new().await;
        let service = &at.real.service;
        let gone = at.asks("/nowhere/at/all").await.unwrap().unwrap_err();
        assert!(gone.starts_with("cannot_link"));
        let (asking, ask) = at.waits().await;
        assert_eq!(ask.path, at.folder);
        let more = at.asks(&at.folder).await.unwrap().unwrap_err();
        assert!(more.starts_with("ask_waiting"));

        let owner = caller("person", "answer");
        let yes = service.answer_folder_ask(&owner, &ask.id, true, change("yes"), false);
        yes.await.unwrap();
        assert!(asking.await.unwrap().is_ok());
        let path = at.folder.clone();
        assert_eq!(at.links(false).await, Ok(vec![LinkedFolder { path }]));
        assert!(at.asks(&at.folder).await.unwrap().is_ok());

        let spelled = format!("{}/", at.folder);
        let back = service.unlink_folder(&owner, &at.project, &spelled, change("back"), true);
        assert_eq!(back.await, Err(FolderGrantError::NotAllowed));
        let back = service.unlink_folder(&owner, &at.project, &spelled, change("back"), false);
        assert_eq!(back.await, Ok(true));
        assert_eq!(at.links(false).await, Ok(Vec::new()));
        at.real.service.shutdown().await.unwrap();
    }
}

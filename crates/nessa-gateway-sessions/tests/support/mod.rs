use std::sync::Arc;

use nessa_auth_ports::application::{
    app_credential::{AppReach, AppReaches, AppRights, APP_PRINCIPAL_PREFIX},
    ports::AccessError,
};
use nessa_auth_ports::domain::{OrganizationId, Owner, PrincipalId};
use nessa_conversation::application::{
    ConversationCaller, ConversationDependencies, ConversationLimits, ConversationRepository,
    ConversationService,
};
use nessa_conversation::domain::{Conversation, Creation};
use nessa_conversation_stores::conversation_test_support::{
    claude_erasers, in_process_environment, only, runtime_message_commit_clock,
    AcceptingCreationAudit, AcceptingDeletionAudit, AcceptingModeAudit, InMemoryStorage, Provider,
    ProviderFactory, RecordingFileLinkAudit, RecordingTurnOriginAudit, TestClock, DELETION_BUDGETS,
};
use nessa_conversation_stores::infrastructure::{
    CedarConversationAccessPolicy, LocalChannelFolders, LocalChannelStore, LocalConversationStore,
};
use nessa_session_view::domain::{ConversationApprovalMode, ConversationId, ConversationModelId};
use nessa_types::app_identity::ExtensionAppId;
use nessa_types::app_rights::PluginRight;

pub const NOW_MS: u64 = 1_700_000_000_123;

pub fn person(principal: &str, request_id: &str) -> ConversationCaller {
    ConversationCaller {
        organization_id: OrganizationId::new("org").unwrap(),
        principal_id: PrincipalId::new(principal).unwrap(),
        surface_id: "panel".to_owned(),
        action_id: request_id.to_owned(),
        person: None,
    }
}

pub fn new_id() -> ConversationId {
    ConversationId::new(&uuid::Uuid::new_v4().to_string()).unwrap()
}

struct NotesApps;

impl AppReaches for NotesApps {
    fn reach(
        &self,
        _: &OrganizationId,
        principal: &PrincipalId,
        _: u64,
    ) -> Result<Option<AppReach>, AccessError> {
        let named = principal.as_str().strip_prefix(APP_PRINCIPAL_PREFIX);
        let Some((person, app)) = named.and_then(|named| named.split_once(':')) else {
            return Ok(None);
        };
        Ok(Some(AppReach {
            app: ExtensionAppId::new(app).unwrap(),
            acts_for: PrincipalId::new(person).unwrap(),
            rights: AppRights::new(PluginRight::ProjectsChangeEverywhere, &[]),
        }))
    }
}

fn access_policy() -> Arc<CedarConversationAccessPolicy> {
    let policy = CedarConversationAccessPolicy::new().unwrap();
    Arc::new(policy.with_apps(Arc::new(NotesApps)))
}

pub struct OnDisk {
    pub service: ConversationService,
    pub store: Arc<LocalConversationStore>,
    _directory: tempfile::TempDir,
}

impl OnDisk {
    pub fn new() -> Self {
        Self::with_wiring(nessa_conversation::application::ConversationWiring::default())
    }

    pub fn with_wiring(mut wiring: nessa_conversation::application::ConversationWiring) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("gateway");
        nessa_local_storage::create_directory(&root).unwrap();
        let store = LocalConversationStore::open(&root.join("metadata.sqlite3")).unwrap();
        let store = Arc::new(store.with_access_policy(access_policy()));
        let channels = LocalChannelStore::open(&root.join("channels.sqlite3")).unwrap();
        let folders = LocalChannelFolders::with_system(&root, None, Vec::new()).unwrap();
        wiring.app_reaches = Some(Arc::new(NotesApps));
        wiring.channels = Some(nessa_conversation::application::ChannelsWiring {
            store: Arc::new(channels),
            folders: Arc::new(folders),
        });
        let service = ConversationService::with_wiring(
            ConversationDependencies {
                input_files: None,
                access_policy: access_policy(),
                agents: only(Arc::new(Provider::new(
                    Arc::new(ProviderFactory::default()),
                ))),
                storage: Arc::new(InMemoryStorage::new()),
                metadata: store.clone(),
                mode_audit: Arc::new(AcceptingModeAudit),
                creation_audit: Arc::new(AcceptingCreationAudit),
                file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
                turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
                attachments: None,
                summaries: store.clone(),
                listing: store.clone(),
                deletion_audit: Arc::new(AcceptingDeletionAudit),
                provider_sessions: claude_erasers(),
                deletion_budgets: DELETION_BUDGETS,
                message_commit_clock: runtime_message_commit_clock(),
                clock: Arc::new(TestClock),
                environment: in_process_environment(),
            },
            ConversationLimits::default(),
            Some("/workspace".into()),
            wiring,
        )
        .unwrap();
        Self {
            service,
            store,
            _directory: directory,
        }
    }

    pub async fn chat(&self, owner: &ConversationCaller) -> ConversationId {
        let id = new_id();
        let creation = Creation::new(
            Owner::person(owner.organization_id.clone(), owner.principal_id.clone()),
            owner.principal_id.clone(),
            "desktop".to_owned(),
            format!("create-{id}"),
            NOW_MS - 1_000,
        )
        .unwrap();
        let chat = Conversation::new(
            id.clone(),
            creation,
            nessa_types::agents::AgentId::CLAUDE,
            ConversationModelId::new("test-model").unwrap(),
            ConversationApprovalMode::Ask,
        );
        let kept = ConversationRepository::create(self.store.as_ref(), chat);
        kept.await.unwrap();
        id
    }
}

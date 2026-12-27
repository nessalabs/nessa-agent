use crate::conversation::domain::Creation;
use nessa_conversation_stores::infrastructure::NessaRecordWatches;
use tempfile::TempDir;

/// A product route state for host cleanup tests: one conversation granted to
/// a paired receiver, its record storage holding one opening save, and the passive-read and change
/// sources composition binds. Nothing is admitted on it, so a host cleanup
/// test decides what is in flight.
pub struct HostProductFixture {
    state: ProductRouteState,
    storage: Arc<RecordStorage>,
    id: ConversationId,
    _directory: TempDir,
}

impl HostProductFixture {
    pub async fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let private = directory.path().join("conversations");
        nessa_local_storage::create_directory(&private).unwrap();
        let metadata = Arc::new(
            LocalConversationStore::open(&private.join("metadata.sqlite3"))
                .unwrap()
                .with_access_policy(crate::conversation_test_support::access_policy()),
        );
        let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
        metadata
            .create(
                Conversation::new(id.clone(), Creation::new(nessa_auth::domain::Owner::person(OrganizationId::new("organization").unwrap(), PrincipalId::new("principal").unwrap()), PrincipalId::new("principal").unwrap(), "panel".into(), "create".into(), 1)
.unwrap(), AgentId::CLAUDE, ConversationModelId::new("model").unwrap(), ConversationApprovalMode::Ask),
            )
            .await
            .unwrap();
        crate::conversation_test_support::grant_as(
            metadata.as_ref(),
            &id,
            "receiver",
            crate::conversation::domain::ShareAccess::read(),
        )
        .await;
        let storage = Arc::new(RecordStorage::new(directory.path().join("records")).unwrap());
        storage.initialize().await.unwrap();
        // One durable opening save, so a record head read finds the history.
        let session = SessionId::new(id.to_string()).unwrap();
        let writer = storage.open(session.clone()).await.unwrap();
        let provider = ProviderIdentity::new("fixture", "model", "workspace").unwrap();
        let loaded = writer.load().await.unwrap();
        writer
            .save_changes(
                loaded.binding().clone(),
                vec![SessionSaveUnit::new(vec![SessionChange::Opened {
                    id: session,
                    provider,
                    context: ProviderContext::Absent,
                }])
                .unwrap()],
            )
            .await
            .unwrap();
        let (state, _) = fixture(MembershipRole::Member);
        let state = state
            .with_passive_read(
                Arc::new(RecordBinding),
                metadata.clone(),
                metadata.clone(),
                crate::conversation_test_support::access_policy(),
            )
            .with_change_watches(Arc::new(NessaRecordWatches::new(storage.clone())), metadata)
            .with_record_source(Arc::new(RecordAdmissionSpy(AtomicU64::new(0))));
        Self {
            state,
            storage,
            id,
            _directory: directory,
        }
    }

    pub fn state(&self) -> ProductRouteState {
        self.state.clone()
    }

    pub fn storage(&self) -> Arc<RecordStorage> {
        self.storage.clone()
    }

    pub fn scope(&self) -> ReceiverReadScope {
        ReceiverReadScope {
            receiver_id: "receiver".into(),
            owner: nessa_auth::domain::Owner::person(
                OrganizationId::new("organization").unwrap(),
                PrincipalId::new("principal").unwrap(),
            ),
            conversation_id: self.id.clone(),
            access_epoch: 3,
        }
    }
}

/// Dispatch one prepared surface call against a fixture member session, either
/// with the default member grants (`granted = true`) or narrowed to only
/// `sessions.history` (`granted = false`).
pub async fn surface_dispatch_fixture(
    granted: bool,
    method: &str,
    params: serde_json::Value,
) -> nessa_protocol::protocol::OutgoingMessage {
    let (state, authority) = fixture(MembershipRole::Member);
    if !granted {
        let mut held = authority.snapshot.lock().unwrap();
        let organization = held.credential.organization_id().clone();
        held.credential = Credential::new(
            CredentialId::new("credential").unwrap(),
            PrincipalId::new("principal").unwrap(),
            organization.clone(),
            AudienceId::new("gateway").unwrap(),
            100,
            200,
            vec![Grant::new(
                Action::new("sessions.history").unwrap(),
                Resource::new(organization, ResourceId::new("gateway-resource").unwrap()),
            )],
        )
        .unwrap();
    }
    let session = nessa_auth::application::session::AuthenticateSession {
        policy: state.policy.as_ref(),
        verifier: state.verifier.as_ref(),
        access: state.access.as_ref(),
        clock: state.clock.as_ref(),
    }
    .execute(
        &CredentialEvidence::new(b"secret".to_vec()).unwrap(),
        state.audience(),
    )
    .await
    .unwrap();
    let frame = RequestFrame {
        kind: "req".into(),
        id: "surface".into(),
        method: method.into(),
        params,
    };
    let connection = state.connection_work.next();
    let _browser = state.browsers.keep(connection, state.browser.clone());
    let admitted = state
        .admission
        .admit(super::Request::decode(frame))
        .ok()
        .unwrap();
    super::dispatch_on(
        &state,
        &session,
        admitted,
        super::Places {
            connection: Some(connection),
            ..super::Places::default()
        },
    )
    .await
}

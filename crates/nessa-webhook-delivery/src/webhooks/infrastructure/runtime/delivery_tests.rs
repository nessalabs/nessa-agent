use super::*;
use async_trait::async_trait;
use nessa_auth_adapters::cedar::CedarPolicyEvaluator;
use nessa_auth_adapters::local::{BootstrapRequest, SignInStore};
use nessa_auth_ports::application::credential_admin::{
    CredentialAdmin, CredentialIssuePurpose, IssueCredentialOutcome, IssueCredentialRequest,
};
use nessa_auth_ports::application::dto::{
    CredentialGrantDto, MembershipInputDto, MembershipRoleDto, MembershipStateDto,
    OrganizationInputDto, PrincipalInputDto, PrincipalKindDto, ResourceDto,
};
use nessa_auth_ports::application::ports::Clock;
use nessa_auth_ports::domain::{OrganizationId, PrincipalId, Resource, ResourceId};
use nessa_conversation::application::{
    ConversationError, ConversationFuture, HeldGrant, PrincipalRecordReadSource,
    PrincipalRecordScope, RecordReadError, RecordReadFuture, RecordReadLease, RecordReadOperation,
    RecordReadResponse, RevisionHold, ShareGrantChange, ShareGrantList, ShareGrantReceipt,
    ShareGrants,
};
use nessa_conversation::domain::ToolPolicy;
use nessa_conversation_stores::infrastructure::{
    CedarConversationAccessPolicy, LocalConversationStore,
};
use nessa_sync::replication::domain::{Id, Scope};
use nessa_webhooks::application::{
    MacKey, Outbox, PrepareFailure, RegistrationConfig, WebhookHttp, WebhookPost,
};
use nessa_webhooks::domain::Destination;
use nessa_webhooks::infrastructure::SqlOutbox;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

struct AdjustableClock(AtomicU64);
impl Clock for AdjustableClock {
    fn unix_milliseconds(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

struct FailingGrants(fn() -> ConversationError);
impl ShareGrants for FailingGrants {
    fn held_grant<'a>(
        &'a self,
        _: &'a ConversationId,
        _: &'a str,
    ) -> ConversationFuture<'a, Option<HeldGrant>> {
        let error = (self.0)();
        Box::pin(async move { Err(error) })
    }
    fn change(&self, _: ShareGrantChange) -> ConversationFuture<'_, ShareGrantReceipt> {
        let error = (self.0)();
        Box::pin(async move { Err(error) })
    }
    fn grants<'a>(&'a self, _: &'a ConversationId) -> ConversationFuture<'a, ShareGrantList> {
        let error = (self.0)();
        Box::pin(async move { Err(error) })
    }
    fn policy_at<'a>(
        &'a self,
        _: &'a ConversationId,
        _: &'a str,
        _: u64,
    ) -> ConversationFuture<'a, Option<ToolPolicy>> {
        let error = (self.0)();
        Box::pin(async move { Err(error) })
    }
    fn hold_revision<'a>(
        &'a self,
        _: &'a ConversationId,
        _: &'a str,
        _: u64,
    ) -> ConversationFuture<'a, RevisionHold> {
        let error = (self.0)();
        Box::pin(async move { Err(error) })
    }
    fn principal_conversations(
        &self,
        _: PrincipalId,
        _: CredentialId,
        _: usize,
    ) -> ConversationFuture<'_, Vec<(ConversationId, u64)>> {
        let error = (self.0)();
        Box::pin(async move { Err(error) })
    }
}

struct UnavailableSource;
impl PrincipalRecordReadSource for UnavailableSource {
    fn read_principal<'a>(
        &'a self,
        _: PrincipalRecordScope,
        _: RecordReadOperation,
        _: RecordReadLease,
    ) -> RecordReadFuture<'a, RecordReadResponse> {
        Box::pin(async { Err(RecordReadError::TemporarilyUnavailable) })
    }
}

struct CountingRefusingHttp {
    prepare_calls: AtomicUsize,
    failure: PrepareFailure,
}
#[async_trait]
impl WebhookHttp for CountingRefusingHttp {
    async fn prepare(&self, _: &Destination) -> Result<Box<dyn WebhookPost>, PrepareFailure> {
        self.prepare_calls.fetch_add(1, Ordering::SeqCst);
        Err(self.failure)
    }
}

fn grant(action: &str) -> CredentialGrantDto {
    CredentialGrantDto {
        action: action.into(),
        resource: ResourceDto {
            organization_id: "org".into(),
            id: "gateway".into(),
        },
    }
}

async fn setup_runtime_with_webhook(
    clock: Arc<AdjustableClock>,
) -> (
    tempfile::TempDir,
    WebhookRuntime,
    Arc<SqlOutbox>,
    Arc<LocalConversationStore>,
    Uuid,
) {
    let root = tempfile::tempdir().unwrap();
    let private = root.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let credentials = Arc::new(SignInStore::new(Arc::new(
        nessa_auth_adapters::local::RegistryFile::open(
            &private,
            "auth.json",
            Arc::new(CedarPolicyEvaluator::new().unwrap()),
        )
        .unwrap(),
    )));
    credentials
        .bootstrap(BootstrapRequest {
            gateway_id: "gateway".into(),
            organization: OrganizationInputDto { id: "org".into() },
            principal: PrincipalInputDto {
                id: "owner".into(),
                kind: PrincipalKindDto::Human,
                display_name: Some("Owner".into()),
            },
            membership: MembershipInputDto {
                id: "owner-member".into(),
                principal_id: "owner".into(),
                organization_id: "org".into(),
                role: MembershipRoleDto::Admin,
                state: MembershipStateDto::Active,
            },
            credential_id: "owner-cred".into(),
            issued_at: 1,
            expires_at: None,
            grants: vec![grant("organization.manage")],
        })
        .unwrap();
    let store = Arc::new(
        SqlOutbox::open(
            &private.join("outbox.db"),
            private.join("audit"),
            clock.clone(),
        )
        .unwrap(),
    );
    let conversations = Arc::new(
        LocalConversationStore::open(&private.join("conversations.db"))
            .unwrap()
            .with_access_policy(Arc::new(CedarConversationAccessPolicy::new().unwrap())),
    );
    let config = crate::webhooks::infrastructure::ConfiguredWebhook {
        principal: PrincipalId::new("hook-principal").unwrap(),
        registration: RegistrationConfig {
            destination: Destination::parse("https://recipient.test/hook").unwrap(),
            key: Arc::new(MacKey::new([9; 32])),
        },
    };
    let runtime = WebhookRuntime::new(
        vec![config],
        credentials.clone(),
        credentials.clone(),
        store.clone(),
        clock,
    )
    .unwrap();
    let issue_outcome = runtime
        .issue(IssueCredentialRequest {
            purpose: CredentialIssuePurpose::Webhook,
            request_id: "issue-hook".into(),
            issuer_principal_id: "owner".into(),
            credential_id: "hook-cred".into(),
            principal: PrincipalInputDto {
                id: "hook-principal".into(),
                kind: PrincipalKindDto::Integration,
                display_name: None,
            },
            membership: MembershipInputDto {
                id: "hook-member".into(),
                principal_id: "hook-principal".into(),
                organization_id: "org".into(),
                role: MembershipRoleDto::Member,
                state: MembershipStateDto::Active,
            },
            audience_id: "gateway".into(),
            issued_at: 10,
            expires_at: Some(1_000_000),
            grants: vec![grant("sessions.history")],
        })
        .await
        .unwrap();
    assert!(matches!(
        issue_outcome,
        IssueCredentialOutcome::ExistingSecretUnavailable { .. }
    ));
    let registration = store
        .registration(CredentialId::new("hook-cred").unwrap())
        .await
        .unwrap()
        .unwrap();
    (root, runtime, store, conversations, registration.id)
}

fn make_scope(registration_id: Uuid, conversation: &ConversationId, inc: &str) -> Scope {
    Scope::new(
        Id::new(registration_id.to_string()).unwrap(),
        Id::new("source").unwrap(),
        Id::new(conversation.to_string()).unwrap(),
        Id::new(inc).unwrap(),
        Id::new("schema").unwrap(),
        Id::new("epoch-1").unwrap(),
    )
}

#[tokio::test]
async fn grants_capacity_failure_is_isolated_and_metadata_failure_is_fatal() {
    let clock = Arc::new(AdjustableClock(AtomicU64::new(10_000)));
    let (_root, runtime, _store, conversations, _registration_id) =
        setup_runtime_with_webhook(clock.clone()).await;
    let http = Arc::new(CountingRefusingHttp {
        prepare_calls: AtomicUsize::new(0),
        failure: PrepareFailure::Unavailable,
    });
    let capacity_dependencies = DeliveryDependencies {
        grants: Arc::new(FailingGrants(|| ConversationError::Capacity)),
        conversations: conversations.clone(),
        source: Arc::new(UnavailableSource),
        policy: Arc::new(CedarConversationAccessPolicy::new().unwrap()),
        capacity: Arc::new(Semaphore::new(4)),
        gateway: Resource::new(
            OrganizationId::new("org").unwrap(),
            ResourceId::new("gateway").unwrap(),
        ),
        http: http.clone(),
    };

    runtime
        .delivery_cycle(&capacity_dependencies, QueueInitiator::Live)
        .await
        .expect("capacity refusal must not kill the runtime");
    assert!(runtime.accepting_delivery());
    assert_eq!(
        runtime.status().last_refusal,
        Some(WebhookRefusal::SourceUnavailable)
    );

    let metadata_dependencies = DeliveryDependencies {
        grants: Arc::new(FailingGrants(|| ConversationError::Metadata)),
        conversations,
        source: Arc::new(UnavailableSource),
        policy: Arc::new(CedarConversationAccessPolicy::new().unwrap()),
        capacity: Arc::new(Semaphore::new(4)),
        gateway: Resource::new(
            OrganizationId::new("org").unwrap(),
            ResourceId::new("gateway").unwrap(),
        ),
        http,
    };
    assert!(matches!(
        runtime
            .delivery_cycle(&metadata_dependencies, QueueInitiator::Live)
            .await,
        Err(CycleFailure::Fatal)
    ));
    runtime.shutdown().await.unwrap();
}

#[tokio::test]
async fn reset_required_checkpoint_skips_http_prepare() {
    let clock = Arc::new(AdjustableClock(AtomicU64::new(10_000)));
    let (_root, runtime, store, conversations, registration_id) =
        setup_runtime_with_webhook(clock.clone()).await;
    let conversation = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    let scope_one = make_scope(registration_id, &conversation, "inc-1");
    let scope_two = make_scope(registration_id, &conversation, "inc-2");
    let body = record_message(
        Uuid::new_v4(),
        10_000,
        &conversation.to_string(),
        scope_one.incarnation().as_str(),
        1,
        "{}",
    )
    .unwrap();
    store
        .queue(QueuedRecord {
            registration: registration_id,
            conversation: conversation.clone(),
            scope: scope_one,
            expected_source: None,
            capture: None,
            expected_after: 0,
            position: 1,
            epoch: 1,
            body: body.body().to_vec(),
            id: body.id(),
            observed_at_ms: 10_000,
            initiator: QueueInitiator::Live,
        })
        .await
        .unwrap();
    let pending = store
        .due(10_000)
        .await
        .unwrap()
        .into_iter()
        .next()
        .expect("queued delivery");
    let checkpoint = store
        .source_checkpoint(registration_id, conversation.clone())
        .await
        .unwrap();
    let reset = store
        .source_after(
            registration_id,
            conversation.clone(),
            checkpoint,
            scope_two,
            QueueInitiator::Live,
            10_001,
        )
        .await;
    assert_eq!(reset, Err(OutboxError::ResetRequired));

    let http = Arc::new(CountingRefusingHttp {
        prepare_calls: AtomicUsize::new(0),
        failure: PrepareFailure::Destination,
    });
    let dependencies = DeliveryDependencies {
        grants: Arc::new(FailingGrants(|| ConversationError::Metadata)),
        conversations,
        source: Arc::new(UnavailableSource),
        policy: Arc::new(CedarConversationAccessPolicy::new().unwrap()),
        capacity: Arc::new(Semaphore::new(4)),
        gateway: Resource::new(
            OrganizationId::new("org").unwrap(),
            ResourceId::new("gateway").unwrap(),
        ),
        http: http.clone(),
    };

    runtime
        .send_pending(&dependencies, pending)
        .await
        .expect("reset_required returns Ok");
    assert_eq!(http.prepare_calls.load(Ordering::SeqCst), 0);
    runtime.shutdown().await.unwrap();
}

#[tokio::test]
async fn prepare_failure_records_refusal_and_registration_backoff_prevents_retry_storm() {
    let clock = Arc::new(AdjustableClock(AtomicU64::new(10_000)));
    let (_root, runtime, store, conversations, registration_id) =
        setup_runtime_with_webhook(clock.clone()).await;
    let conversation = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    let scope = make_scope(registration_id, &conversation, "inc-1");
    let body = record_message(
        Uuid::new_v4(),
        10_000,
        &conversation.to_string(),
        scope.incarnation().as_str(),
        1,
        "{}",
    )
    .unwrap();
    store
        .queue(QueuedRecord {
            registration: registration_id,
            conversation: conversation.clone(),
            scope,
            expected_source: None,
            capture: None,
            expected_after: 0,
            position: 1,
            epoch: 1,
            body: body.body().to_vec(),
            id: body.id(),
            observed_at_ms: 10_000,
            initiator: QueueInitiator::Live,
        })
        .await
        .unwrap();
    let http = Arc::new(CountingRefusingHttp {
        prepare_calls: AtomicUsize::new(0),
        failure: PrepareFailure::Destination,
    });
    let dependencies = DeliveryDependencies {
        grants: Arc::new(FailingGrants(|| ConversationError::Metadata)),
        conversations,
        source: Arc::new(UnavailableSource),
        policy: Arc::new(CedarConversationAccessPolicy::new().unwrap()),
        capacity: Arc::new(Semaphore::new(4)),
        gateway: Resource::new(
            OrganizationId::new("org").unwrap(),
            ResourceId::new("gateway").unwrap(),
        ),
        http: http.clone(),
    };
    let pending = store
        .due(10_000)
        .await
        .unwrap()
        .into_iter()
        .next()
        .expect("queued delivery");

    runtime
        .send_pending(&dependencies, pending)
        .await
        .expect("prepare refusal returns Ok");
    assert_eq!(http.prepare_calls.load(Ordering::SeqCst), 1);
    assert_eq!(
        runtime.status().last_refusal,
        Some(WebhookRefusal::DestinationRefused)
    );
    assert!(!runtime.registration_backed_off(registration_id, 10_500));

    runtime.record_registration_failure(registration_id);
    assert!(runtime.registration_backed_off(registration_id, 10_000));
    assert!(runtime.registration_backed_off(registration_id, 10_999));
    assert!(!runtime.registration_backed_off(registration_id, 11_000));

    runtime
        .delivery_cycle(&dependencies, QueueInitiator::Live)
        .await
        .unwrap();
    assert_eq!(
        http.prepare_calls.load(Ordering::SeqCst),
        1,
        "backed-off registration must not storm http.prepare"
    );

    clock.0.store(11_000, Ordering::SeqCst);
    runtime.record_registration_failure(registration_id);
    assert!(runtime.registration_backed_off(registration_id, 12_999));
    assert!(!runtime.registration_backed_off(registration_id, 13_000));

    runtime.clear_registration_backoff(registration_id);
    assert!(!runtime.registration_backed_off(registration_id, 12_000));
    runtime.shutdown().await.unwrap();
}

use super::super::*;
use super::shared_use::SharedToolCall;
use crate::application::{
    ConversationFuture, ReceivedCursor, RequestShape, RequestedConversation, ResourceShare,
    ResourceShareChange, ResourceShareReceipt, ResourceShareTransition, ResourceShares,
    ShareAnswer, ShareAsk, SharedTarget,
};
use crate::conversation_test_support::fixture_with_policy;
use crate::infrastructure::CedarConversationAccessPolicy;
use nessa_agent_domain::agent_execution::executions::{Initiator, SharedInitiator};
use nessa_agent_ports::agent_execution::sessions::NoteDelivery;
use nessa_auth_ports::{
    application::{
        ports::AccessError,
        resource_shares::{ShareRole, ShareRow, ShareRows, SharedKind, SharedResource},
    },
    domain::{OrganizationId, OwnerRef, PrincipalId},
};
use std::sync::atomic::Ordering;
use std::sync::Mutex;
use uuid::Uuid;

fn fixture_with_policy_and_wiring(
    access_policy: Arc<dyn crate::application::ConversationAccessPolicyEvaluator>,
    wiring: crate::application::ConversationWiring,
) -> (
    ConversationService,
    Arc<crate::conversation_test_support::ProviderFactory>,
) {
    use crate::conversation_test_support::{
        mode_agents, AcceptingAudit, AcceptingCreationAudit, AcceptingDeletionAudit,
        AcceptingModeAudit, MemoryListing, MemoryRepository, MemorySummaries, ProviderFactory,
        RecordingFileLinkAudit, RecordingTurnOriginAudit, TestClock, DELETION_BUDGETS,
    };
    let summaries = Arc::new(MemorySummaries::default());
    let repository = Arc::new(MemoryRepository::default());
    let provider = Arc::new(ProviderFactory::default());
    let service = ConversationService::with_wiring(
        crate::application::ConversationDependencies {
            input_files: None,
            access_policy,
            agents: mode_agents(provider.clone(), Arc::new(AcceptingAudit)),
            storage: Arc::new(nessa_session_store::InMemoryStorage::new()),
            metadata: repository.clone(),
            mode_audit: Arc::new(AcceptingModeAudit),
            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: summaries.clone(),
            listing: Arc::new(MemoryListing {
                repository,
                summaries,
            }),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: crate::application::ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        crate::application::ConversationLimits::default(),
        None,
        wiring,
    )
    .unwrap();
    (service, provider)
}

struct SharedWithKai;

impl ShareRows for SharedWithKai {
    fn reaching(
        &self,
        _: &OrganizationId,
        _: SharedResource<'_>,
    ) -> Result<Vec<ShareRow>, AccessError> {
        Ok(vec![ShareRow {
            subject: OwnerRef::Person(PrincipalId::new("kai").unwrap()),
            role: ShareRole::Use,
            ends_at_ms: None,
        }])
    }
}

struct Members;

impl nessa_auth_ports::application::group_admin::GroupClosureReader for Members {
    fn closure(
        &self,
        _: &OrganizationId,
        _: &PrincipalId,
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

fn as_person(who: &str, action: &str) -> ConversationCaller {
    ConversationCaller {
        organization_id: OrganizationId::new("org").unwrap(),
        principal_id: PrincipalId::new(who).unwrap(),
        surface_id: "panel".into(),
        action_id: action.into(),
        person: None,
    }
}

#[tokio::test]
async fn a_person_a_chat_is_shared_with_reads_it_without_opening_it_and_changes_nothing() {
    let policy = CedarConversationAccessPolicy::new()
        .unwrap()
        .with_groups(Arc::new(Members))
        .with_shares(Arc::new(SharedWithKai));
    let (service, provider) = fixture_with_policy(Arc::new(policy));
    let id = ConversationId::new(&uuid::Uuid::from_u128(81).to_string()).unwrap();
    service
        .create(
            id.clone(),
            as_person("person", "create"),
            RequestedConversation::default(),
        )
        .await
        .unwrap();
    service
        .close(id.clone(), as_person("person", "close"))
        .await
        .unwrap();
    let opens = provider.open_calls.load(Ordering::SeqCst);

    let read = service.read(id.clone(), as_person("kai", "read")).await;
    assert!(read.is_ok(), "{read:?}");
    assert_eq!(
        provider.open_calls.load(Ordering::SeqCst),
        opens,
        "a sharee's read never starts the owner's agent"
    );
    assert!(matches!(
        service.read(id.clone(), as_person("ana", "read")).await,
        Err(ConversationError::NotFound)
    ));
    assert!(service
        .archive(id.clone(), as_person("kai", "archive"), true)
        .await
        .is_err());
    assert!(service
        .set_approval_mode(
            id.clone(),
            as_person("kai", "mode"),
            ConversationApprovalMode::Auto
        )
        .await
        .is_err());

    assert!(service
        .read(id.clone(), as_person("person", "read"))
        .await
        .is_ok());
    assert!(
        provider.open_calls.load(Ordering::SeqCst) > opens,
        "the owner's read opens it"
    );
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_artstore_011_a_share_reads_only_through_a_live_link() {
    use crate::conversation_test_support::{memory_chat_artifacts_wiring, publish_named};
    use nessa_agent_ports::agent_execution::{permissions::ActionContext, sessions::ArtifactId};
    let policy = CedarConversationAccessPolicy::new()
        .unwrap()
        .with_groups(Arc::new(Members))
        .with_shares(Arc::new(SharedWithKai));
    let (store, chat_parts, built_artifacts) = memory_chat_artifacts_wiring();
    let (service, _provider) = fixture_with_policy_and_wiring(
        Arc::new(policy),
        crate::application::ConversationWiring {
            chat_parts: Some(chat_parts),
            ..Default::default()
        },
    );
    let artifacts = built_artifacts.get();
    let id = ConversationId::new(&uuid::Uuid::from_u128(83).to_string()).unwrap();
    service
        .create(
            id.clone(),
            as_person("person", "create"),
            RequestedConversation::default(),
        )
        .await
        .unwrap();
    let record = super::super::super::load_conversation(service.inner.metadata.as_ref(), &id)
        .await
        .unwrap()
        .unwrap();
    publish_named(&store, &record, 1).await;
    let artifact = ArtifactId::from_bytes([1; 16]);
    let read = |who: &'static str| {
        let (artifacts, id) = (artifacts.clone(), id.clone());
        async move {
            artifacts
                .artifact_versions(
                    &nessa_chat_artifacts::ArtifactReach::Chat(
                        id.clone(),
                        nessa_chat_artifacts::CommentReader::Checked,
                    ),
                    &nessa_chat_ports::ChatCaller::from(&as_person(who, "read")),
                    &artifact,
                )
                .await
        }
    };
    assert!(read("kai").await.is_ok());
    assert!(matches!(
        read("ana").await,
        Err(nessa_chat_ports::ChatPortError::NotFound)
    ));
    store
        .unlink(
            artifact,
            id.clone(),
            ActionContext::new("person", "panel", "unlink").unwrap(),
            nessa_artifacts::application::UnlinkBy::ArtifactOwner,
            2,
        )
        .await
        .unwrap();
    assert!(matches!(
        read("kai").await,
        Err(nessa_chat_ports::ChatPortError::ArtifactNotFound)
    ));
    assert!(store.artifact(artifact).await.unwrap().is_some());
    service.shutdown().await.unwrap();
}

#[derive(Default)]
struct CountedShares(
    std::sync::atomic::AtomicUsize,
    std::sync::Mutex<Vec<(String, ResourceShareReceipt)>>,
);

impl ResourceShares for CountedShares {
    fn change_share(
        &self,
        change: ResourceShareChange,
    ) -> ConversationFuture<'_, ResourceShareReceipt> {
        let made = self.0.fetch_add(1, Ordering::SeqCst) as u64 + 1;
        let receipt = ResourceShareReceipt {
            applied: true,
            revision: Some(made),
        };
        self.1.lock().unwrap().push((change.request, receipt));
        Box::pin(async move { Ok(receipt) })
    }

    fn replayed<'a>(
        &'a self,
        _: &'a SharedTarget,
        _: &'a PrincipalId,
        request: &'a str,
    ) -> ConversationFuture<'a, Option<ResourceShareReceipt>> {
        let stored = self
            .1
            .lock()
            .unwrap()
            .iter()
            .find(|(made, _)| made == request)
            .map(|(_, receipt)| *receipt);
        Box::pin(async move { Ok(stored) })
    }

    fn shares_of<'a>(&'a self, _: &'a SharedTarget) -> ConversationFuture<'a, Vec<ResourceShare>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn shared_with<'a>(
        &'a self,
        _: &'a OrganizationId,
        _: &'a [OwnerRef],
        _: Option<&'a ReceivedCursor>,
        _: usize,
    ) -> ConversationFuture<'a, Vec<ResourceShare>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn live_org_qualified_subjects<'a>(
        &'a self,
        _: &'a OrganizationId,
        _: u64,
    ) -> ConversationFuture<'a, Vec<crate::application::OrgQualifiedShareSubject>> {
        Box::pin(async { Ok(Vec::new()) })
    }
}

#[tokio::test]
async fn a_share_change_waits_for_an_owner_move_to_finish() {
    let shares = Arc::new(CountedShares::default());
    let (service, _) = fixture_with_policy_and_wiring(
        crate::conversation_test_support::access_policy(),
        crate::application::ConversationWiring {
            resource_shares: Some(shares.clone()),
            ..Default::default()
        },
    );
    let id = ConversationId::new(&uuid::Uuid::from_u128(82).to_string()).unwrap();
    service
        .create(
            id.clone(),
            as_person("person", "create"),
            RequestedConversation::default(),
        )
        .await
        .unwrap();
    let moving = service.inner.owner_moves.moving().await;
    let ask = ShareAsk {
        kind: SharedKind::Conversation,
        id: id.to_string(),
        subject: OwnerRef::Person(PrincipalId::new("kai").unwrap()),
        transition: ResourceShareTransition::Grant {
            role: ShareRole::Read,
            ends_at_ms: None,
        },
        expected_revision: None,
        enterprise_subject: false,
    };
    let change = {
        let service = service.clone();
        tokio::spawn(async move {
            service
                .share_change(&as_person("person", "share"), ask, 1_000, eligible())
                .await
        })
    };
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    assert_eq!(
        shares.0.load(Ordering::SeqCst),
        0,
        "written during an owner move"
    );
    drop(moving);
    assert!(matches!(
        change.await.unwrap().unwrap(),
        ShareAnswer::Done(ResourceShareReceipt { applied: true, .. })
    ));
    assert_eq!(shares.0.load(Ordering::SeqCst), 1);
    service.shutdown().await.unwrap();
}

async fn eligible() -> Result<bool, ConversationError> {
    Ok(true)
}

async fn never_asked() -> Result<bool, ConversationError> {
    panic!("a retried or revoking request asked whether its subject is eligible")
}

async fn shared_chat(n: u128) -> (ConversationService, Arc<CountedShares>, ConversationId) {
    let shares = Arc::new(CountedShares::default());
    let (service, _) = fixture_with_policy_and_wiring(
        crate::conversation_test_support::access_policy(),
        crate::application::ConversationWiring {
            resource_shares: Some(shares.clone()),
            ..Default::default()
        },
    );
    let id = ConversationId::new(&uuid::Uuid::from_u128(n).to_string()).unwrap();
    service
        .create(
            id.clone(),
            as_person("person", "create"),
            RequestedConversation::default(),
        )
        .await
        .unwrap();
    (service, shares, id)
}

fn ask(id: &ConversationId, who: &str, transition: ResourceShareTransition) -> ShareAsk {
    ShareAsk {
        kind: SharedKind::Conversation,
        id: id.to_string(),
        subject: OwnerRef::Person(PrincipalId::new(who).unwrap()),
        transition,
        expected_revision: None,
        enterprise_subject: false,
    }
}

fn read_grant() -> ResourceShareTransition {
    ResourceShareTransition::Grant {
        role: ShareRole::Read,
        ends_at_ms: None,
    }
}

#[tokio::test]
async fn a_retried_grant_answers_its_receipt_before_its_subject_is_checked() {
    let (service, shares, id) = shared_chat(83).await;
    let owner = as_person("person", "r1");
    let made = service
        .share_change(&owner, ask(&id, "kai", read_grant()), 1_000, eligible())
        .await
        .unwrap();
    assert_eq!(
        service
            .share_change(&owner, ask(&id, "kai", read_grant()), 2_000, never_asked())
            .await
            .unwrap(),
        made
    );
    assert_eq!(
        service
            .share_change(
                &as_person("person", "r2"),
                ask(&id, "ana", read_grant()),
                2_000,
                async { Ok(false) },
            )
            .await
            .unwrap(),
        ShareAnswer::SubjectNotFound
    );
    assert_eq!(shares.0.load(Ordering::SeqCst), 1);
    assert!(matches!(
        service
            .share_change(
                &as_person("kai", "r1"),
                ask(&id, "ana", read_grant()),
                2_000,
                eligible()
            )
            .await,
        Err(ConversationError::NotFound)
    ));
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn an_owner_stops_a_share_that_names_them_but_never_grants_one() {
    let (service, shares, id) = shared_chat(84).await;
    assert!(matches!(
        service
            .share_change(
                &as_person("person", "self"),
                ask(&id, "person", read_grant()),
                1_000,
                eligible()
            )
            .await,
        Err(ConversationError::Deleted | ConversationError::NotFound)
    ));
    assert!(matches!(
        service
            .share_change(
                &as_person("person", "stop"),
                ask(&id, "person", ResourceShareTransition::Revoke),
                1_000,
                never_asked(),
            )
            .await
            .unwrap(),
        ShareAnswer::Done(_)
    ));
    assert_eq!(shares.0.load(Ordering::SeqCst), 1);
    service.shutdown().await.unwrap();
}

struct KaiShare(std::sync::Mutex<Option<ShareRole>>);

impl ShareRows for KaiShare {
    fn reaching(
        &self,
        _: &OrganizationId,
        _: SharedResource<'_>,
    ) -> Result<Vec<ShareRow>, AccessError> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .map(|role| ShareRow {
                subject: OwnerRef::Person(PrincipalId::new("kai").unwrap()),
                role,
                ends_at_ms: None,
            })
            .into_iter()
            .collect())
    }
}

async fn kai_notes(
    service: &ConversationService,
    id: &ConversationId,
    request: &str,
) -> Result<NoteDelivery, ConversationError> {
    let kai = as_person("kai", request);
    service
        .leave_attributed_note(
            id.clone(),
            as_person("person", request),
            kai.actor().unwrap(),
            Initiator::Shared(SharedInitiator::new("kai").unwrap()),
            format!("note {request}"),
            NoteDelivery::NextTurn,
        )
        .await
        .map(|(note, _)| note.delivery)
}

#[tokio::test]
async fn a_sharees_note_is_checked_and_written_under_the_share_guard() {
    let rows = Arc::new(KaiShare(std::sync::Mutex::new(Some(ShareRole::Comment))));
    let policy = CedarConversationAccessPolicy::new()
        .unwrap()
        .with_groups(Arc::new(Members))
        .with_shares(rows.clone());
    let (service, _) = fixture_with_policy(Arc::new(policy));
    let id = ConversationId::new(&uuid::Uuid::from_u128(85).to_string()).unwrap();
    service
        .create(
            id.clone(),
            as_person("person", "create"),
            RequestedConversation::default(),
        )
        .await
        .unwrap();

    assert_eq!(
        kai_notes(&service, &id, "n1").await.unwrap(),
        NoteDelivery::RecordOnly,
        "a comment share's note is saved and never passed to the agent"
    );

    let writing = Arc::clone(&service.inner.sharing.share_guard)
        .write_owned()
        .await;
    let waiting = {
        let service = service.clone();
        let id = id.clone();
        tokio::spawn(async move { kai_notes(&service, &id, "n2").await })
    };
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    assert!(
        !waiting.is_finished(),
        "a note was written during a share write"
    );
    *rows.0.lock().unwrap() = None;
    drop(writing);
    assert!(matches!(
        waiting.await.unwrap(),
        Err(ConversationError::Revoked)
    ));
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_sharees_retried_note_answers_its_first_note_across_a_share_change() {
    let rows = Arc::new(KaiShare(std::sync::Mutex::new(Some(ShareRole::Comment))));
    let policy = CedarConversationAccessPolicy::new()
        .unwrap()
        .with_groups(Arc::new(Members))
        .with_shares(rows.clone())
        .with_billings(Arc::new(OnApiKey));
    let (service, _) = fixture_with_policy(Arc::new(policy));
    let id = ConversationId::new(&uuid::Uuid::from_u128(88).to_string()).unwrap();
    service
        .create(
            id.clone(),
            as_person("person", "create"),
            RequestedConversation::default(),
        )
        .await
        .unwrap();

    assert_eq!(
        kai_notes(&service, &id, "c1").await.unwrap(),
        NoteDelivery::RecordOnly
    );
    *rows.0.lock().unwrap() = Some(ShareRole::Use);
    assert_eq!(
        kai_notes(&service, &id, "c1").await.unwrap(),
        NoteDelivery::RecordOnly,
        "a retry after an upgrade is its first note"
    );
    assert_eq!(
        kai_notes(&service, &id, "u1").await.unwrap(),
        NoteDelivery::NextTurn,
        "a new note under a use share waits for a turn"
    );
    *rows.0.lock().unwrap() = Some(ShareRole::Comment);
    assert_eq!(
        kai_notes(&service, &id, "u1").await.unwrap(),
        NoteDelivery::NextTurn,
        "a retry after a downgrade is its first note"
    );
    *rows.0.lock().unwrap() = None;
    assert!(matches!(
        kai_notes(&service, &id, "u1").await,
        Err(ConversationError::Revoked)
    ));
    service.shutdown().await.unwrap();
}

struct OnApiKey;

impl crate::application::AgentBillings for OnApiKey {
    fn billing(
        &self,
        _: Option<&ConversationId>,
        _: &nessa_auth_ports::domain::Owner,
        _: nessa_types::agents::AgentId,
    ) -> Result<crate::application::AgentBilling, AccessError> {
        Ok(crate::application::AgentBilling::ApiKey)
    }
}

#[tokio::test]
async fn a_shared_commands_effect_is_asked_again_and_applied_under_the_share_guard() {
    let rows = Arc::new(KaiShare(std::sync::Mutex::new(Some(ShareRole::Use))));
    let policy = CedarConversationAccessPolicy::new()
        .unwrap()
        .with_groups(Arc::new(Members))
        .with_shares(rows.clone())
        .with_billings(Arc::new(OnApiKey));
    let (service, _) = fixture_with_policy(Arc::new(policy));
    let id = ConversationId::new(&uuid::Uuid::from_u128(86).to_string()).unwrap();
    service
        .create(
            id.clone(),
            as_person("person", "create"),
            RequestedConversation::default(),
        )
        .await
        .unwrap();
    let shared = ConversationCaller {
        person: Some(PrincipalId::new("kai").unwrap()),
        ..as_person("person", "stop")
    };

    assert!(service
        .shared_effect(&id, &as_person("person", "own"))
        .await
        .unwrap()
        .is_none());
    let hold = service.shared_effect(&id, &shared).await.unwrap();
    assert!(hold.is_some());
    let write = {
        let guard = Arc::clone(&service.inner.sharing.share_guard);
        tokio::spawn(async move { drop(guard.write_owned().await) })
    };
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    assert!(
        !write.is_finished(),
        "a share write landed during an effect"
    );
    drop(hold);
    write.await.unwrap();

    *rows.0.lock().unwrap() = Some(ShareRole::Comment);
    assert!(matches!(
        service.shared_effect(&id, &shared).await,
        Err(ConversationError::Revoked)
    ));
    service.shutdown().await.unwrap();
}

struct StillRegistry;

impl nessa_auth_ports::application::ports::RegistryFence for StillRegistry {
    fn steady(&self) -> nessa_auth_ports::application::ports::PortFuture<'_, Box<dyn Send>> {
        Box::pin(async { Ok(Box::new(()) as Box<dyn Send>) })
    }
}

#[derive(Default)]
struct LastingNotices(std::sync::Mutex<Vec<std::sync::mpsc::Sender<u64>>>);

impl nessa_auth_ports::application::credential_admin::AuthRevisionSource for LastingNotices {
    fn revision(&self) -> Result<u64, AccessError> {
        Ok(1)
    }

    fn subscribe(&self) -> Result<std::sync::mpsc::Receiver<u64>, AccessError> {
        let (sender, receiver) = std::sync::mpsc::channel();
        self.0.lock().unwrap().push(sender);
        Ok(receiver)
    }
}

#[test]
fn following_the_registry_never_holds_the_runtime_open() {
    let registry = Arc::new(LastingNotices::default());
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(async {
        let (service, _) = fixture_with_policy_and_wiring(
            crate::conversation_test_support::access_policy(),
            crate::application::ConversationWiring {
                shared_use: Some(crate::application::SharedUseWiring {
                    fence: Arc::new(StillRegistry),
                    revisions: registry.clone(),
                    rows: Arc::new(SharedWithKai),
                }),
                ..Default::default()
            },
        );
        service.shutdown().await.unwrap();
    });
    let (stopped, stopping) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        drop(runtime);
        let _ = stopped.send(());
    });
    assert!(
        stopping
            .recv_timeout(std::time::Duration::from_secs(10))
            .is_ok(),
        "the runtime waited on the registry's change notice"
    );
    assert_eq!(registry.0.lock().unwrap().len(), 1);
}

#[derive(Default)]
struct KeptDecisions {
    kept: std::sync::Mutex<Vec<crate::application::DriveToolAuditRecord>>,
    refuse: std::sync::atomic::AtomicBool,
}

impl crate::application::DriveToolAudit for KeptDecisions {
    fn record(
        &self,
        record: crate::application::DriveToolAuditRecord,
    ) -> ConversationFuture<'_, ()> {
        let refused = self.refuse.load(Ordering::SeqCst);
        if !refused {
            self.kept.lock().unwrap().push(record);
        }
        Box::pin(async move {
            if refused {
                Err(ConversationError::Audit)
            } else {
                Ok(())
            }
        })
    }
}

struct NoGrants;

impl crate::application::ShareGrants for NoGrants {
    fn held_grant<'a>(
        &'a self,
        _: &'a ConversationId,
        _: &'a str,
    ) -> ConversationFuture<'a, Option<crate::application::HeldGrant>> {
        Box::pin(async { Err(ConversationError::Unavailable) })
    }
    fn change(
        &self,
        _: crate::application::ShareGrantChange,
    ) -> ConversationFuture<'_, crate::application::ShareGrantReceipt> {
        Box::pin(async { Err(ConversationError::Unavailable) })
    }
    fn grants<'a>(
        &'a self,
        _: &'a ConversationId,
    ) -> ConversationFuture<'a, crate::application::ShareGrantList> {
        Box::pin(async { Err(ConversationError::Unavailable) })
    }
    fn policy_at<'a>(
        &'a self,
        _: &'a ConversationId,
        _: &'a str,
        _: u64,
    ) -> ConversationFuture<'a, Option<crate::domain::ToolPolicy>> {
        Box::pin(async { Err(ConversationError::Unavailable) })
    }
    fn hold_revision<'a>(
        &'a self,
        _: &'a ConversationId,
        _: &'a str,
        _: u64,
    ) -> ConversationFuture<'a, crate::application::RevisionHold> {
        Box::pin(async { Err(ConversationError::Unavailable) })
    }
}

#[tokio::test]
async fn a_shared_calls_decision_is_recorded_with_its_policies_before_it_answers() {
    let rows = Arc::new(KaiShare(std::sync::Mutex::new(Some(ShareRole::Use))));
    let policy = CedarConversationAccessPolicy::new()
        .unwrap()
        .with_groups(Arc::new(Members))
        .with_shares(rows.clone())
        .with_billings(Arc::new(OnApiKey));
    let audit = Arc::new(KeptDecisions::default());
    let (service, _) = fixture_with_policy_and_wiring(
        Arc::new(policy),
        crate::application::ConversationWiring {
            drive_tools: Some(crate::application::DriveTools {
                grants: Arc::new(NoGrants),
                evaluator: Arc::new(
                    crate::infrastructure::CedarToolPolicyEvaluator::new().unwrap(),
                ),
                audit: audit.clone(),
            }),
            ..Default::default()
        },
    );
    let id = ConversationId::new(&uuid::Uuid::from_u128(87).to_string()).unwrap();
    service
        .create(
            id.clone(),
            as_person("person", "create"),
            RequestedConversation::default(),
        )
        .await
        .unwrap();
    let call = |name| SharedToolCall {
        turn: Some("turn-1"),
        call: name,
        tool: "Bash",
    };

    assert!(service.shared_call(&id, "kai", call("c1")).await.unwrap());
    *rows.0.lock().unwrap() = Some(ShareRole::Comment);
    assert!(!service.shared_call(&id, "kai", call("c2")).await.unwrap());
    {
        let kept = audit.kept.lock().unwrap();
        assert_eq!(kept.len(), 2);
        assert!(kept[0].allowed);
        assert_eq!(kept[0].authority, crate::application::DriveAuthority::Share);
        assert_eq!(kept[0].initiator_principal_id, "kai");
        assert_eq!(kept[0].turn.as_deref(), Some("turn-1"));
        assert_eq!(kept[0].rules, vec!["share.drive".to_owned()]);
        assert!(!kept[1].allowed);
        assert!(kept[1].reason.is_some());
    }

    *rows.0.lock().unwrap() = Some(ShareRole::Use);
    audit.refuse.store(true, Ordering::SeqCst);
    assert!(service.shared_call(&id, "kai", call("c3")).await.is_err());
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_shared_command_opens_the_chat_on_its_share_whoever_it_is_opened_as() {
    let rows = Arc::new(KaiShare(std::sync::Mutex::new(Some(ShareRole::Comment))));
    let policy = CedarConversationAccessPolicy::new()
        .unwrap()
        .with_groups(Arc::new(Members))
        .with_shares(rows.clone());
    let (service, _) = fixture_with_policy(Arc::new(policy));
    let id = ConversationId::new(&uuid::Uuid::from_u128(88).to_string()).unwrap();
    service
        .create(
            id.clone(),
            as_person("person", "create"),
            RequestedConversation::default(),
        )
        .await
        .unwrap();
    let opened_as_one_who_left = |request: &str| ConversationCaller {
        person: Some(PrincipalId::new("kai").unwrap()),
        ..as_person("left-the-team", request)
    };
    let note = |request: &'static str| {
        let service = service.clone();
        let id = id.clone();
        let access = opened_as_one_who_left(request);
        async move {
            service
                .leave_attributed_note(
                    id,
                    access,
                    as_person("kai", request).actor().unwrap(),
                    Initiator::Shared(SharedInitiator::new("kai").unwrap()),
                    "hello".into(),
                    NoteDelivery::RecordOnly,
                )
                .await
        }
    };
    assert!(note("n1").await.is_ok());
    *rows.0.lock().unwrap() = None;
    assert!(note("n2").await.is_err());
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn command_standing_distinguishes_comment_only_shares_from_other_drive_refusals() {
    let rows = Arc::new(KaiShare(Mutex::new(Some(ShareRole::Comment))));
    let api_key_policy = CedarConversationAccessPolicy::new()
        .unwrap()
        .with_groups(Arc::new(Members))
        .with_shares(rows.clone())
        .with_billings(Arc::new(OnApiKey));
    let (api_key_service, _) = fixture_with_policy(Arc::new(api_key_policy));
    let id = ConversationId::new(&Uuid::from_u128(91).to_string()).unwrap();
    api_key_service
        .create(
            id.clone(),
            as_person("person", "create"),
            RequestedConversation::default(),
        )
        .await
        .unwrap();

    let kai = as_person("kai", "send");
    assert_eq!(
        api_key_service
            .command_standing(&id, &kai, SharedUse::Drive, RequestShape::default())
            .await,
        Err(SharedRefusal::CommentOnly),
        "comment-only share driving returns CommentOnly"
    );

    *rows.0.lock().unwrap() = Some(ShareRole::Read);
    assert_eq!(
        api_key_service
            .command_standing(&id, &kai, SharedUse::Drive, RequestShape::default())
            .await,
        Err(SharedRefusal::Forbidden),
        "read-only share driving stays Forbidden"
    );
    assert_eq!(
        api_key_service
            .command_standing(&id, &kai, SharedUse::Comment, RequestShape::default())
            .await,
        Err(SharedRefusal::Forbidden),
        "read-only share commenting stays Forbidden"
    );

    *rows.0.lock().unwrap() = Some(ShareRole::Use);
    assert!(
        api_key_service
            .command_standing(&id, &kai, SharedUse::Drive, RequestShape::default())
            .await
            .is_ok(),
        "use share on api-key chat is admitted"
    );
    assert_eq!(
        api_key_service
            .command_standing(
                &id,
                &kai,
                SharedUse::Drive,
                RequestShape {
                    attachments: true,
                    ..RequestShape::default()
                },
            )
            .await,
        Err(SharedRefusal::Forbidden),
        "use share blocked by drive.text_only stays Forbidden"
    );

    let sub_policy = CedarConversationAccessPolicy::new()
        .unwrap()
        .with_groups(Arc::new(Members))
        .with_shares(rows.clone());
    let (sub_service, _) = fixture_with_policy(Arc::new(sub_policy));
    sub_service
        .create(
            id.clone(),
            as_person("person", "create"),
            RequestedConversation::default(),
        )
        .await
        .unwrap();
    assert_eq!(
        sub_service
            .command_standing(&id, &kai, SharedUse::Drive, RequestShape::default())
            .await,
        Err(SharedRefusal::Forbidden),
        "use share on non-api-key chat stays Forbidden"
    );
    *rows.0.lock().unwrap() = Some(ShareRole::Comment);
    assert_eq!(
        sub_service
            .command_standing(&id, &kai, SharedUse::Drive, RequestShape::default())
            .await,
        Err(SharedRefusal::CommentOnly),
        "comment-only share on non-api-key chat still returns CommentOnly"
    );
    *rows.0.lock().unwrap() = None;
    assert_eq!(
        sub_service
            .command_standing(&id, &kai, SharedUse::Drive, RequestShape::default())
            .await,
        Err(SharedRefusal::NotFound),
        "revoked share returns NotFound"
    );

    struct CombinedShares;
    impl ShareRows for CombinedShares {
        fn reaching(
            &self,
            _: &OrganizationId,
            _: SharedResource<'_>,
        ) -> Result<Vec<ShareRow>, AccessError> {
            Ok(vec![
                ShareRow {
                    subject: OwnerRef::Person(PrincipalId::new("kai").unwrap()),
                    role: ShareRole::Comment,
                    ends_at_ms: None,
                },
                ShareRow {
                    subject: OwnerRef::Person(PrincipalId::new("kai").unwrap()),
                    role: ShareRole::Use,
                    ends_at_ms: None,
                },
            ])
        }
    }
    let combined_policy = CedarConversationAccessPolicy::new()
        .unwrap()
        .with_groups(Arc::new(Members))
        .with_shares(Arc::new(CombinedShares));
    let (combined_service, _) = fixture_with_policy(Arc::new(combined_policy));
    combined_service
        .create(
            id.clone(),
            as_person("person", "create"),
            RequestedConversation::default(),
        )
        .await
        .unwrap();
    assert_eq!(
        combined_service
            .command_standing(&id, &kai, SharedUse::Drive, RequestShape::default())
            .await,
        Err(SharedRefusal::Forbidden),
        "combined comment + use shares on a non-api-key chat stay Forbidden, not CommentOnly"
    );

    struct BrokenShares;
    impl ShareRows for BrokenShares {
        fn reaching(
            &self,
            _: &OrganizationId,
            _: SharedResource<'_>,
        ) -> Result<Vec<ShareRow>, AccessError> {
            Err(AccessError::Unavailable)
        }
    }
    let broken_policy = CedarConversationAccessPolicy::new()
        .unwrap()
        .with_groups(Arc::new(Members))
        .with_shares(Arc::new(BrokenShares));
    let (broken_service, _) = fixture_with_policy(Arc::new(broken_policy));
    broken_service
        .create(
            id.clone(),
            as_person("person", "create"),
            RequestedConversation::default(),
        )
        .await
        .unwrap();
    assert_eq!(
        broken_service
            .command_standing(&id, &kai, SharedUse::Drive, RequestShape::default())
            .await,
        Err(SharedRefusal::Unavailable),
        "policy store failure returns Unavailable"
    );

    api_key_service.shutdown().await.unwrap();
    sub_service.shutdown().await.unwrap();
    combined_service.shutdown().await.unwrap();
    broken_service.shutdown().await.unwrap();
}

#[tokio::test]
async fn an_owners_window_lists_and_reads_a_chat_shared_with_the_owner_person() {
    struct PanelStandingForOwner;
    impl nessa_auth_ports::application::group_admin::GroupClosureReader for PanelStandingForOwner {
        fn closure(
            &self,
            _: &OrganizationId,
            principal: &PrincipalId,
        ) -> Result<nessa_auth_ports::application::group_admin::GroupClosure, AccessError> {
            let stands_for = if principal.as_str() == "surface:nessa-panel" {
                Some(PrincipalId::new("pe_owner").unwrap())
            } else {
                None
            };
            Ok(nessa_auth_ports::application::group_admin::GroupClosure {
                revision: 1,
                groups: Vec::new(),
                stands_for,
            })
        }
    }

    struct OwnerPersonShares(Vec<ResourceShare>);
    impl ShareRows for OwnerPersonShares {
        fn reaching(
            &self,
            organization: &OrganizationId,
            resource: SharedResource<'_>,
        ) -> Result<Vec<ShareRow>, AccessError> {
            Ok(self
                .0
                .iter()
                .filter(|share| {
                    &share.target.organization == organization
                        && share.target.kind == resource.kind
                        && share.target.id == resource.id
                })
                .map(|share| ShareRow {
                    subject: share.subject.clone(),
                    role: share.role,
                    ends_at_ms: share.ends_at_ms,
                })
                .collect())
        }
    }

    impl ResourceShares for OwnerPersonShares {
        fn change_share(
            &self,
            _: ResourceShareChange,
        ) -> ConversationFuture<'_, ResourceShareReceipt> {
            Box::pin(async { Err(ConversationError::Unavailable) })
        }

        fn replayed<'a>(
            &'a self,
            _: &'a SharedTarget,
            _: &'a PrincipalId,
            _: &'a str,
        ) -> ConversationFuture<'a, Option<ResourceShareReceipt>> {
            Box::pin(async { Ok(None) })
        }

        fn shares_of<'a>(
            &'a self,
            target: &'a SharedTarget,
        ) -> ConversationFuture<'a, Vec<ResourceShare>> {
            let found = self
                .0
                .iter()
                .filter(|share| &share.target == target)
                .cloned()
                .collect();
            Box::pin(async move { Ok(found) })
        }

        fn shared_with<'a>(
            &'a self,
            organization: &'a OrganizationId,
            subjects: &'a [OwnerRef],
            _: Option<&'a ReceivedCursor>,
            limit: usize,
        ) -> ConversationFuture<'a, Vec<ResourceShare>> {
            let found = self
                .0
                .iter()
                .filter(|share| {
                    &share.target.organization == organization && subjects.contains(&share.subject)
                })
                .take(limit)
                .cloned()
                .collect();
            Box::pin(async move { Ok(found) })
        }

        fn live_org_qualified_subjects<'a>(
            &'a self,
            _: &'a OrganizationId,
            _: u64,
        ) -> ConversationFuture<'a, Vec<crate::application::OrgQualifiedShareSubject>> {
            Box::pin(async { Ok(Vec::new()) })
        }
    }

    let id = ConversationId::new(&uuid::Uuid::from_u128(99).to_string()).unwrap();
    let share = ResourceShare {
        target: SharedTarget {
            organization: OrganizationId::new("org").unwrap(),
            kind: SharedKind::Conversation,
            id: id.to_string(),
        },
        subject: OwnerRef::Person(PrincipalId::new("pe_owner").unwrap()),
        role: ShareRole::Read,
        ends_at_ms: None,
        shared_by: PrincipalId::new("pe_colleague").unwrap(),
        shared_at_ms: 100,
        revision: 1,
    };
    let shares = Arc::new(OwnerPersonShares(vec![share.clone()]));
    let groups = Arc::new(PanelStandingForOwner);
    let policy = CedarConversationAccessPolicy::new()
        .unwrap()
        .with_groups(groups.clone())
        .with_shares(shares.clone());
    let (service, provider) = fixture_with_policy_and_wiring(
        Arc::new(policy),
        crate::application::ConversationWiring {
            group_closure: Some(groups),
            resource_shares: Some(shares),
            ..Default::default()
        },
    );

    service
        .create(
            id.clone(),
            as_person("pe_colleague", "create"),
            RequestedConversation::default(),
        )
        .await
        .unwrap();
    service
        .close(id.clone(), as_person("pe_colleague", "close"))
        .await
        .unwrap();
    let opens = provider.open_calls.load(Ordering::SeqCst);

    let panel_received = service
        .shares_received(&as_person("surface:nessa-panel", "received"), None)
        .await
        .unwrap();
    assert_eq!(panel_received, vec![share]);

    let stranger_received = service
        .shares_received(&as_person("pe_stranger", "received"), None)
        .await
        .unwrap();
    assert!(stranger_received.is_empty());

    let read = service
        .read(id.clone(), as_person("surface:nessa-panel", "read"))
        .await;
    assert!(read.is_ok(), "{read:?}");
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), opens);

    assert!(matches!(
        service
            .read(id.clone(), as_person("pe_stranger", "read"))
            .await,
        Err(ConversationError::NotFound)
    ));

    service.shutdown().await.unwrap();
}

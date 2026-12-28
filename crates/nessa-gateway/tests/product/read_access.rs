use super::{admit_index_rows, shared_use};
use crate::conversation::application::{
    load_conversations, ConversationError, ConversationFuture, ConversationRepository,
    OwnerTransfer, SharedUse,
};
use crate::conversation::domain::{Conversation, ConversationDeletion, Creation};
use crate::product::state::{ProductDependencies, ProductRouteState};
use nessa_agent_ports::agent_execution::sessions::StorageError;
use nessa_auth::application::owner_moves::OwnerMoves;
use nessa_auth::application::ports::Clock;
use nessa_auth::{
    domain::AudienceId, domain::OrganizationId, domain::Owner, domain::PrincipalId,
    domain::ResourceId,
};
use nessa_auth_adapters::cedar::CedarPolicyEvaluator;
use nessa_conversation_stores::infrastructure::{
    CedarConversationAccessPolicy, CedarOwnerPhonePolicyEvaluator, LocalConversationStore,
};
use nessa_conversation_stores::owner_phone_test_support::{
    fixture as phone_fixture, ActualHolding,
};
use nessa_protocol::clock::Clock as UptimeClock;
use nessa_session_view::domain::{ConversationApprovalMode, ConversationId, ConversationModelId};
use nessa_types::agents::AgentId;
use std::sync::Arc;
use uuid::Uuid;

#[test]
fn a_share_admits_only_drive_comment_and_its_persons_questions() {
    assert_eq!(shared_use("sessions.send"), Some(SharedUse::Drive));
    assert_eq!(shared_use("sessions.addNote"), Some(SharedUse::Comment));
    assert_eq!(shared_use("sessions.listDecisions"), Some(SharedUse::Drive));
    assert_eq!(shared_use("decisions.setAutoPick"), Some(SharedUse::Drive));
    assert_eq!(shared_use("turns.remove"), None);
    assert_eq!(shared_use("sessions.setModel"), None);
}

struct FixedPhoneClock;

impl Clock for FixedPhoneClock {
    fn unix_milliseconds(&self) -> u64 {
        110_001
    }
}

impl UptimeClock for FixedPhoneClock {
    fn elapsed_ms(&self) -> u64 {
        1
    }
}

fn owned_conversation(id: &ConversationId, owner: &Owner, creator: &PrincipalId) -> Conversation {
    let creation = Creation::new(
        owner.clone(),
        creator.clone(),
        "gateway".to_string(),
        "sessions.create".to_string(),
        100,
    )
    .unwrap();
    Conversation::new(
        id.clone(),
        creation,
        AgentId::CLAUDE,
        ConversationModelId::new("test").unwrap(),
        ConversationApprovalMode::Ask,
    )
}

#[tokio::test]
async fn owner_phone_admit_index_rows_uses_bulk_load_and_fails_closed_on_last_row() {
    let phone = phone_fixture().await;
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("conversations");
    nessa_local_storage::create_directory(&private).unwrap();
    let store =
        Arc::new(LocalConversationStore::open(&private.join("conversations.sqlite3")).unwrap());
    let clock = Arc::new(FixedPhoneClock);
    let state = ProductRouteState::new(
        ResourceId::new("gateway").unwrap(),
        OrganizationId::new("org").unwrap(),
        AudienceId::new("gateway").unwrap(),
        ProductDependencies {
            verifier: phone.registry.clone(),
            access: phone.registry.clone(),
            clock: clock.clone(),
            policy: Arc::new(CedarPolicyEvaluator::new().unwrap()),
            owner_phone_purpose: phone.devices.clone(),
            owner_phone_policy: Arc::new(CedarOwnerPhonePolicyEvaluator::new().unwrap()),
            owner_phone_receivers: Some(Arc::new(ActualHolding(phone.receivers.clone()))),
            uptime_clock: clock,
            agents: Arc::new(crate::product::shown_agents::stand_in::ListedAgents::default()),
        },
    )
    .with_passive_read(
        phone.receivers.clone(),
        store.clone(),
        store.clone(),
        Arc::new(CedarConversationAccessPolicy::new().unwrap()),
    );

    let owner = Owner::person(
        phone.session.context().organization_id().clone(),
        phone.session.context().principal_id().clone(),
    );
    let creator = phone.session.context().principal_id().clone();
    let mut ids = Vec::with_capacity(8);
    for _ in 0..8 {
        let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
        store
            .create(owned_conversation(&id, &owner, &creator))
            .await
            .unwrap();
        ids.push(id);
    }
    let id_strings: Vec<String> = ids.iter().map(ToString::to_string).collect();

    assert_eq!(store.take_load_many_query_count(), 0);
    admit_index_rows(
        &state,
        &phone.session,
        id_strings.iter().map(String::as_str),
    )
    .await
    .unwrap();
    assert_eq!(store.take_load_many_query_count(), 1);

    let mut with_omitted_last = id_strings.clone();
    with_omitted_last.push(Uuid::new_v4().to_string());
    assert!(matches!(
        admit_index_rows(
            &state,
            &phone.session,
            with_omitted_last.iter().map(String::as_str),
        )
        .await,
        Err(ConversationError::Metadata)
    ));
    assert_eq!(store.take_load_many_query_count(), 1);

    let moved_last = ids.last().unwrap().clone();
    let other_owner = Owner::person(
        phone.session.context().organization_id().clone(),
        PrincipalId::new("someone-else").unwrap(),
    );
    let transfer = OwnerTransfer {
        from: owner.clone(),
        to: other_owner,
        initiator: creator.clone(),
        surface: "panel".into(),
        action: "give".into(),
        at_ms: 200,
    };
    let moving = OwnerMoves::default().moving().await;
    assert!(store
        .transfer(&moved_last, &transfer, &moving)
        .await
        .unwrap());
    assert!(matches!(
        admit_index_rows(
            &state,
            &phone.session,
            id_strings.iter().map(String::as_str)
        )
        .await,
        Err(ConversationError::Metadata)
    ));
    assert_eq!(store.take_load_many_query_count(), 1);

    let deleted_last = ids[ids.len() - 2].clone();
    let deletion = ConversationDeletion::new(
        phone.session.context().organization_id().clone(),
        creator,
        "panel".into(),
        "delete-last".into(),
        300,
    )
    .unwrap();
    store
        .record_deletion(&deleted_last, deletion)
        .await
        .unwrap();
    struct DenyDeletedLocate(CedarConversationAccessPolicy);
    impl crate::conversation::application::ConversationAccessPolicyEvaluator for DenyDeletedLocate {
        fn evaluate(
            &self,
            ask: &crate::conversation::application::AccessAsk<'_>,
        ) -> crate::conversation::application::AccessDecision {
            if matches!(
                ask.resource,
                crate::conversation::application::AccessResource::Conversation {
                    deleted: true,
                    ..
                }
            ) {
                return crate::conversation::application::AccessDecision::Deny(
                    crate::conversation::application::AccessDenial::Forbidden {
                        policies: Vec::new(),
                    },
                );
            }
            self.0.evaluate(ask)
        }
        fn built_from(&self) -> &str {
            self.0.built_from()
        }
    }
    let clock = Arc::new(FixedPhoneClock);
    let deny_deleted_state = ProductRouteState::new(
        ResourceId::new("gateway").unwrap(),
        OrganizationId::new("org").unwrap(),
        AudienceId::new("gateway").unwrap(),
        ProductDependencies {
            verifier: phone.registry.clone(),
            access: phone.registry.clone(),
            clock: clock.clone(),
            policy: Arc::new(CedarPolicyEvaluator::new().unwrap()),
            owner_phone_purpose: phone.devices.clone(),
            owner_phone_policy: Arc::new(CedarOwnerPhonePolicyEvaluator::new().unwrap()),
            owner_phone_receivers: Some(Arc::new(ActualHolding(phone.receivers.clone()))),
            uptime_clock: clock,
            agents: Arc::new(crate::product::shown_agents::stand_in::ListedAgents::default()),
        },
    )
    .with_passive_read(
        phone.receivers.clone(),
        store.clone(),
        store.clone(),
        Arc::new(DenyDeletedLocate(
            CedarConversationAccessPolicy::new().unwrap(),
        )),
    );
    let active_plus_deleted = &id_strings[..id_strings.len() - 1];
    assert!(matches!(
        admit_index_rows(
            &deny_deleted_state,
            &phone.session,
            active_plus_deleted.iter().map(String::as_str),
        )
        .await,
        Err(ConversationError::Metadata)
    ));
    assert_eq!(store.take_load_many_query_count(), 1);
}

struct BadBulkRepository {
    inner: Arc<LocalConversationStore>,
    mode: BadBulkMode,
}

enum BadBulkMode {
    TruncateLast,
    SwapLast,
}

impl ConversationRepository for BadBulkRepository {
    fn load(&self, id: &ConversationId) -> ConversationFuture<'_, Option<Conversation>> {
        self.inner.load(id)
    }
    fn load_many(
        &self,
        ids: &[ConversationId],
    ) -> ConversationFuture<'_, Vec<Option<Conversation>>> {
        let ids = ids.to_vec();
        Box::pin(async move {
            let mut rows = self.inner.load_many(&ids).await?;
            match self.mode {
                BadBulkMode::TruncateLast => {
                    rows.pop();
                }
                BadBulkMode::SwapLast => {
                    if rows.len() >= 2 {
                        let last = rows.len() - 1;
                        rows[last] = rows[0].clone();
                    }
                }
            }
            Ok(rows)
        })
    }
    fn transfer(
        &self,
        id: &ConversationId,
        transfer: &OwnerTransfer,
        moving: &nessa_auth::application::owner_moves::OwnerMoving,
    ) -> ConversationFuture<'_, bool> {
        self.inner.transfer(id, transfer, moving)
    }
    fn load_admission_snapshot(
        &self,
        id: &ConversationId,
    ) -> ConversationFuture<
        '_,
        Option<crate::conversation::application::ConversationAdmissionSnapshot>,
    > {
        self.inner.load_admission_snapshot(id)
    }
    fn create(
        &self,
        conversation: Conversation,
    ) -> ConversationFuture<'_, crate::conversation::application::ConversationCreation> {
        self.inner.create(conversation)
    }
    fn begin_mode_change(
        &self,
        request: crate::conversation::application::ConversationModeRequest,
    ) -> ConversationFuture<'_, crate::conversation::application::ConversationModeRequest> {
        self.inner.begin_mode_change(request)
    }
    fn pending_mode_change(
        &self,
        id: &ConversationId,
    ) -> ConversationFuture<'_, Option<crate::conversation::application::ConversationModeRequest>>
    {
        self.inner.pending_mode_change(id)
    }
    fn mode_change(
        &self,
        id: &ConversationId,
        request_id: &str,
    ) -> ConversationFuture<'_, Option<crate::conversation::application::ConversationModeRequest>>
    {
        self.inner.mode_change(id, request_id)
    }
    fn begin_model_change(
        &self,
        request: crate::conversation::application::ConversationModelRequest,
    ) -> ConversationFuture<'_, crate::conversation::application::ConversationModelRequest> {
        self.inner.begin_model_change(request)
    }
    fn pending_model_change(
        &self,
        id: &ConversationId,
    ) -> ConversationFuture<'_, Option<crate::conversation::application::ConversationModelRequest>>
    {
        self.inner.pending_model_change(id)
    }
    fn selection(
        &self,
        id: &ConversationId,
        request_id: &str,
    ) -> ConversationFuture<'_, Option<crate::conversation::application::SelectionRecord>> {
        self.inner.selection(id, request_id)
    }
    fn observe_model_application(
        &self,
        id: &ConversationId,
        request_id: &str,
        application: crate::conversation::application::ConversationModelApplication,
    ) -> ConversationFuture<'_, crate::conversation::application::ConversationModelRequest> {
        self.inner
            .observe_model_application(id, request_id, application)
    }
    fn finish_model_change(
        &self,
        id: &ConversationId,
        request_id: &str,
        state: crate::conversation::application::ConversationModelRequestState,
        terminal_failure_code: Option<nessa_product_values::shapes::SessionErrorCode>,
    ) -> ConversationFuture<'_, crate::conversation::application::ConversationModelRequest> {
        self.inner
            .finish_model_change(id, request_id, state, terminal_failure_code)
    }
    fn begin_agent_switch(
        &self,
        request: crate::conversation::application::ConversationAgentSwitch,
    ) -> ConversationFuture<'_, crate::conversation::application::ConversationAgentSwitch> {
        self.inner.begin_agent_switch(request)
    }
    fn pending_agent_switch(
        &self,
        id: &ConversationId,
    ) -> ConversationFuture<'_, Option<crate::conversation::application::ConversationAgentSwitch>>
    {
        self.inner.pending_agent_switch(id)
    }
    fn bind_switch_target(
        &self,
        bound: crate::conversation::application::ConversationAgentSwitch,
    ) -> ConversationFuture<'_, ()> {
        self.inner.bind_switch_target(bound)
    }
    fn note_switch_failure(
        &self,
        id: &ConversationId,
        request_id: &str,
        code: nessa_product_values::shapes::SessionErrorCode,
    ) -> ConversationFuture<'_, ()> {
        self.inner.note_switch_failure(id, request_id, code)
    }
    fn hand_off_model_request(
        &self,
        request: crate::conversation::application::ConversationAgentSwitch,
    ) -> ConversationFuture<'_, crate::conversation::application::ConversationAgentSwitch> {
        self.inner.hand_off_model_request(request)
    }
    fn finish_agent_switch(
        &self,
        id: &ConversationId,
        request_id: &str,
        state: crate::conversation::application::ConversationAgentSwitchState,
    ) -> ConversationFuture<'_, crate::conversation::application::ConversationAgentSwitch> {
        self.inner.finish_agent_switch(id, request_id, state)
    }
    fn settle_choice(
        &self,
        id: &ConversationId,
        choice: crate::conversation::application::SettledChoice,
    ) -> ConversationFuture<'_, Conversation> {
        self.inner.settle_choice(id, choice)
    }
    fn requires_mode_verification(&self, id: &ConversationId) -> ConversationFuture<'_, bool> {
        self.inner.requires_mode_verification(id)
    }
    fn close_thread(&self, id: &ConversationId) -> ConversationFuture<'_, ()> {
        self.inner.close_thread(id)
    }
    fn open_thread(&self, id: &ConversationId) -> ConversationFuture<'_, ()> {
        self.inner.open_thread(id)
    }
    fn thread_closed(&self, id: &ConversationId) -> ConversationFuture<'_, bool> {
        self.inner.thread_closed(id)
    }
    fn owned(&self, owner: &Owner) -> ConversationFuture<'_, Vec<ConversationId>> {
        self.inner.owned(owner)
    }
    fn of_app(
        &self,
        organization: &OrganizationId,
        app: &PrincipalId,
    ) -> ConversationFuture<'_, Vec<ConversationId>> {
        self.inner.of_app(organization, app)
    }
    fn observe_mode_application(
        &self,
        id: &ConversationId,
        request_id: &str,
        application: crate::conversation::application::ConversationModeApplication,
    ) -> ConversationFuture<'_, crate::conversation::application::ConversationModeRequest> {
        self.inner
            .observe_mode_application(id, request_id, application)
    }
    fn finish_mode_change(
        &self,
        id: &ConversationId,
        request_id: &str,
        state: crate::conversation::application::ConversationModeRequestState,
    ) -> ConversationFuture<'_, crate::conversation::application::ConversationModeRequest> {
        self.inner.finish_mode_change(id, request_id, state)
    }
    fn record_deletion(
        &self,
        id: &ConversationId,
        deletion: ConversationDeletion,
    ) -> ConversationFuture<'_, Conversation> {
        self.inner.record_deletion(id, deletion)
    }
    fn unfinished_deletions(
        &self,
    ) -> ConversationFuture<'_, crate::conversation::application::UnfinishedDeletions> {
        self.inner.unfinished_deletions()
    }
}

#[tokio::test]
async fn load_conversations_refuses_mismatched_length_or_identity() {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("conversations");
    nessa_local_storage::create_directory(&private).unwrap();
    let store =
        Arc::new(LocalConversationStore::open(&private.join("conversations.sqlite3")).unwrap());
    let owner = Owner::person(
        OrganizationId::new("org").unwrap(),
        PrincipalId::new("alice").unwrap(),
    );
    let creator = PrincipalId::new("alice").unwrap();
    let first = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    let second = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    store
        .create(owned_conversation(&first, &owner, &creator))
        .await
        .unwrap();
    store
        .create(owned_conversation(&second, &owner, &creator))
        .await
        .unwrap();

    let truncated = BadBulkRepository {
        inner: store.clone(),
        mode: BadBulkMode::TruncateLast,
    };
    assert!(matches!(
        load_conversations(&truncated, &[first.clone(), second.clone()]).await,
        Err(ConversationError::Storage(StorageError::IdentityMismatch))
    ));

    let swapped = BadBulkRepository {
        inner: store,
        mode: BadBulkMode::SwapLast,
    };
    assert!(matches!(
        load_conversations(&swapped, &[first, second]).await,
        Err(ConversationError::Storage(StorageError::IdentityMismatch))
    ));
}

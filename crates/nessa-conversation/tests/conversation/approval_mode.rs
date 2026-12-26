//! Current mode intent, terminal and retirement publication through public service APIs.
use super::*;
use crate::application::ConversationModeApplication;
use crate::application::ConversationModeAuditPhase;
use crate::application::SubmittedMessage;
use crate::conversation_test_support::{
    fixture, mode_agents, mode_fixture, mode_fixture_with_storage, mode_fixture_with_summaries,
    MemoryRepository, MemorySummaries, ModeReadbackFault, ModeRecordChange, ModeTerminalFault,
    ProviderFactory,
};
use crate::domain::Creation;
use nessa_agent_engine::handles::ReviewError;
use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_agent_ports::agent_execution::permissions::ApprovalBasis;
use nessa_agent_ports::agent_execution::permissions::PermissionCaller;
use nessa_agent_ports::agent_execution::sessions::StorageError;
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_session_store::InMemoryStorage;
use nessa_session_view::domain::ConversationModelId;
use nessa_session_view::view::ConversationApprovalModeChangeStatus;
use nessa_session_view::view::ConversationView;
use std::time::Duration;
use tokio::sync::oneshot;
use uuid::Uuid;

fn caller() -> ConversationCaller {
    ConversationCaller {
        organization_id: OrganizationId::new("org").unwrap(),
        principal_id: PrincipalId::new("person").unwrap(),
        surface_id: "desktop".into(),
        action_id: Uuid::new_v4().to_string(),
        person: None,
    }
}
async fn current(
    service: &ConversationService,
    id: ConversationId,
    caller: ConversationCaller,
) -> Result<ConversationView, ConversationError> {
    service
        .read_at(id, caller, ReadOpening::LiveOnly)
        .await
        .map(|(view, _)| view)
}
fn unchanged_view_except_selection_and_revision(
    before: &ConversationView,
    after: &ConversationView,
) {
    let mut before = serde_json::to_value(before).unwrap();
    let mut after = serde_json::to_value(after).unwrap();
    before.as_object_mut().unwrap().remove("revision");
    after.as_object_mut().unwrap().remove("revision");
    assert_eq!(
        before, after,
        "a mode change needs no transcript or lifecycle side effect"
    );
}

#[tokio::test]
async fn confirmed_mode_changes_revise_current_reads_for_normal_and_recovered_commits() {
    for lose_ack in [false, true] {
        let (service, provider, repository, _, _) = mode_fixture();
        let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
        service
            .create(id.clone(), caller(), RequestedConversation::default())
            .await
            .unwrap();
        service
            .set_approval_mode(id.clone(), caller(), ConversationApprovalMode::Ask)
            .await
            .unwrap();
        let before = service.read(id.clone(), caller()).await.unwrap();
        assert!(before.messages.is_empty());
        assert_eq!(
            current(&service, id.clone(), caller())
                .await
                .unwrap()
                .revision,
            before.revision
        );
        let updates = provider.mode_updates.lock().unwrap().len();
        repository
            .lose_mode_commit_ack
            .store(lose_ack, Ordering::SeqCst);
        let actor = caller();
        service
            .set_approval_mode(id.clone(), actor.clone(), ConversationApprovalMode::Auto)
            .await
            .unwrap();
        let after = service.read(id.clone(), caller()).await.unwrap();
        let follow_view = current(&service, id.clone(), caller()).await.unwrap();
        assert_eq!(
            after.selection.as_ref().unwrap().approval_mode,
            ConversationApprovalMode::Auto
        );
        assert_eq!(
            follow_view.selection.as_ref().unwrap().approval_mode,
            ConversationApprovalMode::Auto
        );
        assert_eq!(follow_view.revision, after.revision);
        unchanged_view_except_selection_and_revision(&before, &after);
        assert_ne!(
            after.revision, before.revision,
            "confirmed selection must revise its publication (lost ack: {lose_ack})"
        );
        assert_eq!(provider.mode_updates.lock().unwrap().len(), updates + 1);
        service
            .set_approval_mode(id.clone(), actor, ConversationApprovalMode::Auto)
            .await
            .unwrap();
        service
            .set_approval_mode(id.clone(), caller(), ConversationApprovalMode::Auto)
            .await
            .unwrap();
        let repeated = service.read(id.clone(), caller()).await.unwrap();
        assert_eq!(repeated.revision, after.revision);
        assert_eq!(
            current(&service, id, caller()).await.unwrap().revision,
            after.revision
        );
        assert_eq!(provider.mode_updates.lock().unwrap().len(), updates + 1);
        service.shutdown().await.unwrap();
    }
}

#[tokio::test]
async fn rejected_and_unconfirmed_mode_changes_do_not_publish_requested_selection() {
    for fail in ["availability", "intent", "effect", "commit"] {
        let (service, provider, repository) = if fail == "availability" {
            let (service, provider, repository, _) = fixture(ConversationLimits::default());
            (service, provider, repository)
        } else {
            let (service, provider, repository, _, _) = mode_fixture();
            (service, provider, repository)
        };
        let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
        service
            .create(id.clone(), caller(), RequestedConversation::default())
            .await
            .unwrap();
        service
            .set_approval_mode(id.clone(), caller(), ConversationApprovalMode::Ask)
            .await
            .unwrap();
        let before = service.read(id.clone(), caller()).await.unwrap();
        match fail {
            "availability" => (),
            "intent" => repository
                .lose_mode_intent_ack
                .store(true, Ordering::SeqCst),
            "effect" => {
                *provider.mode_failure.lock().unwrap() =
                    Some(AgentError::Protocol("unconfirmed".into()))
            }
            "commit" => repository
                .refuse_mode_commit_once
                .store(true, Ordering::SeqCst),
            _ => unreachable!(),
        }
        let error = service
            .set_approval_mode(id.clone(), caller(), ConversationApprovalMode::Auto)
            .await
            .unwrap_err();
        if fail == "availability" {
            assert!(matches!(error, ConversationError::ApprovalModeUnavailable));
        } else {
            assert!(matches!(error, ConversationError::ApprovalModeUncertain));
        }
        let after = service.read(id.clone(), caller()).await.unwrap();
        let follow_view = current(&service, id, caller()).await.unwrap();
        let expected = if fail == "commit" {
            // Native success is durably attributed in the SDK even if the
            // metadata acknowledgement is lost; an Open read joins that fact.
            ConversationApprovalMode::Auto
        } else {
            ConversationApprovalMode::Ask
        };
        assert_eq!(
            after.selection.as_ref().unwrap().approval_mode,
            expected,
            "{fail}"
        );
        assert_eq!(
            follow_view.selection.as_ref().unwrap().approval_mode,
            expected,
            "{fail}"
        );
        assert!(after.messages.is_empty());
        if fail == "availability" {
            assert_eq!(after.revision, before.revision);
        }
        service.shutdown().await.unwrap();
    }
}

#[tokio::test]
async fn admitted_mode_change_outlives_caller_and_revises_only_after_acknowledgement() {
    let (service, provider, _, _, _) = mode_fixture();
    let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    service
        .create(id.clone(), caller(), RequestedConversation::default())
        .await
        .unwrap();
    service
        .set_approval_mode(id.clone(), caller(), ConversationApprovalMode::Ask)
        .await
        .unwrap();
    let before = service.read(id.clone(), caller()).await.unwrap();
    let updates = provider.mode_updates.lock().unwrap().len();
    let (release, gate) = oneshot::channel();
    *provider.mode_gate.lock().unwrap() = Some(gate);
    let changer = service.clone();
    let changing_id = id.clone();
    let actor = caller();
    let retry_actor = actor.clone();
    let change = tokio::spawn(async move {
        changer
            .set_approval_mode(changing_id, actor, ConversationApprovalMode::Auto)
            .await
    });
    provider.mode_started.notified().await;
    let pending = tokio::time::timeout(
        Duration::from_secs(3),
        current(&service, id.clone(), caller()),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(
        pending.selection.unwrap().approval_mode,
        ConversationApprovalMode::Ask
    );
    assert!(pending.approval_mode_change.is_some());
    assert!(!pending.capabilities.queue && !pending.capabilities.steer);
    change.abort();
    release.send(()).unwrap();
    tokio::time::timeout(
        Duration::from_secs(3),
        service.set_approval_mode(
            id.clone(),
            retry_actor.clone(),
            ConversationApprovalMode::Auto,
        ),
    )
    .await
    .unwrap()
    .unwrap();
    let after = current(&service, id.clone(), caller()).await.unwrap();
    assert_eq!(
        after.selection.as_ref().unwrap().approval_mode,
        ConversationApprovalMode::Auto
    );
    assert_ne!(after.revision, before.revision);
    unchanged_view_except_selection_and_revision(&before, &after);
    service
        .set_approval_mode(id.clone(), retry_actor, ConversationApprovalMode::Auto)
        .await
        .unwrap();
    assert_eq!(
        current(&service, id, caller()).await.unwrap().revision,
        after.revision
    );
    assert_eq!(provider.mode_updates.lock().unwrap().len(), updates + 1);
    service.shutdown().await.unwrap();
}

async fn ready_mode_case() -> (
    ConversationService,
    Arc<ProviderFactory>,
    Arc<MemoryRepository>,
    ConversationId,
    ConversationView,
    ConversationCaller,
) {
    let (service, provider, repository, _, _) = mode_fixture();
    let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    service
        .create(id.clone(), caller(), RequestedConversation::default())
        .await
        .unwrap();
    service
        .set_approval_mode(id.clone(), caller(), ConversationApprovalMode::Ask)
        .await
        .unwrap();
    let before = service.read(id.clone(), caller()).await.unwrap();
    (service, provider, repository, id, before, caller())
}
async fn terminal_publication(
    service: &ConversationService,
    repository: &MemoryRepository,
    id: &ConversationId,
    mode: ConversationApprovalMode,
) -> ConversationView {
    let after = service.read(id.clone(), caller()).await.unwrap();
    let follow_view = current(service, id.clone(), caller()).await.unwrap();
    assert_eq!(after.selection.as_ref().unwrap().approval_mode, mode);
    assert_eq!(follow_view.selection.as_ref().unwrap().approval_mode, mode);
    assert_eq!(follow_view.revision, after.revision);
    assert_eq!(
        repository.load(id).await.unwrap().unwrap().approval_mode(),
        mode
    );
    assert!(after.messages.is_empty());
    after
}
#[tokio::test]
async fn terminal_committed_invocation_and_poll_panics_reconcile_before_publication() {
    for fault in [ModeTerminalFault::InvokeAfter, ModeTerminalFault::PollAfter] {
        let (service, provider, repository, id, before, actor) = ready_mode_case().await;
        let mutations = provider.mode_updates.lock().unwrap().len();
        *repository.mode_terminal_fault.lock().unwrap() = Some(fault);
        assert_eq!(
            service
                .set_approval_mode(id.clone(), actor.clone(), ConversationApprovalMode::Auto)
                .await
                .unwrap(),
            ConversationApprovalMode::Auto
        );
        let after =
            terminal_publication(&service, &repository, &id, ConversationApprovalMode::Auto).await;
        assert_ne!(after.revision, before.revision);
        unchanged_view_except_selection_and_revision(&before, &after);
        assert_eq!(
            service
                .set_approval_mode(id.clone(), actor, ConversationApprovalMode::Auto)
                .await
                .unwrap(),
            ConversationApprovalMode::Auto
        );
        assert_eq!(
            service.read(id, caller()).await.unwrap().revision,
            after.revision
        );
        assert_eq!(provider.mode_updates.lock().unwrap().len(), mutations + 1);
        service.shutdown().await.unwrap();
    }
}
#[tokio::test]
async fn terminal_uncommitted_panics_recover_the_sdk_ack_and_allow_a_later_mode() {
    for fault in [
        ModeTerminalFault::InvokeBefore,
        ModeTerminalFault::PollBefore,
    ] {
        let (service, provider, repository, id, _, actor) = ready_mode_case().await;
        let mutations = provider.mode_updates.lock().unwrap().len();
        *repository.mode_terminal_fault.lock().unwrap() = Some(fault);
        assert!(matches!(
            service
                .set_approval_mode(id.clone(), actor.clone(), ConversationApprovalMode::Auto)
                .await,
            Err(ConversationError::ApprovalModeUncertain)
        ));
        let recovered =
            terminal_publication(&service, &repository, &id, ConversationApprovalMode::Auto).await;
        assert!(recovered.approval_mode_change.is_none());
        assert_eq!(
            service
                .set_approval_mode(id.clone(), actor, ConversationApprovalMode::Auto,)
                .await
                .unwrap(),
            ConversationApprovalMode::Auto
        );
        service
            .set_approval_mode(id.clone(), caller(), ConversationApprovalMode::Ask)
            .await
            .unwrap();
        let after =
            terminal_publication(&service, &repository, &id, ConversationApprovalMode::Ask).await;
        assert_ne!(after.revision, recovered.revision);
        assert_eq!(provider.mode_updates.lock().unwrap().len(), mutations + 2);
        service.shutdown().await.unwrap();
    }
}
#[tokio::test]
async fn terminal_unreadable_readback_retires_the_held_owner_before_recovery() {
    for fault in [
        ModeReadbackFault::Refuse,
        ModeReadbackFault::Absent,
        ModeReadbackFault::InvokePanic,
        ModeReadbackFault::PollPanic,
    ] {
        for committed in [false, true] {
            let (service, provider, repository, id, before, actor) = ready_mode_case().await;
            let mutations = provider.mode_updates.lock().unwrap().len();
            if committed {
                repository
                    .lose_mode_commit_ack
                    .store(true, Ordering::SeqCst);
            } else {
                *repository.mode_terminal_fault.lock().unwrap() =
                    Some(ModeTerminalFault::PollBefore);
            }
            *repository.mode_readback_fault.lock().unwrap() = Some(fault);
            assert!(
                matches!(
                    service
                        .set_approval_mode(
                            id.clone(),
                            actor.clone(),
                            ConversationApprovalMode::Auto
                        )
                        .await,
                    Err(ConversationError::ApprovalModeUncertain)
                ),
                "{fault:?} committed={committed}"
            );
            let after =
                terminal_publication(&service, &repository, &id, ConversationApprovalMode::Auto)
                    .await;
            assert_ne!(after.revision, before.revision);
            assert_eq!(
                service
                    .set_approval_mode(id.clone(), actor, ConversationApprovalMode::Auto,)
                    .await
                    .unwrap(),
                ConversationApprovalMode::Auto
            );
            assert_eq!(provider.mode_updates.lock().unwrap().len(), mutations + 1);
            service.shutdown().await.unwrap();
        }
    }
}
#[tokio::test]
async fn terminal_each_record_fact_is_correlated_on_write_and_readback() {
    for change in ModeRecordChange::ALL {
        for readback in [false, true] {
            let (service, provider, repository, id, before, actor) = ready_mode_case().await;
            let mutations = provider.mode_updates.lock().unwrap().len();
            if readback {
                repository
                    .lose_mode_commit_ack
                    .store(true, Ordering::SeqCst);
                *repository.mode_readback_fault.lock().unwrap() =
                    Some(ModeReadbackFault::Record(change));
            } else {
                *repository.mode_terminal_fault.lock().unwrap() =
                    Some(ModeTerminalFault::Record(change));
            }
            assert!(
                matches!(
                    service
                        .set_approval_mode(
                            id.clone(),
                            actor.clone(),
                            ConversationApprovalMode::Auto
                        )
                        .await,
                    Err(ConversationError::ApprovalModeUncertain)
                ),
                "{change:?} readback={readback}"
            );
            let after =
                terminal_publication(&service, &repository, &id, ConversationApprovalMode::Auto)
                    .await;
            assert_ne!(after.revision, before.revision);
            assert!(service
                .set_approval_mode(id.clone(), actor, ConversationApprovalMode::Auto)
                .await
                .is_ok());
            assert_eq!(provider.mode_updates.lock().unwrap().len(), mutations + 1);
            service.shutdown().await.unwrap();
        }
    }
}
#[tokio::test]
async fn terminal_retry_rejects_each_foreign_query_identity_before_effects() {
    for change in [ModeRecordChange::Conversation, ModeRecordChange::Request] {
        let (service, provider, repository, id, _, actor) = ready_mode_case().await;
        service
            .set_approval_mode(id.clone(), actor.clone(), ConversationApprovalMode::Auto)
            .await
            .unwrap();
        let before =
            terminal_publication(&service, &repository, &id, ConversationApprovalMode::Auto).await;
        let mutations = provider.mode_updates.lock().unwrap().len();
        *repository.mode_readback_fault.lock().unwrap() = Some(ModeReadbackFault::Record(change));
        assert!(
            matches!(
                           service
                               .set_approval_mode(id.clone(), actor.clone(), ConversationApprovalMode::Auto)
                               .await,
                           Err(ConversationError::AfterItBegan(cause))
            if matches!(*cause, ConversationError::RequestConflict)
                       ),
            "{change:?}"
        );
        assert_eq!(
            service.read(id.clone(), caller()).await.unwrap().revision,
            before.revision
        );
        assert!(service
            .set_approval_mode(id, actor, ConversationApprovalMode::Auto)
            .await
            .is_ok());
        assert_eq!(provider.mode_updates.lock().unwrap().len(), mutations);
        service.shutdown().await.unwrap();
    }
}
#[tokio::test]
async fn terminal_committed_panic_settles_after_the_caller_is_dropped() {
    let (service, provider, repository, id, before, actor) = ready_mode_case().await;
    let mutations = provider.mode_updates.lock().unwrap().len();
    *repository.mode_terminal_fault.lock().unwrap() = Some(ModeTerminalFault::PollAfter);
    let began = Arc::new(Notify::new());
    let (release, gate) = oneshot::channel();
    *repository.mode_terminal_gate.lock().unwrap() = Some((began.clone(), gate));
    let changer = service.clone();
    let changing_id = id.clone();
    let dropped_actor = actor.clone();
    let change = tokio::spawn(async move {
        changer
            .set_approval_mode(changing_id, dropped_actor, ConversationApprovalMode::Auto)
            .await
    });
    began.notified().await;
    change.abort();
    release.send(()).unwrap();
    let after = tokio::time::timeout(
        Duration::from_secs(3),
        terminal_publication(&service, &repository, &id, ConversationApprovalMode::Auto),
    )
    .await
    .unwrap();
    assert_ne!(after.revision, before.revision);
    assert!(service
        .set_approval_mode(id, actor, ConversationApprovalMode::Auto)
        .await
        .is_ok());
    assert_eq!(provider.mode_updates.lock().unwrap().len(), mutations + 1);
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn terminal_admitted_intent_cannot_be_replaced_before_provider_effects() {
    for change in ModeRecordChange::ALL {
        let (service, provider, repository, id, _, actor) = ready_mode_case().await;
        let mutations = provider.mode_updates.lock().unwrap().len();
        *repository.mode_intent_change.lock().unwrap() = Some(change);
        assert!(
            service
                .set_approval_mode(id.clone(), actor, ConversationApprovalMode::Auto)
                .await
                .is_err(),
            "{change:?}"
        );
        terminal_publication(&service, &repository, &id, ConversationApprovalMode::Ask).await;
        assert_eq!(
            provider.mode_updates.lock().unwrap().len(),
            mutations,
            "{change:?}"
        );
        service.shutdown().await.unwrap();
    }
}
#[tokio::test]
async fn terminal_inverse_intent_cannot_claim_ask_over_an_actual_auto_provider() {
    let (service, provider, repository, id, _, _) = ready_mode_case().await;
    service
        .set_approval_mode(id.clone(), caller(), ConversationApprovalMode::Auto)
        .await
        .unwrap();
    let mutations = provider.mode_updates.lock().unwrap().len();
    *repository.mode_intent_change.lock().unwrap() = Some(ModeRecordChange::Prior);
    assert!(service
        .set_approval_mode(id.clone(), caller(), ConversationApprovalMode::Ask)
        .await
        .is_err());
    terminal_publication(&service, &repository, &id, ConversationApprovalMode::Auto).await;
    assert_eq!(
        service
            .resolve(&id, &caller())
            .await
            .unwrap()
            .agent
            .settings()
            .approval_mode(),
        Some(ProviderApprovalMode::Auto)
    );
    assert_eq!(provider.mode_updates.lock().unwrap().len(), mutations);
    service
        .set_approval_mode(id.clone(), caller(), ConversationApprovalMode::Ask)
        .await
        .unwrap();
    terminal_publication(&service, &repository, &id, ConversationApprovalMode::Ask).await;
    assert_eq!(
        service
            .resolve(&id, &caller())
            .await
            .unwrap()
            .agent
            .settings()
            .approval_mode(),
        Some(ProviderApprovalMode::Ask)
    );
    assert_eq!(provider.mode_updates.lock().unwrap().len(), mutations + 1);
    service.shutdown().await.unwrap();
}
#[tokio::test]
async fn terminal_application_audit_keeps_original_intent_and_observed_effect() {
    for change in ModeRecordChange::ALL {
        let (service, provider, repository, _, audit) = mode_fixture();
        let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
        service
            .create(id.clone(), caller(), RequestedConversation::default())
            .await
            .unwrap();
        service
            .set_approval_mode(id.clone(), caller(), ConversationApprovalMode::Ask)
            .await
            .unwrap();
        let before = service.read(id.clone(), caller()).await.unwrap();
        let actor = caller();
        let mutations = provider.mode_updates.lock().unwrap().len();
        *repository.mode_application_change.lock().unwrap() = Some(change);
        service
            .set_approval_mode(id.clone(), actor.clone(), ConversationApprovalMode::Auto)
            .await
            .unwrap();
        let after =
            terminal_publication(&service, &repository, &id, ConversationApprovalMode::Auto).await;
        assert_ne!(after.revision, before.revision);
        let request = {
            let records = audit.records.lock().unwrap();
            records
                .iter()
                .find(|(request, phase)| {
                    request.request_id == actor.action_id
                        && *phase == ConversationModeAuditPhase::Application
                })
                .unwrap()
                .0
                .clone()
        };
        let terminal = repository
            .mode_requests
            .lock()
            .unwrap()
            .get(&(id.clone(), actor.action_id))
            .unwrap()
            .clone();
        assert_eq!(
            request,
            ConversationModeRequest {
                state: ConversationModeRequestState::Pending,
                ..terminal
            }
        );
        assert_eq!(
            request.application,
            Some(ConversationModeApplication::Applied)
        );
        assert_eq!(provider.mode_updates.lock().unwrap().len(), mutations + 1);
        service.shutdown().await.unwrap();
    }
}
#[tokio::test]
async fn terminal_initial_query_rejects_borrowed_receipt_before_any_effect() {
    for change in [ModeRecordChange::Conversation, ModeRecordChange::Request] {
        let (service, provider, repository, id, before, actor) = ready_mode_case().await;
        let receipt = ConversationModeRequest {
            conversation_id: id.clone(),
            organization_id: actor.organization_id.clone(),
            request_id: actor.action_id.clone(),
            initiator_principal_id: actor.principal_id.clone(),
            initiator_surface_id: actor.surface_id.clone(),
            prior: ConversationApprovalMode::Ask,
            requested: ConversationApprovalMode::Auto,
            state: ConversationModeRequestState::Applied,
            application: Some(ConversationModeApplication::Applied),
            requested_at_ms: 1,
        };
        *repository.mode_lookup_reply.lock().unwrap() = Some(change.changed(receipt));
        let mutations = provider.mode_updates.lock().unwrap().len();
        assert!(
            matches!(
                service
                    .set_approval_mode(id.clone(), actor, ConversationApprovalMode::Auto)
                    .await,
                Err(ConversationError::RequestConflict)
            ),
            "{change:?}"
        );
        let after =
            terminal_publication(&service, &repository, &id, ConversationApprovalMode::Ask).await;
        assert_eq!(after.revision, before.revision);
        assert_eq!(provider.mode_updates.lock().unwrap().len(), mutations);
        service.shutdown().await.unwrap();
    }
}

#[tokio::test]
async fn terminal_rejected_intent_stays_blocked_until_opening_read_and_survives_close() {
    let (service, provider, repository, id, _, actor) = ready_mode_case().await;
    let mutations = provider.mode_updates.lock().unwrap().len();
    *repository.mode_intent_change.lock().unwrap() = Some(ModeRecordChange::Prior);
    assert!(matches!(
        service
            .set_approval_mode(id.clone(), actor.clone(), ConversationApprovalMode::Auto)
            .await,
        Err(ConversationError::ApprovalModeUncertain)
    ));
    let pending = current(&service, id.clone(), caller()).await.unwrap();
    assert_eq!(
        pending.selection.as_ref().unwrap().approval_mode,
        ConversationApprovalMode::Ask
    );
    assert!(matches!(
        pending.approval_mode_change.unwrap().status,
        ConversationApprovalModeChangeStatus::Changing
    ));
    assert!(!pending.capabilities.queue);
    assert!(matches!(
        service
            .set_approval_mode(id.clone(), caller(), ConversationApprovalMode::Auto)
            .await,
        Err(ConversationError::ApprovalModeUncertain)
    ));
    let recovered =
        terminal_publication(&service, &repository, &id, ConversationApprovalMode::Ask).await;
    assert!(recovered.approval_mode_change.is_none());
    assert!(matches!(
        service
            .set_approval_mode(id.clone(), actor, ConversationApprovalMode::Auto)
            .await,
        Err(ConversationError::ApprovalModeNotApplied)
    ));
    assert_eq!(provider.mode_updates.lock().unwrap().len(), mutations);
    service
        .set_approval_mode(id.clone(), caller(), ConversationApprovalMode::Auto)
        .await
        .unwrap();
    *repository.mode_intent_change.lock().unwrap() = Some(ModeRecordChange::Prior);
    assert!(service
        .set_approval_mode(id.clone(), caller(), ConversationApprovalMode::Ask)
        .await
        .is_err());
    service.close(id.clone(), caller()).await.unwrap();
    assert!(repository.pending_mode_change(&id).await.unwrap().is_some());
    let saved = current(&service, id.clone(), caller()).await.unwrap();
    assert_eq!(
        saved.selection.as_ref().unwrap().approval_mode,
        ConversationApprovalMode::Auto
    );
    assert!(saved.approval_mode_change.is_some());
    assert!(!saved.capabilities.queue);
    let recovered =
        terminal_publication(&service, &repository, &id, ConversationApprovalMode::Auto).await;
    assert!(recovered.approval_mode_change.is_none());
    service
        .set_approval_mode(id.clone(), caller(), ConversationApprovalMode::Ask)
        .await
        .unwrap();
    terminal_publication(&service, &repository, &id, ConversationApprovalMode::Ask).await;
    assert_eq!(provider.mode_updates.lock().unwrap().len(), mutations + 2);
    service.shutdown().await.unwrap();
}
#[tokio::test]
async fn terminal_unconfirmed_cleanup_keeps_admission_closed_until_confirmed_close() {
    let (service, provider, repository, id, _, actor) = ready_mode_case().await;
    let mutations = provider.mode_updates.lock().unwrap().len();
    let opens = provider.open_calls.load(Ordering::SeqCst);
    repository
        .lose_mode_commit_ack
        .store(true, Ordering::SeqCst);
    *repository.mode_readback_fault.lock().unwrap() = Some(ModeReadbackFault::Refuse);
    *provider.close_failure.lock().unwrap() = Some(AgentError::CleanupUncertain);
    assert!(matches!(
        service
            .set_approval_mode(id.clone(), actor.clone(), ConversationApprovalMode::Auto)
            .await,
        Err(ConversationError::ApprovalModeUncertain)
    ));
    assert!(service
        .inner
        .conversations
        .lock()
        .await
        .get(&id)
        .unwrap()
        .stopping
        .load(Ordering::SeqCst));
    assert!(service
        .set_approval_mode(id.clone(), caller(), ConversationApprovalMode::Ask)
        .await
        .is_err());
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), opens);
    assert_eq!(provider.mode_updates.lock().unwrap().len(), mutations + 1);
    assert!(service
        .set_approval_mode(id.clone(), actor, ConversationApprovalMode::Auto)
        .await
        .is_ok());
    assert!(matches!(
        service
            .submit(
                id.clone(),
                caller(),
                "after-uncertain-retirement".into(),
                SubmittedMessage {
                    uploads: Vec::new(),
                    text: "not admitted".into(),
                    ..SubmittedMessage::default()
                },
                SubmissionMode::Queue
            )
            .await,
        Err(ConversationError::Closed)
    ));
    *provider.close_failure.lock().unwrap() = None;
    service.close(id.clone(), caller()).await.unwrap();
    terminal_publication(&service, &repository, &id, ConversationApprovalMode::Auto).await;
    service
        .set_approval_mode(id.clone(), caller(), ConversationApprovalMode::Ask)
        .await
        .unwrap();
    terminal_publication(&service, &repository, &id, ConversationApprovalMode::Ask).await;
    assert_eq!(provider.mode_updates.lock().unwrap().len(), mutations + 2);
    service.shutdown().await.unwrap();
}
#[tokio::test]
async fn terminal_saved_state_without_application_is_not_claimed_as_a_receipt() {
    for (state, application) in [
        (ConversationModeRequestState::Applied, None),
        (
            ConversationModeRequestState::Applied,
            Some(ConversationModeApplication::Uncertain),
        ),
        (ConversationModeRequestState::NotApplied, None),
    ] {
        let (service, provider, repository, id, before, actor) = ready_mode_case().await;
        *repository.mode_lookup_reply.lock().unwrap() = Some(ConversationModeRequest {
            conversation_id: id.clone(),
            organization_id: actor.organization_id.clone(),
            request_id: actor.action_id.clone(),
            initiator_principal_id: actor.principal_id.clone(),
            initiator_surface_id: actor.surface_id.clone(),
            prior: ConversationApprovalMode::Ask,
            requested: ConversationApprovalMode::Auto,
            state,
            application,
            requested_at_ms: 1,
        });
        let mutations = provider.mode_updates.lock().unwrap().len();
        assert!(matches!(
            service
                .set_approval_mode(id.clone(), actor, ConversationApprovalMode::Auto)
                .await,
            Err(ConversationError::ApprovalModeUncertain)
        ));
        let after =
            terminal_publication(&service, &repository, &id, ConversationApprovalMode::Ask).await;
        assert_eq!(after.revision, before.revision);
        assert_eq!(provider.mode_updates.lock().unwrap().len(), mutations);
        service.shutdown().await.unwrap();
    }
}

#[tokio::test]
async fn terminal_recovery_audits_cannot_borrow_replacement_metadata_facts() {
    for change in ModeRecordChange::ALL {
        let (service, provider, repository, _, audit) = mode_fixture();
        let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
        service
            .create(id.clone(), caller(), RequestedConversation::default())
            .await
            .unwrap();
        service
            .set_approval_mode(id.clone(), caller(), ConversationApprovalMode::Ask)
            .await
            .unwrap();
        service.read(id.clone(), caller()).await.unwrap();
        let actor = caller();
        let mutations = provider.mode_updates.lock().unwrap().len();
        repository
            .lose_mode_intent_ack
            .store(true, Ordering::SeqCst);
        assert!(matches!(
            service
                .set_approval_mode(id.clone(), actor.clone(), ConversationApprovalMode::Auto)
                .await,
            Err(ConversationError::ApprovalModeUncertain)
        ));
        let original = repository
            .mode_requests
            .lock()
            .unwrap()
            .get(&(id.clone(), actor.action_id.clone()))
            .unwrap()
            .clone();
        *repository.mode_application_change.lock().unwrap() = Some(change);
        terminal_publication(&service, &repository, &id, ConversationApprovalMode::Ask).await;
        let expected = ConversationModeRequest {
            application: Some(ConversationModeApplication::Uncertain),
            ..original
        };
        {
            let records = audit.records.lock().unwrap();
            for phase in [
                ConversationModeAuditPhase::Application,
                ConversationModeAuditPhase::RecoveryRestored,
            ] {
                let (record, _) = records
                    .iter()
                    .find(|(record, found)| record.request_id == actor.action_id && *found == phase)
                    .unwrap();
                assert_eq!(record, &expected, "{change:?} {phase:?}");
            }
        }
        assert_eq!(provider.mode_updates.lock().unwrap().len(), mutations);
        assert!(matches!(
            service
                .set_approval_mode(id.clone(), actor, ConversationApprovalMode::Auto)
                .await,
            Err(ConversationError::ApprovalModeNotApplied)
        ));
        service
            .set_approval_mode(id.clone(), caller(), ConversationApprovalMode::Auto)
            .await
            .unwrap();
        terminal_publication(&service, &repository, &id, ConversationApprovalMode::Auto).await;
        assert_eq!(provider.mode_updates.lock().unwrap().len(), mutations + 1);
        service.shutdown().await.unwrap();
    }
}

#[tokio::test]
async fn terminal_pending_query_is_correlated_before_cleanup_and_publication() {
    for field in [
        ModeRecordChange::Conversation,
        ModeRecordChange::Organization,
        ModeRecordChange::Principal,
        ModeRecordChange::Prior,
        ModeRecordChange::State,
    ] {
        for persistent in [false, true] {
            let (service, provider, repository, _, audit) = mode_fixture();
            let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
            service
                .create(id.clone(), caller(), RequestedConversation::default())
                .await
                .unwrap();
            service
                .set_approval_mode(id.clone(), caller(), ConversationApprovalMode::Ask)
                .await
                .unwrap();
            service.read(id.clone(), caller()).await.unwrap();
            let opens = provider.open_calls.load(Ordering::SeqCst);
            let closes = provider.close_calls.load(Ordering::SeqCst);
            let audits = audit.records.lock().unwrap().len();
            repository
                .lose_mode_intent_ack
                .store(true, Ordering::SeqCst);
            assert!(service
                .set_approval_mode(id.clone(), caller(), ConversationApprovalMode::Auto)
                .await
                .is_err());
            *repository.mode_pending_change.lock().unwrap() = Some((field, persistent));
            let reading = service.read(id.clone(), caller()).await;
            if persistent {
                assert!(
                    matches!(reading, Err(ConversationError::ApprovalModeUncertain)),
                    "{field:?}"
                );
            } else {
                // Recovery refused the malformed reply without effects. Its
                // fallback reads and validates a fresh pending record.
                let pending = reading.unwrap();
                assert!(pending.approval_mode_change.is_some());
                assert_eq!(
                    pending.selection.unwrap().approval_mode,
                    ConversationApprovalMode::Ask
                );
                assert!(!pending.capabilities.queue && !pending.capabilities.steer);
            }
            assert_eq!(provider.open_calls.load(Ordering::SeqCst), opens);
            assert_eq!(provider.close_calls.load(Ordering::SeqCst), closes);
            assert_eq!(audit.records.lock().unwrap().len(), audits);
            if persistent {
                assert!(
                    matches!(
                        current(&service, id.clone(), caller()).await,
                        Err(ConversationError::ApprovalModeUncertain)
                    ),
                    "{field:?}"
                );
            }
            service.close(id.clone(), caller()).await.unwrap();
            assert_eq!(provider.close_calls.load(Ordering::SeqCst), closes + 1);
            *repository.mode_pending_change.lock().unwrap() = None;
            terminal_publication(&service, &repository, &id, ConversationApprovalMode::Ask).await;
            service
                .set_approval_mode(id.clone(), caller(), ConversationApprovalMode::Auto)
                .await
                .unwrap();
            terminal_publication(&service, &repository, &id, ConversationApprovalMode::Auto).await;
            service.shutdown().await.unwrap();
        }
    }
}
#[tokio::test]
async fn terminal_pending_recovery_keeps_historical_actor_time_and_action() {
    let (service, provider, repository, _, audit) = mode_fixture();
    let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    service
        .create(id.clone(), caller(), RequestedConversation::default())
        .await
        .unwrap();
    let actor = ConversationCaller {
        surface_id: "previous-window".into(),
        ..caller()
    };
    repository
        .lose_mode_intent_ack
        .store(true, Ordering::SeqCst);
    assert!(service
        .set_approval_mode(id.clone(), actor.clone(), ConversationApprovalMode::Auto)
        .await
        .is_err());
    let original = {
        let mut requests = repository.mode_requests.lock().unwrap();
        let old = requests
            .get(&(id.clone(), actor.action_id.clone()))
            .unwrap()
            .clone();
        let historical = ConversationModeRequest {
            requested_at_ms: 1,
            ..old
        };
        requests.insert((id.clone(), actor.action_id.clone()), historical.clone());
        historical
    };
    terminal_publication(&service, &repository, &id, ConversationApprovalMode::Ask).await;
    {
        let records = audit.records.lock().unwrap();
        let expected = ConversationModeRequest {
            application: Some(ConversationModeApplication::Uncertain),
            ..original
        };
        for phase in [
            ConversationModeAuditPhase::Application,
            ConversationModeAuditPhase::RecoveryRestored,
        ] {
            assert!(records
                .iter()
                .any(|(record, found)| *found == phase && record == &expected));
        }
    }
    assert!(provider.mode_updates.lock().unwrap().is_empty());
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn terminal_loaded_conversation_must_be_the_pending_query_target() {
    let (service, provider, repository, id, _, _) = ready_mode_case().await;
    repository
        .lose_mode_intent_ack
        .store(true, Ordering::SeqCst);
    assert!(service
        .set_approval_mode(id.clone(), caller(), ConversationApprovalMode::Auto)
        .await
        .is_err());
    let opens = provider.open_calls.load(Ordering::SeqCst);
    let closes = provider.close_calls.load(Ordering::SeqCst);
    *repository.mode_loaded_reply.lock().unwrap() = Some(Conversation::new(
        ConversationId::new(&Uuid::from_u128(2).to_string()).unwrap(),
        Creation::new(
            nessa_auth::domain::Owner::person(
                OrganizationId::new("org").unwrap(),
                PrincipalId::new("person").unwrap(),
            ),
            PrincipalId::new("person").unwrap(),
            "desktop".into(),
            "other-create".into(),
            1,
        )
        .unwrap(),
        AgentId::CLAUDE,
        ConversationModelId::new("test").unwrap(),
        ConversationApprovalMode::Ask,
    ));
    let blocked = service.read(id.clone(), caller()).await.unwrap();
    assert!(blocked.approval_mode_change.is_some());
    assert_eq!(
        blocked.selection.unwrap().approval_mode,
        ConversationApprovalMode::Ask
    );
    assert!(!blocked.capabilities.queue && !blocked.capabilities.steer);
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), opens);
    assert_eq!(provider.close_calls.load(Ordering::SeqCst), closes);
    terminal_publication(&service, &repository, &id, ConversationApprovalMode::Ask).await;
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn retained_stopping_publication_refuses_current_reads_until_confirmed_cleanup() {
    for committed in [false, true] {
        for fault in [
            ModeReadbackFault::Refuse,
            ModeReadbackFault::InvokePanic,
            ModeReadbackFault::PollPanic,
        ] {
            let (service, provider, repository, id, _, actor) = ready_mode_case().await;
            let opens = provider.open_calls.load(Ordering::SeqCst);
            let changes = provider.mode_updates.lock().unwrap().len();
            if committed {
                repository
                    .lose_mode_commit_ack
                    .store(true, Ordering::SeqCst);
            } else {
                *repository.mode_terminal_fault.lock().unwrap() =
                    Some(ModeTerminalFault::PollBefore);
            }
            *repository.mode_readback_fault.lock().unwrap() = Some(fault);
            *provider.close_failure.lock().unwrap() = Some(AgentError::CleanupUncertain);
            let mut live_changes = service.live_changes(&id);
            assert!(matches!(
                service
                    .set_approval_mode(id.clone(), actor.clone(), ConversationApprovalMode::Auto)
                    .await,
                Err(ConversationError::ApprovalModeUncertain)
            ));
            live_changes.borrow_and_update();
            // No private strong inspection handle pins the lease across cleanup.
            for opening in [ReadOpening::Open, ReadOpening::LiveOnly] {
                let read = service.read_at(id.clone(), caller(), opening).await;
                match read {
                    Err(ConversationError::Closed) => {}
                    Ok((view, _)) if !committed => {
                        assert!(view.approval_mode_change.is_some());
                        assert!(!view.capabilities.queue && !view.capabilities.steer);
                    }
                    other => {
                        panic!("{fault:?} committed={committed} opening={opening:?}: {other:?}")
                    }
                }
            }
            let follow_view = current(&service, id.clone(), caller()).await;
            match follow_view {
                Err(ConversationError::Closed) => {}
                Ok(follow_view) if !committed => {
                    assert!(follow_view.approval_mode_change.is_some());
                    assert!(!follow_view.capabilities.queue && !follow_view.capabilities.steer);
                }
                _ => panic!("current follow published an unmarked stopped owner"),
            }
            if committed {
                service
                    .set_approval_mode(id.clone(), actor, ConversationApprovalMode::Auto)
                    .await
                    .unwrap();
                assert!(matches!(
                    service.read(id.clone(), caller()).await,
                    Err(ConversationError::Closed)
                ));
            }
            assert_eq!(provider.open_calls.load(Ordering::SeqCst), opens);
            assert_eq!(provider.mode_updates.lock().unwrap().len(), changes + 1);
            *provider.close_failure.lock().unwrap() = None;
            service.close(id.clone(), caller()).await.unwrap();
            assert!(live_changes.has_changed().unwrap());
            terminal_publication(&service, &repository, &id, ConversationApprovalMode::Auto).await;
            service.shutdown().await.unwrap();
        }
    }
}

#[tokio::test]
async fn a_pending_mode_view_rechecks_its_owner_after_the_title_wait() {
    for confirmed in [false, true] {
        let summaries = Arc::new(MemorySummaries::default());
        let (service, provider, repository, _, _) = mode_fixture_with_summaries(summaries.clone());
        let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
        service
            .create(id.clone(), caller(), RequestedConversation::default())
            .await
            .unwrap();
        service.read(id.clone(), caller()).await.unwrap();
        repository
            .begin_mode_change(ConversationModeRequest {
                conversation_id: id.clone(),
                organization_id: OrganizationId::new("org").unwrap(),
                request_id: "pending-mode".into(),
                initiator_principal_id: PrincipalId::new("person").unwrap(),
                initiator_surface_id: "desktop".into(),
                prior: ConversationApprovalMode::Ask,
                requested: ConversationApprovalMode::Auto,
                state: ConversationModeRequestState::Pending,
                application: None,
                requested_at_ms: 1_700_000_000_124,
            })
            .await
            .unwrap();
        let (entered, waiting) = oneshot::channel();
        let (release, gate) = oneshot::channel();
        *summaries.load_gate.lock().unwrap() = Some((entered, gate));
        let reader = service.clone();
        let reading_id = id.clone();
        let reading = tokio::spawn(async move { current(&reader, reading_id, caller()).await });
        tokio::time::timeout(Duration::from_secs(5), waiting)
            .await
            .unwrap()
            .unwrap();
        if !confirmed {
            *provider.close_failure.lock().unwrap() = Some(AgentError::CleanupUncertain);
        }
        let close = service.close(id.clone(), caller()).await;
        assert_eq!(close.is_ok(), confirmed);
        release.send(()).unwrap();
        assert!(matches!(
            tokio::time::timeout(Duration::from_secs(5), reading)
                .await
                .unwrap()
                .unwrap(),
            Err(ConversationError::Closed)
        ));
        *provider.close_failure.lock().unwrap() = None;
        service.close(id.clone(), caller()).await.unwrap();
        service.shutdown().await.unwrap();
    }
}

#[tokio::test(start_paused = true)]
async fn retained_stopping_publication_rechecks_owner_after_summary_wait() {
    for confirmed in [false, true] {
        let summaries = Arc::new(MemorySummaries::default());
        let (service, provider, _, _, _) = mode_fixture_with_summaries(summaries.clone());
        let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
        service
            .create(id.clone(), caller(), RequestedConversation::default())
            .await
            .unwrap();
        service.read(id.clone(), caller()).await.unwrap();
        let (entered, waiting) = oneshot::channel();
        let (release, gate) = oneshot::channel();
        *summaries.load_gate.lock().unwrap() = Some((entered, gate));
        let reader = service.clone();
        let reading_id = id.clone();
        let reading = tokio::spawn(async move { current(&reader, reading_id, caller()).await });
        waiting.await.unwrap();
        if !confirmed {
            *provider.close_failure.lock().unwrap() = Some(AgentError::CleanupUncertain);
        }
        let mut changes = service.live_changes(&id);
        changes.borrow_and_update();
        let close = service.shutdown().await;
        assert!(matches!(
            close,
            Err(ConversationError::RetirementAdmission { .. })
        ));
        if confirmed {
            assert!(
                changes.has_changed().unwrap(),
                "confirmed release wakes the existing follow"
            );
        }
        release.send(()).unwrap();
        assert!(matches!(
            reading.await.unwrap(),
            Err(ConversationError::Closed)
        ));
        *provider.close_failure.lock().unwrap() = None;
        service.stop_active_agents().await.unwrap();
    }
}
fn foreign_metadata() -> Conversation {
    Conversation::new(
        ConversationId::new(&Uuid::from_u128(2).to_string()).unwrap(),
        Creation::new(
            nessa_auth::domain::Owner::person(
                OrganizationId::new("org").unwrap(),
                PrincipalId::new("person").unwrap(),
            ),
            PrincipalId::new("person").unwrap(),
            "historical-window".into(),
            "foreign-create".into(),
            1,
        )
        .unwrap(),
        AgentId::CLAUDE,
        ConversationModelId::new("foreign-model").unwrap(),
        ConversationApprovalMode::Auto,
    )
}
#[tokio::test]
async fn metadata_query_target_fences_effect_entry_paths() {
    let (service, provider, repository, _, audit) = mode_fixture();
    let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    service
        .create(id.clone(), caller(), RequestedConversation::default())
        .await
        .unwrap();
    service
        .set_approval_mode(id.clone(), caller(), ConversationApprovalMode::Ask)
        .await
        .unwrap();
    let opens = provider.open_calls.load(Ordering::SeqCst);
    let closes = provider.close_calls.load(Ordering::SeqCst);
    let updates = provider.mode_updates.lock().unwrap().len();
    let audited = audit.records.lock().unwrap().len();
    let mut accepted_foreign = Vec::new();
    for entry in [
        "create",
        "recover",
        "mode",
        "close",
        "archive",
        "delete",
        "live-only",
    ] {
        *repository.mode_loaded_reply.lock().unwrap() = Some(foreign_metadata());
        let result = match entry {
            "create" => service
                .create(id.clone(), caller(), RequestedConversation::default())
                .await
                .map(|_| ()),
            "recover" => service.read(id.clone(), caller()).await.map(|_| ()),
            "mode" => service
                .set_approval_mode(id.clone(), caller(), ConversationApprovalMode::Auto)
                .await
                .map(|_| ()),
            "close" => service.close(id.clone(), caller()).await,
            "archive" => service
                .archive(id.clone(), caller(), true)
                .await
                .map(|_| ()),
            "delete" => service.delete(id.clone(), caller()).await.map(|_| ()),
            "live-only" => service
                .read_at(id.clone(), caller(), ReadOpening::LiveOnly)
                .await
                .map(|_| ()),
            _ => unreachable!(),
        };
        let refused = if entry == "delete" {
            matches!(result, Err(ConversationError::Metadata))
        } else {
            matches!(
                result,
                Err(ConversationError::Storage(StorageError::IdentityMismatch))
            )
        };
        if !refused {
            accepted_foreign.push(entry);
        }
    }
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), opens);
    assert_eq!(provider.close_calls.load(Ordering::SeqCst), closes);
    assert_eq!(provider.mode_updates.lock().unwrap().len(), updates);
    assert_eq!(audit.records.lock().unwrap().len(), audited);
    assert!(repository
        .records
        .lock()
        .unwrap()
        .get(&id)
        .unwrap()
        .deletion()
        .is_none());
    service.shutdown().await.unwrap();
    assert!(
        accepted_foreign.is_empty(),
        "foreign metadata authorized {accepted_foreign:?}"
    );
}

#[tokio::test]
async fn metadata_query_target_fences_publication_after_summary_await() {
    for opening in [ReadOpening::Open, ReadOpening::LiveOnly] {
        let summaries = Arc::new(MemorySummaries::default());
        let (service, _, repository, _, _) = mode_fixture_with_summaries(summaries.clone());
        let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
        service
            .create(id.clone(), caller(), RequestedConversation::default())
            .await
            .unwrap();
        service.read(id.clone(), caller()).await.unwrap();
        let (entered, waiting) = oneshot::channel();
        let (release, gate) = oneshot::channel();
        *summaries.load_gate.lock().unwrap() = Some((entered, gate));
        let reader = service.clone();
        let target = id.clone();
        let reading = tokio::spawn(async move { reader.read_at(target, caller(), opening).await });
        waiting.await.unwrap();
        *repository.mode_loaded_reply.lock().unwrap() = Some(foreign_metadata());
        release.send(()).unwrap();
        assert!(matches!(
            reading.await.unwrap(),
            Err(ConversationError::Storage(StorageError::IdentityMismatch))
        ));
        assert_eq!(
            service
                .read_at(id.clone(), caller(), opening)
                .await
                .unwrap()
                .0
                .conversation_id,
            id.to_string()
        );
        service.shutdown().await.unwrap();
    }
}

#[tokio::test]
async fn terminal_panic_payload_ownership_preserves_settlement() {
    let mut violations = Vec::new();
    for payload_drop in [false, true] {
        for stage in 0..4 {
            let (service, provider, repository, id, _, actor) = ready_mode_case().await;
            let mutations = provider.mode_updates.lock().unwrap().len();
            let closes = provider.close_calls.load(Ordering::SeqCst);
            repository
                .mode_panic_payload_drop
                .store(payload_drop, Ordering::SeqCst);
            match stage {
                0 => {
                    *repository.mode_terminal_fault.lock().unwrap() =
                        Some(ModeTerminalFault::InvokeAfter)
                }
                1 => {
                    *repository.mode_terminal_fault.lock().unwrap() =
                        Some(ModeTerminalFault::PollAfter)
                }
                2 | 3 => {
                    repository
                        .lose_mode_commit_ack
                        .store(true, Ordering::SeqCst);
                    *repository.mode_readback_fault.lock().unwrap() = Some(if stage == 2 {
                        ModeReadbackFault::InvokePanic
                    } else {
                        ModeReadbackFault::PollPanic
                    });
                }
                _ => unreachable!(),
            }
            let result = service
                .set_approval_mode(id.clone(), actor, ConversationApprovalMode::Auto)
                .await;
            let settled = if stage < 2 {
                matches!(result, Ok(ConversationApprovalMode::Auto))
            } else {
                matches!(result, Err(ConversationError::ApprovalModeUncertain))
            };
            let stored = repository.load(&id).await.unwrap().unwrap().approval_mode();
            let view = current(&service, id.clone(), caller()).await.unwrap();
            let shown = view.selection.unwrap().approval_mode;
            let changes = provider.mode_updates.lock().unwrap().len();
            let cleanups = provider.close_calls.load(Ordering::SeqCst);
            let cleanup_owned = if stage < 2 {
                cleanups == closes
            } else {
                cleanups == closes + 1
            };
            if !settled
                || stored != ConversationApprovalMode::Auto
                || shown != stored
                || changes != mutations + 1
                || !cleanup_owned
                || view.approval_mode_change.is_some()
            {
                violations.push((
                    payload_drop,
                    stage,
                    result,
                    stored,
                    shown,
                    changes,
                    cleanups,
                ));
            }
            service.shutdown().await.unwrap();
        }
    }
    assert!(
        violations.is_empty(),
        "terminal panic escaped owned settlement: {violations:?}"
    );
}

#[cfg(test)]
#[path = "approval_mode/unchanged.rs"]
mod unchanged;

/// A mode changed while the agent was attached is held by that attachment.
/// A failed turn that ends the attachment leaves an agent whose next one
/// would open at the mode it was first opened with, so the message after the
/// failure was refused as `approval_mode_not_applied` for as long as the
/// gateway ran, and a retry could run under the old mode. The next message
/// closes that agent and opens the conversation again at its record's mode.
/// Found by the conversation stress check (`verification/desktop/scripts/conversation-stress.mjs`).
#[tokio::test]
async fn a_message_after_a_failed_turn_runs_at_the_mode_chosen_live() {
    use nessa_agent_ports::agent_execution::providers::{
        ExecutionReport, ObservationFailure, ObservationFailureCause, ProviderExecutionReply,
        ProviderSessionState,
    };
    let (service, provider, _repository, id, _, actor) = ready_mode_case().await;
    service
        .set_approval_mode(id.clone(), actor, ConversationApprovalMode::Full)
        .await
        .unwrap();
    assert_eq!(
        *provider.mode_updates.lock().unwrap(),
        vec![nessa_agent_ports::agent_execution::providers::ApprovalMode::Full]
    );
    let failure = AgentError::Protocol("the provider refused the prompt".into());
    *provider.execution_reply.lock().unwrap() =
        Some(ProviderExecutionReply::Finished(ExecutionReport::new(
            Some(Err(failure.clone())),
            None,
            ProviderSessionState::CleanupRequired,
        )));
    *provider.execution_observation_failure.lock().unwrap() = Some(ObservationFailure::new(
        failure,
        ObservationFailureCause::ExecutionFailed,
    ));
    let message = |text: &str| SubmittedMessage {
        uploads: Vec::new(),
        text: text.into(),
        ..SubmittedMessage::default()
    };
    service
        .submit(
            id.clone(),
            caller(),
            "fails".into(),
            message("This one fails"),
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let view = service.read(id.clone(), caller()).await.unwrap();
            if view.messages.first().is_some_and(|message| {
                message.status == nessa_session_view::view::ConversationMessageStatus::Failed
            }) && provider.close_calls.load(Ordering::SeqCst) >= 1
            {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the failed turn ends the attachment");
    let opened = provider.open_calls.load(Ordering::SeqCst);

    service
        .submit(
            id.clone(),
            caller(),
            "after".into(),
            message("And now?"),
            SubmissionMode::Queue,
        )
        .await
        .expect("the message after a failed turn is sent at the chosen mode");
    tokio::time::timeout(Duration::from_secs(5), async {
        while !provider
            .executions
            .lock()
            .unwrap()
            .iter()
            .any(|execution| execution == "after")
        {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the message reaches the provider");
    assert!(provider.open_calls.load(Ordering::SeqCst) > opened);
    let view = service.read(id.clone(), caller()).await.unwrap();
    assert_eq!(
        view.selection.as_ref().unwrap().approval_mode,
        ConversationApprovalMode::Full
    );
    service.shutdown().await.unwrap();
}

/// The same failure, with messages sent while it is still settling: one
/// queued behind the failing turn, and more sent the moment it fails. None
/// is refused as `approval_mode_not_applied`, or as closed: each waits for
/// the failed agent to settle, which closes it and opens the conversation
/// again at its record's mode, and a message the stopping agent or one at
/// another mode refused is offered again. Found by the conversation chaos check
/// (`verification/desktop/scripts/conversation-chaos.mjs`).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn messages_sent_while_a_failed_turn_settles_are_not_refused_for_the_mode() {
    use nessa_agent_ports::agent_execution::providers::{
        ExecutionReport, ObservationFailure, ObservationFailureCause, ProviderExecutionReply,
        ProviderSessionState,
    };
    let (service, provider, _repository, _, _) = mode_fixture();
    let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    service
        .create(id.clone(), caller(), RequestedConversation::default())
        .await
        .unwrap();
    // Changed live, so a new attachment would open at the agent's first mode.
    // The agent opening the conversation may still be busy for a moment.
    let changed = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            match service
                .set_approval_mode(id.clone(), caller(), ConversationApprovalMode::Full)
                .await
            {
                Err(ConversationError::TurnRunning) => {
                    tokio::time::sleep(Duration::from_millis(10)).await
                }
                other => break other,
            }
        }
    })
    .await
    .expect("the opening agent settles");
    changed.unwrap();
    let failure = AgentError::Protocol("the provider refused the prompt".into());
    *provider.execution_reply.lock().unwrap() =
        Some(ProviderExecutionReply::Finished(ExecutionReport::new(
            Some(Err(failure.clone())),
            None,
            ProviderSessionState::CleanupRequired,
        )));
    *provider.execution_observation_failure.lock().unwrap() = Some(ObservationFailure::new(
        failure,
        ObservationFailureCause::ExecutionFailed,
    ));
    let (release, gate) = oneshot::channel();
    *provider.execution_gate.lock().unwrap() = Some(gate);
    let message = |text: &str| SubmittedMessage {
        uploads: Vec::new(),
        text: text.into(),
        ..SubmittedMessage::default()
    };
    service
        .submit(
            id.clone(),
            caller(),
            "fails".into(),
            message("This one fails"),
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    tokio::time::timeout(
        Duration::from_secs(5),
        provider.execution_started.notified(),
    )
    .await
    .expect("the failing turn reaches the provider");
    service
        .submit(
            id.clone(),
            caller(),
            "behind".into(),
            message("Queued behind it"),
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    release.send(()).unwrap();
    for n in 0..20 {
        let sent = service
            .submit(
                id.clone(),
                caller(),
                format!("after-{n}"),
                message("And now?"),
                SubmissionMode::Queue,
            )
            .await;
        // Nor for the agent stopping after its failed turn: the message
        // waits for it to recover, or for the conversation to open again.
        assert!(
            !matches!(
                sent,
                Err(ConversationError::ApprovalModeNotApplied | ConversationError::Closed)
            ),
            "message {n} was refused: {sent:?}"
        );
    }
    service.shutdown().await.unwrap();
}

/// Automatic recovery must retain the confirmed preset before running the
/// queued-behind turn, and continue admitting messages while it runs. The
/// normalized factory owns that setting, so reopening needs no second live
/// mode command. Found by the conversation chaos check
/// (`verification/desktop/scripts/conversation-chaos.mjs`).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_agent_that_recovers_by_itself_keeps_the_mode_chosen_live() {
    use nessa_agent_domain::agent_execution::executions::ExecutionOutcome;
    use nessa_agent_ports::agent_execution::executions::ExecutionUpdate;
    use nessa_agent_ports::agent_execution::providers::{
        ApprovalMode, CleanupReport, CloseOutcome, ExecutionReport, ProviderExecutionReply,
        ProviderSessionState,
    };
    let (service, provider, _repository, _, _) = mode_fixture();
    provider.session_resume.store(true, Ordering::SeqCst);
    let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    service
        .create(id.clone(), caller(), RequestedConversation::default())
        .await
        .unwrap();
    let changed = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            match service
                .set_approval_mode(id.clone(), caller(), ConversationApprovalMode::Full)
                .await
            {
                Err(ConversationError::TurnRunning) => {
                    tokio::time::sleep(Duration::from_millis(10)).await
                }
                other => break other,
            }
        }
    })
    .await
    .expect("the opening agent settles");
    changed.unwrap();
    assert_eq!(*provider.mode_updates.lock().unwrap(), [ApprovalMode::Full]);
    // The agent finishes its turn and reports that it let its own process
    // go, so its next turn needs a new attachment.
    *provider.execution_updates.lock().unwrap() =
        vec![ExecutionUpdate::Finished(ExecutionOutcome::Completed)];
    *provider.execution_reply.lock().unwrap() =
        Some(ProviderExecutionReply::Finished(ExecutionReport::new(
            Some(Ok(ExecutionOutcome::Completed)),
            None,
            ProviderSessionState::CleanupReported(CleanupReport::confirmed(CloseOutcome {
                forced: false,
            })),
        )));
    let message = |text: &str| SubmittedMessage {
        uploads: Vec::new(),
        text: text.into(),
        ..SubmittedMessage::default()
    };
    let (release, gate) = oneshot::channel();
    *provider.execution_gate.lock().unwrap() = Some(gate);
    let started = provider.execution_started.notified();
    service
        .submit(
            id.clone(),
            caller(),
            "first".into(),
            message("The first turn"),
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(5), async {
        started.await;
        // The start notification precedes the fixture's gate capture. Keep
        // its first receiver alive until that execution has taken it, before
        // installing the queued turn's receiver below.
        while provider.execution_gate.lock().unwrap().is_some() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the first turn captures its provider gate");
    service
        .submit(
            id.clone(),
            caller(),
            "behind".into(),
            message("Queued behind it"),
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    // The turn behind waits, once started, until the test lets it go: a turn
    // a person has not finished with.
    let (release_behind, behind_gate) = oneshot::channel::<()>();
    *provider.execution_gate.lock().unwrap() = Some(behind_gate);
    let opens = provider.open_calls.load(Ordering::SeqCst);
    release.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(5), async {
        while !provider
            .executions
            .lock()
            .unwrap()
            .iter()
            .any(|execution| execution == "behind")
        {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap_or_else(|_| {
        panic!(
            "the turn behind starts on the agent's new attachment: {:?}, {} opens",
            provider.executions.lock().unwrap(),
            provider.open_calls.load(Ordering::SeqCst)
        )
    });
    assert!(
        provider.open_calls.load(Ordering::SeqCst) > opens,
        "the agent opened a new attachment by itself"
    );
    // The new attachment was put at the mode in force before the turn ran.
    assert_eq!(*provider.mode_updates.lock().unwrap(), [ApprovalMode::Full]);
    let live = service.resolve(&id, &caller()).await.unwrap();
    assert_eq!(
        live.agent.settings().approval_mode(),
        Some(ApprovalMode::Full)
    );
    drop(live);
    let sent = tokio::time::timeout(
        Duration::from_secs(5),
        service.submit(
            id.clone(),
            caller(),
            "after".into(),
            message("And now?"),
            SubmissionMode::Queue,
        ),
    )
    .await
    .expect("the message is answered while the turn behind runs");
    assert!(sent.is_ok(), "the message was refused: {sent:?}");
    release_behind.send(()).unwrap();
    service.shutdown().await.unwrap();
}

/// A review lives on the attachment that asked it. Once the agent let its own
/// process go, nothing holds a review, so an answer or a withdrawal is told it
/// is stale, as a read of the review is, not that the agent failed. Found by
/// the conversation chaos check.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_answer_to_an_agent_that_let_its_process_go_is_stale() {
    use nessa_agent_domain::agent_execution::executions::ExecutionOutcome;
    use nessa_agent_ports::agent_execution::executions::ExecutionUpdate;
    use nessa_agent_ports::agent_execution::providers::{
        CleanupReport, CloseOutcome, ExecutionReport, ProviderExecutionReply, ProviderSessionState,
    };
    let (service, provider, _repository, _, _) = mode_fixture();
    provider.session_resume.store(true, Ordering::SeqCst);
    let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    service
        .create(id.clone(), caller(), RequestedConversation::default())
        .await
        .unwrap();
    *provider.execution_updates.lock().unwrap() =
        vec![ExecutionUpdate::Finished(ExecutionOutcome::Completed)];
    *provider.execution_reply.lock().unwrap() =
        Some(ProviderExecutionReply::Finished(ExecutionReport::new(
            Some(Ok(ExecutionOutcome::Completed)),
            None,
            ProviderSessionState::CleanupReported(CleanupReport::confirmed(CloseOutcome {
                forced: false,
            })),
        )));
    service
        .submit(
            id.clone(),
            caller(),
            "only".into(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: "The only turn".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    let live = service.resolve(&id, &caller()).await.unwrap();
    tokio::time::timeout(Duration::from_secs(5), async {
        while live.agent.state().may_hold_program() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the agent lets its process go after its turn");
    drop(live);
    let answered = service
        .answer(
            id.clone(),
            caller(),
            "only".into(),
            "permission".into(),
            "0".repeat(32),
            "allow".into(),
            PermissionCaller::Owner,
        )
        .await;
    assert!(
        matches!(
            answered,
            Err(ConversationError::PermissionAnswer(ReviewError::NotWaiting))
        ),
        "{answered:?}"
    );
    let withdrawn = service
        .cancel_permission(
            id.clone(),
            caller(),
            "only".into(),
            "permission".into(),
            "0".repeat(32),
            "no".into(),
        )
        .await;
    assert!(
        matches!(
            withdrawn,
            Err(ConversationError::Review(ReviewError::NotWaiting))
        ),
        "{withdrawn:?}"
    );
    service.shutdown().await.unwrap();
}

/// An answer to a conversation with no agent live names a review nothing
/// holds: it is told so, and the conversation is not opened for it, which
/// past the live-agent bound would be refused `conversation_capacity` or
/// park another agent. Found by the conversation chaos check's extreme run.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_answer_to_a_conversation_with_no_agent_live_is_stale_and_opens_nothing() {
    let (service, provider, _repository, _, _) = mode_fixture();
    let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    service
        .create(id.clone(), caller(), RequestedConversation::default())
        .await
        .unwrap();
    service.close(id.clone(), caller()).await.unwrap();
    let opens = provider.open_calls.load(Ordering::SeqCst);
    let answered = service
        .answer(
            id.clone(),
            caller(),
            "execution".into(),
            "permission".into(),
            "0".repeat(32),
            "allow".into(),
            PermissionCaller::Owner,
        )
        .await;
    assert!(
        matches!(
            answered,
            Err(ConversationError::Review(ReviewError::NotWaiting))
        ),
        "{answered:?}"
    );
    let withdrawn = service
        .cancel_permission(
            id.clone(),
            caller(),
            "execution".into(),
            "permission".into(),
            "0".repeat(32),
            "no".into(),
        )
        .await;
    assert!(
        matches!(
            withdrawn,
            Err(ConversationError::Review(ReviewError::NotWaiting))
        ),
        "{withdrawn:?}"
    );
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), opens);
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn review_cold_preset_after_durable_configuration_is_applied() {
    let (service, provider, _repository, _, _) = mode_fixture();
    let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    service
        .create(id.clone(), caller(), RequestedConversation::default())
        .await
        .unwrap();
    service.read(id.clone(), caller()).await.unwrap();
    service
        .set_approval_mode(id.clone(), caller(), ConversationApprovalMode::Auto)
        .await
        .unwrap();
    let initial = service.live_now(&id, &caller()).await.unwrap().unwrap();
    assert_eq!(
        initial.agent.settings().approval_mode(),
        Some(ProviderApprovalMode::Auto)
    );
    drop(initial);
    service.close(id.clone(), caller()).await.unwrap();
    assert!(service.live_now(&id, &caller()).await.unwrap().is_none());
    let acknowledged = service
        .set_approval_mode(id.clone(), caller(), ConversationApprovalMode::Full)
        .await
        .unwrap();
    assert_eq!(acknowledged, ConversationApprovalMode::Full);
    let reopened = service.read(id.clone(), caller()).await;
    let live = service.live_now(&id, &caller()).await.unwrap();
    let actual = live.as_ref().map(|v| v.agent.settings().approval_mode());
    let updates = provider.mode_updates.lock().unwrap().clone();
    drop(live);
    service.shutdown().await.unwrap();
    assert!(reopened.is_ok(), "acknowledged cold preset must reopen: {reopened:?}; actual={actual:?}; updates={updates:?}");
    assert_eq!(
        actual,
        Some(Some(ProviderApprovalMode::Full)),
        "acknowledged Full reopened another durable preset; updates={updates:?}"
    );
}

// A model control also creates current_configuration. Returning to the fixture's
// initial model keeps its declared Full preset support, without widening that
// fixture's deliberately Ask-only second model.
async fn cold_preset_preserves_durable_owner(saved_model: bool, restart: bool) {
    use nessa_agent_ports::agent_execution::executions::ExecutionAuditRecord;
    use nessa_session_view::domain::ConversationModelId;
    let (mut service, provider, repository, execution_audit, mode_audit) = mode_fixture();
    let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    service
        .create(id.clone(), caller(), RequestedConversation::default())
        .await
        .unwrap();
    service.read(id.clone(), caller()).await.unwrap();
    if saved_model {
        for model in ["second-model", "test"] {
            service
                .set_model(
                    id.clone(),
                    caller(),
                    None,
                    ConversationModelId::new(model).unwrap(),
                )
                .await
                .unwrap();
        }
    } else {
        service
            .set_approval_mode(id.clone(), caller(), ConversationApprovalMode::Auto)
            .await
            .unwrap();
    }
    let saved_model_record = service
        .live_now(&id, &caller())
        .await
        .unwrap()
        .unwrap()
        .agent
        .session()
        .snapshot()
        .await
        .unwrap()
        .model_change;
    let storage = service.inner.storage.clone();
    if restart {
        service.shutdown().await.unwrap();
        let (mut replacement, _, _, _, _) = mode_fixture();
        let inner = Arc::get_mut(&mut replacement.inner).unwrap();
        inner.storage = storage;
        inner.metadata = repository.clone();
        inner.agents = mode_agents(provider.clone(), execution_audit.clone());
        inner.mode_audit = mode_audit.clone();
        service = replacement;
    } else {
        service.close(id.clone(), caller()).await.unwrap();
    }
    assert!(service.live_now(&id, &caller()).await.unwrap().is_none());
    let actor = caller();
    let acknowledged = service
        .set_approval_mode(id.clone(), actor.clone(), ConversationApprovalMode::Full)
        .await;
    let reopened = service.read(id.clone(), caller()).await;
    let live = service.live_now(&id, &caller()).await.unwrap();
    let native = live
        .as_ref()
        .map(|live| live.agent.settings().approval_mode());
    let snapshot = match live.as_ref() {
        Some(live) => live.agent.session().snapshot().await,
        None => None,
    };
    drop(live);
    let sent = service
        .submit(
            id.clone(),
            caller(),
            "after-cold-preset".into(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: "after cold preset".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
        )
        .await;
    let admitted = execution_audit
        .records
        .lock()
        .unwrap()
        .iter()
        .find_map(|record| match record {
            ExecutionAuditRecord::QueueAdmitted(record)
                if record.execution_id().as_str() == "after-cold-preset" =>
            {
                Some(record.approval_mode())
            }
            _ => None,
        });
    let request = repository
        .mode_change(&id, &actor.action_id)
        .await
        .unwrap()
        .unwrap();
    let committed = repository.load(&id).await.unwrap().unwrap();
    let updates = provider.mode_updates.lock().unwrap().clone();
    let pending = repository.pending_mode_change(&id).await.unwrap();
    service.shutdown().await.unwrap();
    assert_eq!(acknowledged.unwrap(), ConversationApprovalMode::Full);
    assert!(reopened.is_ok(), "reopen: {reopened:?}");
    assert_eq!(
        native,
        Some(Some(ProviderApprovalMode::Full)),
        "saved_model={saved_model}, restart={restart}, native updates={updates:?}"
    );
    assert_eq!(committed.approval_mode(), ConversationApprovalMode::Full);
    assert_eq!(
        request.application,
        Some(ConversationModeApplication::Applied)
    );
    assert_eq!(request.state, ConversationModeRequestState::Applied);
    assert!(pending.is_none());
    assert_eq!(updates.last(), Some(&ProviderApprovalMode::Full));
    assert!(sent.is_ok(), "fresh admission: {sent:?}");
    assert_eq!(admitted, Some(Some(ProviderApprovalMode::Full)));
    let snapshot = snapshot.unwrap();
    assert_eq!(
        snapshot
            .current_configuration
            .unwrap()
            .after()
            .approval_mode(),
        Some(ProviderApprovalMode::Full)
    );
    assert_eq!(snapshot.model_change.is_some(), saved_model);
    assert_eq!(snapshot.model_change, saved_model_record);
    assert_eq!(snapshot.provider.model_id(), "test");
}

#[tokio::test]
async fn cold_preset_after_saved_preset_and_close_agrees_with_admission() {
    cold_preset_preserves_durable_owner(false, false).await;
}
#[tokio::test]
async fn cold_preset_after_saved_preset_and_restart_agrees_with_admission() {
    cold_preset_preserves_durable_owner(false, true).await;
}
#[tokio::test]
async fn cold_preset_after_saved_model_and_close_agrees_with_admission() {
    cold_preset_preserves_durable_owner(true, false).await;
}
#[tokio::test]
async fn cold_preset_after_saved_model_and_restart_agrees_with_admission() {
    cold_preset_preserves_durable_owner(true, true).await;
}

#[tokio::test]
async fn cold_preset_without_sdk_configuration_remains_deferred() {
    let (service, provider, repository, _, _) = mode_fixture();
    let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    service
        .create(id.clone(), caller(), RequestedConversation::default())
        .await
        .unwrap();
    service.close(id.clone(), caller()).await.unwrap();
    assert!(service.live_now(&id, &caller()).await.unwrap().is_none());
    let opens = provider.open_calls.load(Ordering::SeqCst);
    let actor = caller();
    service
        .set_approval_mode(id.clone(), actor.clone(), ConversationApprovalMode::Full)
        .await
        .unwrap();
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), opens);
    assert_eq!(
        repository
            .mode_change(&id, &actor.action_id)
            .await
            .unwrap()
            .unwrap()
            .application,
        Some(ConversationModeApplication::Deferred)
    );
    let view = service.read(id.clone(), caller()).await.unwrap();
    assert_eq!(
        view.selection.unwrap().approval_mode,
        ConversationApprovalMode::Full
    );
    let live = service.live_now(&id, &caller()).await.unwrap().unwrap();
    let mode = live.agent.settings().approval_mode();
    drop(live);
    service.shutdown().await.unwrap();
    assert_eq!(mode, Some(ProviderApprovalMode::Full));
    assert!(provider.mode_updates.lock().unwrap().is_empty());
}

#[tokio::test]
async fn cold_preset_unchanged_with_saved_configuration_does_not_open() {
    let (service, provider, _, _, _) = mode_fixture();
    let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    service
        .create(id.clone(), caller(), RequestedConversation::default())
        .await
        .unwrap();
    service.read(id.clone(), caller()).await.unwrap();
    service
        .set_approval_mode(id.clone(), caller(), ConversationApprovalMode::Auto)
        .await
        .unwrap();
    service.close(id.clone(), caller()).await.unwrap();
    let opens = provider.open_calls.load(Ordering::SeqCst);
    let updates = provider.mode_updates.lock().unwrap().clone();
    service
        .set_approval_mode(id.clone(), caller(), ConversationApprovalMode::Auto)
        .await
        .unwrap();
    assert!(service.live_now(&id, &caller()).await.unwrap().is_none());
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), opens);
    assert_eq!(*provider.mode_updates.lock().unwrap(), updates);
    service.shutdown().await.unwrap();
}

/// A turn of two reviews, both waiting on the person; the view lists both.
async fn two_waiting_reviews(
    service: &ConversationService,
    provider: &ProviderFactory,
) -> (ConversationId, oneshot::Sender<()>) {
    provider.request_permission.store(2, Ordering::SeqCst);
    provider.answer_succeeds.store(true, Ordering::SeqCst);
    provider.offer_deny.store(true, Ordering::SeqCst);
    provider
        .offer_kept_allow_first
        .store(true, Ordering::SeqCst);
    let (finish, gate) = oneshot::channel();
    *provider.permission_gate.lock().unwrap() = Some(gate);
    let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    service
        .create(id.clone(), caller(), RequestedConversation::default())
        .await
        .unwrap();
    service
        .submit(
            id.clone(),
            caller(),
            "reviews".into(),
            SubmittedMessage {
                person_words: Vec::new(),
                returns_ask: false,
                follow_up_of: None,
                expected_ask_id: None,
                expected_selection: None,
                sent_from: None,
                voice_grant_id: None,
                uploads: Vec::new(),
                text: "change files".into(),
                images: Vec::new(),
                files: Vec::new(),
                artifact: None,
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(2), async {
        while service
            .read(id.clone(), caller())
            .await
            .unwrap()
            .permissions
            .len()
            != 2
        {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    (id, finish)
}

#[tokio::test]
async fn raising_to_full_mid_turn_allows_each_waiting_review_once_as_the_modes_answer() {
    let (service, provider, _, _, _) = mode_fixture();
    let (id, finish) = two_waiting_reviews(&service, &provider).await;
    let raiser = caller();
    service
        .set_approval_mode(id.clone(), raiser.clone(), ConversationApprovalMode::Full)
        .await
        .unwrap();
    let answers = provider.permission_answers.lock().unwrap().clone();
    assert_eq!(answers.len(), 2, "each waiting review is answered once");
    for answer in &answers {
        // Allow once, never the harness's "Always allow" listed before it.
        assert_eq!(answer.option_id.as_str(), "allow");
        assert!(matches!(
            answer.attribution.basis(),
            ApprovalBasis::Mode(mode) if mode.name() == "full"
        ));
        assert_eq!(answer.attribution.actor().request_id(), raiser.action_id);
        assert!(answer.key.is_some());
    }
    let view = service.read(id.clone(), caller()).await.unwrap();
    assert!(view.permissions.is_empty());
    let _ = finish.send(());
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_full_raise_allows_a_review_that_is_still_being_saved() {
    let (hold, held) = tokio::sync::watch::channel(true);
    let storage = Arc::new(super::faulty_storage::FaultyStorage {
        fault: super::faulty_storage::Fault::HoldsReviews { held },
        inner: Arc::new(InMemoryStorage::new()),
    });
    let summaries = Arc::new(MemorySummaries::default());
    let (service, provider, _, _, _) = mode_fixture_with_storage(summaries, storage);
    provider.request_permission.store(1, Ordering::SeqCst);
    provider.answer_succeeds.store(true, Ordering::SeqCst);
    let (finish, gate) = oneshot::channel();
    *provider.permission_gate.lock().unwrap() = Some(gate);
    let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    let created = service.create(id.clone(), caller(), RequestedConversation::default());
    created.await.unwrap();
    let asks = SubmittedMessage {
        text: "change files".into(),
        ..SubmittedMessage::default()
    };
    let sent = service.submit(
        id.clone(),
        caller(),
        "saving".into(),
        asks,
        SubmissionMode::Queue,
    );
    sent.await.unwrap();
    let live = service.resolve(&id, &caller()).await.unwrap();
    tokio::time::timeout(Duration::from_secs(2), async {
        while live.permissions().is_empty() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    let view = service.read(id.clone(), caller()).await.unwrap();
    assert!(view.permissions.is_empty());
    let raising = tokio::spawn({
        let (service, id) = (service.clone(), id.clone());
        async move {
            let full = ConversationApprovalMode::Full;
            service.set_approval_mode(id, caller(), full).await
        }
    });
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(provider.permission_answers.lock().unwrap().is_empty());
    hold.send(false).unwrap();
    raising.await.unwrap().unwrap();
    assert_eq!(provider.permission_answers.lock().unwrap().len(), 1);
    let _ = finish.send(());
    drop(live);
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_full_raise_whose_answer_cannot_be_audited_fails_after_trying_every_review() {
    let (service, provider, _, _, _) = mode_fixture();
    let (id, finish) = two_waiting_reviews(&service, &provider).await;
    // The agent takes Full, then neither answer can be audited.
    provider.answer_succeeds.store(false, Ordering::SeqCst);
    *provider.answer_failure.lock().unwrap() = Some((
        AgentError::AuditFailure,
        nessa_agent_ports::agent_execution::permissions::PermissionSelectionState::Pending,
    ));
    let raiser = caller();
    let raise =
        || service.set_approval_mode(id.clone(), raiser.clone(), ConversationApprovalMode::Full);
    let audit_failed = |raised: &Result<ConversationApprovalMode, ConversationError>| {
        matches!(
            raised,
            Err(ConversationError::PermissionAnswer(
                ReviewError::Unrecorded { .. }
            ))
        )
    };
    let raised = raise().await;
    assert!(audit_failed(&raised), "{raised:?}");
    // Each review was tried, and the mode the agent took stays taken.
    assert_eq!(provider.permission_answers.lock().unwrap().len(), 2);
    let view = service.read(id.clone(), caller()).await.unwrap();
    assert_eq!(
        view.selection.unwrap().approval_mode,
        ConversationApprovalMode::Full
    );
    assert_eq!(view.permissions.len(), 2);
    // A replay of the same request (a lost reply, a retry) tries the
    // unanswered reviews again and still reports their failure, never the
    // saved mode alone.
    let replayed = raise().await;
    assert!(audit_failed(&replayed), "{replayed:?}");
    assert_eq!(provider.permission_answers.lock().unwrap().len(), 4);
    // Once they can be audited, the replay answers them and succeeds.
    provider.answer_succeeds.store(true, Ordering::SeqCst);
    assert_eq!(raise().await.unwrap(), ConversationApprovalMode::Full);
    assert_eq!(provider.permission_answers.lock().unwrap().len(), 6);
    assert!(service
        .read(id.clone(), caller())
        .await
        .unwrap()
        .permissions
        .is_empty());
    // Nothing is left to replay.
    assert_eq!(raise().await.unwrap(), ConversationApprovalMode::Full);
    assert_eq!(provider.permission_answers.lock().unwrap().len(), 6);
    let _ = finish.send(());
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn raising_to_auto_mid_turn_leaves_waiting_reviews_to_the_person() {
    let (service, provider, _, _, _) = mode_fixture();
    let (id, finish) = two_waiting_reviews(&service, &provider).await;
    service
        .set_approval_mode(id.clone(), caller(), ConversationApprovalMode::Auto)
        .await
        .unwrap();
    assert!(provider.permission_answers.lock().unwrap().is_empty());
    assert_eq!(
        service
            .read(id.clone(), caller())
            .await
            .unwrap()
            .permissions
            .len(),
        2
    );
    let _ = finish.send(());
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn the_view_lists_a_harness_kept_allow_after_allow_once() {
    let (service, provider, _, _, _) = mode_fixture();
    let (id, finish) = two_waiting_reviews(&service, &provider).await;
    let view = service.read(id.clone(), caller()).await.unwrap();
    assert_eq!(view.permissions.len(), 2);
    for entry in &view.permissions {
        let shown = service
            .waiting_review(id.clone(), caller(), &entry.review)
            .await
            .unwrap();
        let ids: Vec<&str> = shown.options.iter().map(|o| o.id.as_str()).collect();
        assert_eq!(ids, ["allow", "reject", "allow-always"]);
    }
    let _ = finish.send(());
    service.shutdown().await.unwrap();
}

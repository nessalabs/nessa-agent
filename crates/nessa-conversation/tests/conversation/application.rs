//! Shared conversation ownership and admission tests use real SDK scheduling.
use super::{
    service::startup_failure, ConversationAgent, ConversationAgents, ConversationCaller,
    ConversationCreation, ConversationCreationAudit, ConversationCreationAuditRecord,
    ConversationDependencies, ConversationError, ConversationFuture, ConversationLimits,
    ConversationOwnershipState, ConversationRepository, ConversationService,
    ProviderSessionErasers, RequestedAgent, RequestedConversation, RuntimeReadiness,
    SubmissionMode, SubmittedMessage, UnfinishedDeletions,
};
use crate::application::StopCause;
use crate::application::{
    ConversationAgentSwitch, ConversationModelApplication, ConversationModelRequest,
    ConversationModelRequestState, SelectionRecord,
};
use crate::domain::Creation;
use crate::{
    conversation_test_support::{
        capabilities, fixture, mode_agents, mode_fixture, only, AcceptingCreationAudit,
        AcceptingDeletionAudit, AcceptingModeAudit, MemoryRepository, MemorySummaries, Provider,
        ProviderFactory, RecordingFileLinkAudit, RecordingModeAudit, RecordingModeExecutionAudit,
        RecordingTurnOriginAudit, TestClock, Unlisted, DELETION_BUDGETS,
    },
    domain::{Conversation, ConversationDeletion},
};
use nessa_agent_domain::agent_execution::{
    executions::{ExecutionId, MessageChunk, MessageId},
    permissions::PermissionAuthorityError,
};
use nessa_agent_engine::handles::CloseError;
use nessa_agent_engine::handles::ReviewError;
use nessa_agent_ports::agent_execution::executions::{
    ExecutionController, ExecutionEvent, ExecutionUpdate,
};
use nessa_agent_ports::agent_execution::permissions::PermissionCaller;
use nessa_agent_ports::agent_execution::providers::ApprovalMode as ProviderApprovalMode;
use nessa_agent_ports::agent_execution::providers::HarnessHostIdentity;
use nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock;
use nessa_auth::application::owner_moves::OwnerMoving;
use nessa_conversation_core::ConversationId;
use nessa_product_values::shapes::SessionErrorCode;
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
use nessa_session_view::domain::{ConversationSummary, ConversationTitle};
use nessa_session_view::view::{
    ConversationApprovalModeChangeStatus, ConversationDisposition, ConversationLifecyclePhase,
    ConversationList, ConversationMessageStatus, ConversationStartupFailureCode,
    ConversationTranscriptState, ConversationView,
};
use nessa_types::agents::AgentId;
use std::time::Duration;

#[test]
fn a_retained_transcript_advance_wakes_only_its_conversation() {
    let (service, ..) = mode_fixture();
    let retained = id();
    let other = ConversationId::new("00000000-0000-4000-8000-000000000002").unwrap();
    assert_ne!(retained, other);
    let retained_changes = service.live_changes(&retained);
    let other_changes = service.live_changes(&other);

    service.retained_transcript_publisher()(&retained);

    assert!(retained_changes.has_changed().unwrap());
    assert!(!other_changes.has_changed().unwrap());
}

#[tokio::test]
async fn an_idle_mode_change_commits_once_and_an_uncertain_change_recovers_prior_mode() {
    let (service, provider, records, audit, _) = mode_fixture();
    let conversation_id = id();
    service
        .create(
            conversation_id.clone(),
            caller("panel", "create-mode-chat"),
            super::RequestedConversation::default(),
        )
        .await
        .unwrap();
    assert_eq!(
        service
            .set_approval_mode(
                conversation_id.clone(),
                caller("panel", "mode-auto"),
                ConversationApprovalMode::Auto
            )
            .await
            .unwrap(),
        ConversationApprovalMode::Auto
    );
    assert_eq!(
        records
            .load(&conversation_id)
            .await
            .unwrap()
            .unwrap()
            .approval_mode(),
        ConversationApprovalMode::Auto
    );
    assert_eq!(
        provider.mode_updates.lock().unwrap().as_slice(),
        &[ProviderApprovalMode::Auto]
    );
    service
        .set_approval_mode(
            conversation_id.clone(),
            caller("panel", "mode-auto"),
            ConversationApprovalMode::Auto,
        )
        .await
        .unwrap();
    assert_eq!(provider.mode_updates.lock().unwrap().len(), 1);
    service
        .set_approval_mode(
            conversation_id.clone(),
            caller("panel", "same-auto-new-request"),
            ConversationApprovalMode::Auto,
        )
        .await
        .unwrap();
    assert_eq!(provider.mode_updates.lock().unwrap().len(), 1);
    assert!(matches!(
           service
               .set_approval_mode(
                   conversation_id.clone(),
                   caller("panel", "mode-auto"),
                   ConversationApprovalMode::Full,
               )
               .await,
           Err(ConversationError::AfterItBegan(cause))
    if matches!(*cause, ConversationError::RequestConflict)
       ));
    assert_eq!(provider.mode_updates.lock().unwrap().len(), 1);
    *provider.mode_failure.lock().unwrap() = Some(AgentError::Protocol("lost mode reply".into()));
    assert!(matches!(
        service
            .set_approval_mode(
                conversation_id.clone(),
                caller("panel", "mode-full"),
                ConversationApprovalMode::Full
            )
            .await,
        Err(ConversationError::ApprovalModeUncertain)
    ));
    assert_eq!(
        records
            .load(&conversation_id)
            .await
            .unwrap()
            .unwrap()
            .approval_mode(),
        ConversationApprovalMode::Auto
    );
    assert!(records
        .pending_mode_change(&conversation_id)
        .await
        .unwrap()
        .is_none());
    assert_eq!(
        provider.mode_updates.lock().unwrap().as_slice(),
        &[ProviderApprovalMode::Auto, ProviderApprovalMode::Full]
    );
    service
        .submit(
            conversation_id.clone(),
            caller("panel", "mode-turn"),
            "mode-turn".into(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: "After recovery".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    let admitted = audit
        .records
        .lock()
        .unwrap()
        .iter()
        .find_map(|record| match record {
            nessa_agent_ports::agent_execution::executions::ExecutionAuditRecord::QueueAdmitted(
                record,
            ) if record.execution_id().as_str() == "mode-turn" => Some(record.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!(admitted.approval_mode(), Some(ProviderApprovalMode::Auto));
    assert!(admitted
        .admission_generation()
        .is_some_and(|generation| generation.contains(':')));
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn lost_mode_intent_acknowledgement_never_dispatches_a_provider_change() {
    let (service, provider, records, _, _) = mode_fixture();
    let conversation_id = id();
    service
        .create(
            conversation_id.clone(),
            caller("panel", "create-mode-chat"),
            super::RequestedConversation::default(),
        )
        .await
        .unwrap();
    records.lose_mode_intent_ack.store(true, Ordering::SeqCst);
    assert!(matches!(
        service
            .set_approval_mode(
                conversation_id.clone(),
                caller("panel", "lost-intent"),
                ConversationApprovalMode::Auto,
            )
            .await,
        Err(ConversationError::ApprovalModeUncertain)
    ));
    assert!(provider.mode_updates.lock().unwrap().is_empty());
    assert_eq!(
        records
            .pending_mode_change(&conversation_id)
            .await
            .unwrap()
            .unwrap()
            .request_id,
        "lost-intent"
    );
    assert!(matches!(
        service
            .set_approval_mode(
                conversation_id.clone(),
                caller("panel", "lost-intent"),
                ConversationApprovalMode::Auto,
            )
            .await,
        Err(ConversationError::ApprovalModeUncertain)
    ));
    assert!(provider.mode_updates.lock().unwrap().is_empty());
    let view = service
        .read(
            conversation_id.clone(),
            caller("panel", "recover-lost-intent"),
        )
        .await
        .unwrap();
    assert_eq!(
        view.selection.unwrap().approval_mode,
        ConversationApprovalMode::Ask
    );
    assert!(records
        .pending_mode_change(&conversation_id)
        .await
        .unwrap()
        .is_none());
    assert!(provider.mode_updates.lock().unwrap().is_empty());
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn another_owner_cannot_trigger_pending_mode_recovery_by_reading() {
    let (service, provider, records, _, _) = mode_fixture();
    let conversation_id = id();
    service
        .create(
            conversation_id.clone(),
            caller("panel", "create-mode-chat"),
            super::RequestedConversation::default(),
        )
        .await
        .unwrap();
    records.lose_mode_intent_ack.store(true, Ordering::SeqCst);
    let _ = service
        .set_approval_mode(
            conversation_id.clone(),
            caller("panel", "lost-intent"),
            ConversationApprovalMode::Auto,
        )
        .await;
    let mut stranger = caller("panel", "stranger-read");
    stranger.principal_id = PrincipalId::new("stranger").unwrap();
    assert!(matches!(
        service.read(conversation_id.clone(), stranger).await,
        Err(ConversationError::NotFound)
    ));
    assert!(records
        .pending_mode_change(&conversation_id)
        .await
        .unwrap()
        .is_some());
    assert!(provider.mode_updates.lock().unwrap().is_empty());
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn audit_failure_after_live_application_recovers_the_attributed_sdk_choice() {
    let (service, provider, records, _, mode_audit) = mode_fixture();
    let conversation_id = id();
    service
        .create(
            conversation_id.clone(),
            caller("panel", "create-mode-chat"),
            super::RequestedConversation::default(),
        )
        .await
        .unwrap();
    mode_audit
        .fail_application_once
        .store(true, Ordering::SeqCst);
    assert!(matches!(
        service
            .set_approval_mode(
                conversation_id.clone(),
                caller("panel", "mode-auto"),
                ConversationApprovalMode::Auto,
            )
            .await,
        Err(ConversationError::Audit)
    ));
    assert_eq!(
        records
            .load(&conversation_id)
            .await
            .unwrap()
            .unwrap()
            .approval_mode(),
        ConversationApprovalMode::Auto
    );
    assert!(records
        .pending_mode_change(&conversation_id)
        .await
        .unwrap()
        .is_none());
    assert_eq!(
        provider.mode_updates.lock().unwrap().as_slice(),
        &[ProviderApprovalMode::Auto]
    );
    assert!(mode_audit
        .records
        .lock()
        .unwrap()
        .iter()
        .any(|(_, phase)| { *phase == super::ConversationModeAuditPhase::RecoveryApplied }));
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_pending_recovery_view_keeps_the_committed_mode_separate_from_the_request() {
    let (service, _, records, _, mode_audit) = mode_fixture();
    let conversation_id = id();
    service
        .create(
            conversation_id.clone(),
            caller("panel", "create-mode-chat"),
            super::RequestedConversation::default(),
        )
        .await
        .unwrap();
    let before = service
        .read(conversation_id.clone(), caller("panel", "before-mode"))
        .await
        .unwrap();
    mode_audit
        .fail_application_once
        .store(true, Ordering::SeqCst);
    mode_audit.refuse_recovery.store(true, Ordering::SeqCst);
    assert!(matches!(
        service
            .set_approval_mode(
                conversation_id.clone(),
                caller("panel", "mode-auto"),
                ConversationApprovalMode::Auto,
            )
            .await,
        Err(ConversationError::Audit)
    ));
    let pending = service
        .read(conversation_id.clone(), caller("panel", "pending-mode"))
        .await
        .unwrap();
    assert_ne!(pending.revision, before.revision);
    assert_eq!(
        pending.selection.as_ref().unwrap().approval_mode,
        ConversationApprovalMode::Ask
    );
    assert!(!pending.capabilities.queue);
    let status = pending.approval_mode_change.unwrap();
    assert_eq!(status.request_id, "mode-auto");
    assert_eq!(status.requested_mode, "auto");
    assert!(matches!(
        status.status,
        ConversationApprovalModeChangeStatus::RecoveryRequired
    ));
    assert!(records
        .pending_mode_change(&conversation_id)
        .await
        .unwrap()
        .is_some());
    assert!(matches!(
        service
            .set_approval_mode(
                conversation_id.clone(),
                caller("panel", "second-during-recovery"),
                ConversationApprovalMode::Full,
            )
            .await,
        Err(ConversationError::ApprovalModeUncertain)
    ));
    mode_audit.refuse_recovery.store(false, Ordering::SeqCst);
    let recovered = service
        .read(conversation_id.clone(), caller("panel", "recovered-mode"))
        .await
        .unwrap();
    assert!(recovered.approval_mode_change.is_none());
    assert_eq!(
        recovered.selection.unwrap().approval_mode,
        ConversationApprovalMode::Auto
    );
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn failed_session_retirement_keeps_mode_recovery_pending_without_a_second_open() {
    let (service, provider, records, _, _) = mode_fixture();
    let conversation_id = id();
    service
        .create(
            conversation_id.clone(),
            caller("panel", "create-mode-chat"),
            super::RequestedConversation::default(),
        )
        .await
        .unwrap();
    *provider.mode_failure.lock().unwrap() = Some(AgentError::Protocol("lost mode reply".into()));
    *provider.close_failure.lock().unwrap() = Some(AgentError::CleanupUncertain);
    assert!(matches!(
        service
            .set_approval_mode(
                conversation_id.clone(),
                caller("panel", "uncertain-mode"),
                ConversationApprovalMode::Auto,
            )
            .await,
        Err(ConversationError::ApprovalModeUncertain)
    ));
    assert!(matches!(
        service
            .read(conversation_id.clone(), caller("panel", "read-pending"))
            .await,
        Err(ConversationError::Closed)
    ));
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), 1);
    assert!(records
        .pending_mode_change(&conversation_id)
        .await
        .unwrap()
        .is_some());
    *provider.close_failure.lock().unwrap() = None;
    let recovered = service
        .read(conversation_id.clone(), caller("panel", "read-recovered"))
        .await
        .unwrap();
    assert!(recovered.approval_mode_change.is_none());
    assert_eq!(
        recovered.selection.unwrap().approval_mode,
        ConversationApprovalMode::Ask
    );
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), 2);
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn failed_context_restoration_keeps_mode_recovery_pending_until_retry() {
    let (service, provider, records, _, _) = mode_fixture();
    let conversation_id = id();
    service
        .create(
            conversation_id.clone(),
            caller("panel", "create-mode-chat"),
            super::RequestedConversation::default(),
        )
        .await
        .unwrap();
    *provider.mode_failure.lock().unwrap() = Some(AgentError::Protocol("lost mode reply".into()));
    *provider.open_failure.lock().unwrap() = Some(AgentError::Protocol("restore failed".into()));
    assert!(matches!(
        service
            .set_approval_mode(
                conversation_id.clone(),
                caller("panel", "uncertain-mode"),
                ConversationApprovalMode::Auto,
            )
            .await,
        Err(ConversationError::ApprovalModeUncertain)
    ));
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), 2);
    assert!(records
        .pending_mode_change(&conversation_id)
        .await
        .unwrap()
        .is_some());
    let recovered = service
        .read(conversation_id.clone(), caller("panel", "retry-recovery"))
        .await
        .unwrap();
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), 3);
    assert!(recovered.approval_mode_change.is_none());
    assert_eq!(
        recovered.selection.unwrap().approval_mode,
        ConversationApprovalMode::Ask
    );
    assert!(records
        .pending_mode_change(&conversation_id)
        .await
        .unwrap()
        .is_none());
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_lost_commit_acknowledgement_uses_the_durable_terminal_result() {
    let (service, provider, records, _, _) = mode_fixture();
    let conversation_id = id();
    service
        .create(
            conversation_id.clone(),
            caller("panel", "create-mode-chat"),
            super::RequestedConversation::default(),
        )
        .await
        .unwrap();
    records.lose_mode_commit_ack.store(true, Ordering::SeqCst);
    assert_eq!(
        service
            .set_approval_mode(
                conversation_id.clone(),
                caller("panel", "mode-auto"),
                ConversationApprovalMode::Auto,
            )
            .await
            .unwrap(),
        ConversationApprovalMode::Auto
    );
    assert_eq!(
        records
            .load(&conversation_id)
            .await
            .unwrap()
            .unwrap()
            .approval_mode(),
        ConversationApprovalMode::Auto
    );
    assert_eq!(
        provider.mode_updates.lock().unwrap().as_slice(),
        &[ProviderApprovalMode::Auto]
    );
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn an_uncommitted_mode_change_recovers_the_attributed_native_choice() {
    let (service, provider, records, _, _) = mode_fixture();
    let conversation_id = id();
    service
        .create(
            conversation_id.clone(),
            caller("panel", "create-mode-chat"),
            super::RequestedConversation::default(),
        )
        .await
        .unwrap();
    records
        .refuse_mode_commit_once
        .store(true, Ordering::SeqCst);
    assert!(matches!(
        service
            .set_approval_mode(
                conversation_id.clone(),
                caller("panel", "mode-auto"),
                ConversationApprovalMode::Auto,
            )
            .await,
        Err(ConversationError::ApprovalModeUncertain)
    ));
    assert_eq!(
        records
            .load(&conversation_id)
            .await
            .unwrap()
            .unwrap()
            .approval_mode(),
        ConversationApprovalMode::Auto
    );
    assert!(records
        .pending_mode_change(&conversation_id)
        .await
        .unwrap()
        .is_none());
    assert_eq!(
        provider.mode_updates.lock().unwrap().as_slice(),
        &[ProviderApprovalMode::Auto]
    );
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_turn_waits_for_an_admitted_mode_change_and_uses_its_committed_mode() {
    let (service, provider, _, audit, _) = mode_fixture();
    let conversation_id = id();
    service
        .create(
            conversation_id.clone(),
            caller("panel", "create-mode-chat"),
            super::RequestedConversation::default(),
        )
        .await
        .unwrap();
    let (release, gate) = oneshot::channel();
    *provider.mode_gate.lock().unwrap() = Some(gate);
    let changing = tokio::spawn({
        let service = service.clone();
        let id = conversation_id.clone();
        async move {
            service
                .set_approval_mode(
                    id,
                    caller("panel", "mode-auto"),
                    ConversationApprovalMode::Auto,
                )
                .await
        }
    });
    provider.mode_started.notified().await;
    let sending = tokio::spawn({
        let service = service.clone();
        let id = conversation_id.clone();
        async move {
            service
                .submit(
                    id,
                    caller("panel", "turn-after-mode"),
                    "turn-after-mode".into(),
                    SubmittedMessage {
                        uploads: Vec::new(),
                        text: "After mode change".into(),
                        ..SubmittedMessage::default()
                    },
                    SubmissionMode::Queue,
                )
                .await
        }
    });
    tokio::task::yield_now().await;
    assert!(provider.executions.lock().unwrap().is_empty());
    release.send(()).unwrap();
    assert_eq!(
        changing.await.unwrap().unwrap(),
        ConversationApprovalMode::Auto
    );
    sending.await.unwrap().unwrap();
    completed(&service, &conversation_id, 1).await;
    let admitted = audit
        .records
        .lock()
        .unwrap()
        .iter()
        .find_map(|record| match record {
            nessa_agent_ports::agent_execution::executions::ExecutionAuditRecord::QueueAdmitted(
                record,
            ) if record.execution_id().as_str() == "turn-after-mode" => Some(record.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!(admitted.approval_mode(), Some(ProviderApprovalMode::Auto));
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn caller_loss_does_not_cancel_a_mode_change_or_let_close_pass_its_commit() {
    let (service, provider, records, _, mode_audit) = mode_fixture();
    let conversation_id = id();
    service
        .create(
            conversation_id.clone(),
            caller("panel", "create-mode-chat"),
            super::RequestedConversation::default(),
        )
        .await
        .unwrap();
    let (release, gate) = oneshot::channel();
    *provider.mode_gate.lock().unwrap() = Some(gate);
    let changing = tokio::spawn({
        let service = service.clone();
        let id = conversation_id.clone();
        async move {
            service
                .set_approval_mode(
                    id,
                    caller("panel", "disconnected-mode"),
                    ConversationApprovalMode::Auto,
                )
                .await
        }
    });
    provider.mode_started.notified().await;
    changing.abort();
    let closing = tokio::spawn({
        let service = service.clone();
        let id = conversation_id.clone();
        async move { service.close(id, caller("panel", "close-after-mode")).await }
    });
    tokio::task::yield_now().await;
    assert!(!closing.is_finished());
    release.send(()).unwrap();
    closing.await.unwrap().unwrap();
    assert_eq!(
        records
            .load(&conversation_id)
            .await
            .unwrap()
            .unwrap()
            .approval_mode(),
        ConversationApprovalMode::Auto
    );
    assert_eq!(
        provider.mode_updates.lock().unwrap().as_slice(),
        &[ProviderApprovalMode::Auto]
    );
    assert!(mode_audit
        .records
        .lock()
        .unwrap()
        .iter()
        .any(|(request, phase)| {
            request.request_id == "disconnected-mode"
                && *phase == super::ConversationModeAuditPhase::Application
        }));
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_mode_change_during_an_owner_turn_is_applied_and_audited_without_retirement() {
    let (service, provider, _, _, mode_audit) = mode_fixture();
    let conversation_id = id();
    service
        .create(
            conversation_id.clone(),
            caller("panel", "create-mode-chat"),
            super::RequestedConversation::default(),
        )
        .await
        .unwrap();
    let (release, gate) = oneshot::channel();
    *provider.execution_gate.lock().unwrap() = Some(gate);
    service
        .submit(
            conversation_id.clone(),
            caller("panel", "running-turn"),
            "running-turn".into(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: "Keep running".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    provider.execution_started.notified().await;
    assert!(matches!(
        service
            .set_approval_mode(
                conversation_id.clone(),
                caller("panel", "mode-auto"),
                ConversationApprovalMode::Auto,
            )
            .await,
        Ok(ConversationApprovalMode::Auto)
    ));
    assert_eq!(
        provider.mode_updates.lock().unwrap().as_slice(),
        &[ProviderApprovalMode::Auto]
    );
    assert_eq!(provider.close_calls.load(Ordering::SeqCst), 0);
    assert_eq!(provider.cancel_calls.load(Ordering::SeqCst), 0);
    assert!(mode_audit
        .records
        .lock()
        .unwrap()
        .iter()
        .any(|(request, phase)| {
            request.request_id == "mode-auto"
                && *phase == super::ConversationModeAuditPhase::Application
        }));
    release.send(()).unwrap();
    completed(&service, &conversation_id, 1).await;
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_pending_permission_keeps_its_identity_when_a_preset_changes() {
    let (service, provider, _, _, mode_audit) = mode_fixture();
    provider.request_permission.store(1, Ordering::SeqCst);
    let (release, gate) = oneshot::channel();
    *provider.permission_gate.lock().unwrap() = Some(gate);
    let conversation_id = id();
    service
        .create(
            conversation_id.clone(),
            caller("panel", "create-mode-chat"),
            super::RequestedConversation::default(),
        )
        .await
        .unwrap();
    service
        .submit(
            conversation_id.clone(),
            caller("panel", "permission-turn"),
            "permission-turn".into(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: "Review this edit".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(2), async {
        loop {
            if !service
                .read(conversation_id.clone(), caller("panel", "read-permission"))
                .await
                .unwrap()
                .permissions
                .is_empty()
            {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert!(matches!(
        service
            .set_approval_mode(
                conversation_id.clone(),
                caller("panel", "change-during-permission"),
                ConversationApprovalMode::Auto,
            )
            .await,
        Ok(ConversationApprovalMode::Auto)
    ));
    assert_eq!(
        provider.mode_updates.lock().unwrap().as_slice(),
        &[ProviderApprovalMode::Auto]
    );
    assert_eq!(
        service
            .read(conversation_id.clone(), caller("panel", "read-after-mode"))
            .await
            .unwrap()
            .permissions
            .len(),
        1
    );
    assert!(provider.permission_answers.lock().unwrap().is_empty());
    assert_eq!(provider.close_calls.load(Ordering::SeqCst), 0);
    assert!(mode_audit
        .records
        .lock()
        .unwrap()
        .iter()
        .any(|(request, phase)| {
            request.request_id == "change-during-permission"
                && *phase == super::ConversationModeAuditPhase::Application
        }));
    release.send(()).unwrap();
    completed(&service, &conversation_id, 1).await;
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_cold_open_recovers_an_unfinished_intent_from_the_committed_mode() {
    let (service, provider, records, _, _) = mode_fixture();
    *provider.mode_failure.lock().unwrap() = Some(AgentError::Unsupported(
        "fixed provider has no live mode mutation".into(),
    ));
    let conversation_id = id();
    records.records.lock().unwrap().insert(
        conversation_id.clone(),
        Conversation::new(
            conversation_id.clone(),
            Creation::new(
                nessa_auth::domain::Owner::person(
                    OrganizationId::new("org").unwrap(),
                    PrincipalId::new("person").unwrap(),
                ),
                PrincipalId::new("person").unwrap(),
                "panel".into(),
                "create-mode-chat".into(),
                1_700_000_000_123,
            )
            .unwrap(),
            AgentId::CLAUDE,
            ConversationModelId::new("test").unwrap(),
            ConversationApprovalMode::Ask,
        ),
    );
    records
        .begin_mode_change(super::ConversationModeRequest {
            conversation_id: conversation_id.clone(),
            organization_id: OrganizationId::new("org").unwrap(),
            request_id: "unfinished-mode".into(),
            initiator_principal_id: PrincipalId::new("person").unwrap(),
            initiator_surface_id: "panel".into(),
            prior: ConversationApprovalMode::Ask,
            requested: ConversationApprovalMode::Auto,
            state: super::ConversationModeRequestState::Pending,
            application: None,
            requested_at_ms: 1_700_000_000_124,
        })
        .await
        .unwrap();
    records
        .observe_mode_application(
            &conversation_id,
            "unfinished-mode",
            super::ConversationModeApplication::Uncertain,
        )
        .await
        .unwrap();
    let (pending, _) = service
        .read_at(
            conversation_id.clone(),
            caller("panel", "cold-follow"),
            super::ReadOpening::LiveOnly,
        )
        .await
        .unwrap();
    assert_eq!(
        pending.selection.unwrap().approval_mode,
        ConversationApprovalMode::Ask
    );
    assert!(pending.approval_mode_change.is_some());
    assert!(!pending.capabilities.queue && !pending.capabilities.permissions);
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), 0);
    let view = service
        .read(conversation_id.clone(), caller("panel", "cold-read"))
        .await
        .unwrap();
    assert_eq!(
        view.selection.unwrap().approval_mode,
        ConversationApprovalMode::Ask
    );
    assert!(records
        .pending_mode_change(&conversation_id)
        .await
        .unwrap()
        .is_none());
    assert!(provider.mode_updates.lock().unwrap().is_empty());
    assert!(provider.mode_failure.lock().unwrap().is_some());
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_deferred_mode_is_committed_but_a_wrong_cold_profile_cannot_admit_a_turn() {
    let (service, provider, records, _, _) = mode_fixture();
    let conversation_id = id();
    service
        .create(
            conversation_id.clone(),
            caller("panel", "create-mode-chat"),
            super::RequestedConversation::default(),
        )
        .await
        .unwrap();
    service
        .close(
            conversation_id.clone(),
            caller("panel", "close-before-mode"),
        )
        .await
        .unwrap();
    assert_eq!(
        service
            .set_approval_mode(
                conversation_id.clone(),
                caller("panel", "mode-auto"),
                ConversationApprovalMode::Auto,
            )
            .await
            .unwrap(),
        ConversationApprovalMode::Auto
    );
    assert!(provider.mode_updates.lock().unwrap().is_empty());
    assert_eq!(
        records
            .load(&conversation_id)
            .await
            .unwrap()
            .unwrap()
            .approval_mode(),
        ConversationApprovalMode::Auto
    );
    assert_eq!(
        service
            .set_approval_mode(
                conversation_id.clone(),
                caller("panel", "same-cold-mode"),
                ConversationApprovalMode::Auto,
            )
            .await
            .unwrap(),
        ConversationApprovalMode::Auto
    );
    assert!(provider.mode_updates.lock().unwrap().is_empty());
    provider.force_ask_mode.store(true, Ordering::SeqCst);
    service
        .read(
            conversation_id.clone(),
            caller("panel", "open-wrong-profile"),
        )
        .await
        .unwrap();
    assert!(matches!(
        service
            .set_approval_mode(
                conversation_id.clone(),
                caller("panel", "same-deferred-mode"),
                ConversationApprovalMode::Auto,
            )
            .await,
        Err(ConversationError::ApprovalModeNotApplied)
    ));
    assert!(matches!(
        service
            .submit(
                conversation_id.clone(),
                caller("panel", "deferred-turn"),
                "deferred-turn".into(),
                SubmittedMessage {
                    uploads: Vec::new(),
                    text: "Should not run under Ask".into(),
                    ..SubmittedMessage::default()
                },
                SubmissionMode::Queue,
            )
            .await,
        Err(ConversationError::ApprovalModeNotApplied)
    ));
    assert!(provider.executions.lock().unwrap().is_empty());
    service.shutdown().await.unwrap();
}
use nessa_agent_domain::{
    agent_execution::sessions::{ExecutionSessionId, ProviderContext, SessionId},
    effective_capabilities::value_objects::EffectiveCapabilities,
};
use nessa_agent_ports::agent_execution::{
    agents::{AgentError, AgentExit, AgentStartupContext, AgentStartupPhase, AgentStartupStep},
    permissions::PermissionSelectionState,
    providers::{
        AgentProvider, CleanupFuture, CleanupReport, ProviderCleanup, ProviderIdentity,
        ProviderOpenError, ProviderOpenFuture, ProviderOpenRequest,
    },
    sessions::{
        CommittedCompleteness, CommittedFreshness, CommittedSession, CommittedStatus,
        SessionChange, SessionSaveUnit, SessionSnapshot, SessionStorage, SessionStorageLease,
        StorageError, StorageFuture,
    },
};
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_session_store::InMemoryStorage;
use std::{
    collections::HashMap,
    future::Future,
    pin::Pin,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Mutex,
    },
};
use tokio::sync::{oneshot, watch, Notify};

fn id() -> ConversationId {
    ConversationId::new(&uuid::Uuid::new_v4().to_string()).unwrap()
}
fn caller(surface: &str, action: &str) -> ConversationCaller {
    ConversationCaller {
        organization_id: OrganizationId::new("org").unwrap(),
        principal_id: PrincipalId::new("person").unwrap(),
        surface_id: surface.into(),
        action_id: action.into(),
        person: None,
    }
}

#[test]
fn a_failed_start_is_shown_by_its_kind() {
    use nessa_agent_engine::handles::{EvidenceFault, ProviderFault, StartFault};
    use nessa_session_view::view::ConversationStartupFailureCode as Code;
    let exited =
        |code, signal| StartFault::Provider(ProviderFault::Exited(AgentExit { code, signal }));
    for (fault, held, code, expected) in [
        (
            StartFault::Unrecorded(EvidenceFault::Audit),
            false,
            Code::Audit,
            "Required attachment audit was not acknowledged.",
        ),
        (
            StartFault::Provider(ProviderFault::Silent),
            false,
            Code::Provider,
            "The agent provider could not attach.",
        ),
        (
            StartFault::Interrupted,
            false,
            Code::Provider,
            "The agent provider could not attach.",
        ),
        (
            StartFault::Store(StorageError::Busy),
            false,
            Code::Storage,
            "Attachment state could not be saved.",
        ),
        (
            StartFault::Provider(ProviderFault::BrokeProtocol("torn".into())),
            true,
            Code::Provider,
            "The agent provider could not attach.",
        ),
        (
            StartFault::Interrupted,
            true,
            Code::Cleanup,
            "Attachment cleanup could not be confirmed.",
        ),
        (
            StartFault::NotOffered,
            false,
            Code::AgentUnavailable,
            "This gateway does not offer the conversation's agent right now.",
        ),
        (
            StartFault::ContextNotRestored { said: None },
            false,
            Code::ContextNotRestored,
            "The agent could not reopen this chat's saved session.",
        ),
        (
            exited(Some(3), None),
            false,
            Code::AgentExited,
            "Agent stopped at start (exit code 3)",
        ),
        (
            exited(None, Some(9)),
            false,
            Code::AgentExited,
            "Agent stopped at start (signal 9)",
        ),
        (
            exited(None, None),
            false,
            Code::AgentExited,
            "Agent stopped at start",
        ),
    ] {
        let shown = startup_failure(&fault, held);
        assert_eq!((shown.code, shown.message.as_str()), (code, expected));
        assert_eq!(shown.exit.is_some(), code == Code::AgentExited);
    }
}
async fn completed(service: &ConversationService, id: &ConversationId, count: usize) {
    tokio::time::timeout(std::time::Duration::from_secs(3), async {
        loop {
            let view = service
                .read(id.clone(), caller("panel", "read"))
                .await
                .unwrap();
            if view
                .messages
                .iter()
                .filter(|m| m.status == ConversationMessageStatus::Completed)
                .count()
                == count
            {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
}
async fn lifecycle(
    service: &ConversationService,
    id: &ConversationId,
    phase: ConversationLifecyclePhase,
) -> ConversationView {
    tokio::time::timeout(std::time::Duration::from_secs(3), async {
        loop {
            let view = service
                .read(id.clone(), caller("panel", "read-lifecycle"))
                .await
                .unwrap();
            if view.lifecycle.phase == phase {
                return view;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("conversation reaches expected lifecycle phase")
}
async fn opened(provider: &ProviderFactory, count: usize) {
    tokio::time::timeout(std::time::Duration::from_secs(3), async {
        while provider.open_calls.load(Ordering::SeqCst) < count {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("provider reaches expected open count");
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), count);
}

struct RecordingCreationAudit {
    records: Mutex<Vec<ConversationCreationAuditRecord>>,
    reject: bool,
    started: Notify,
    gate: Mutex<Option<oneshot::Receiver<()>>>,
}
impl ConversationCreationAudit for RecordingCreationAudit {
    fn record(&self, record: ConversationCreationAuditRecord) -> ConversationFuture<'_, ()> {
        let gate = self.gate.lock().unwrap().take();
        self.records.lock().unwrap().push(record);
        self.started.notify_one();
        Box::pin(async move {
            if let Some(gate) = gate {
                let _ = gate.await;
            }
            if self.reject {
                Err(ConversationError::Audit)
            } else {
                Ok(())
            }
        })
    }
}

struct RecoveringCreationAudit {
    fail_first: AtomicBool,
    accepted: Mutex<Vec<ConversationCreationAuditRecord>>,
}
impl ConversationCreationAudit for RecoveringCreationAudit {
    fn record(&self, record: ConversationCreationAuditRecord) -> ConversationFuture<'_, ()> {
        Box::pin(async move {
            if self.fail_first.swap(false, Ordering::SeqCst) {
                return Err(ConversationError::Audit);
            }
            let mut accepted = self.accepted.lock().unwrap();
            if let Some(existing) = accepted
                .iter()
                .find(|existing| existing.conversation_id == record.conversation_id)
            {
                if existing.before == ConversationOwnershipState::Absent
                    && record.before == ConversationOwnershipState::Absent
                    && existing.owner == record.owner
                    && existing.cause == record.cause
                    && existing.initiator_principal_id == record.initiator_principal_id
                    && existing.initiator_surface_id == record.initiator_surface_id
                    && existing.correlation_id == record.correlation_id
                    && existing.requested_at_ms == record.requested_at_ms
                {
                    return Ok(());
                }
            }
            accepted.push(record);
            Ok(())
        })
    }
}

#[tokio::test]
async fn creation_audit_is_complete_and_failure_prevents_success_and_provider_open() {
    let (_, provider, repository, storage) = fixture(ConversationLimits::default());
    let audit = Arc::new(RecordingCreationAudit {
        records: Mutex::new(Vec::new()),
        reject: true,
        started: Notify::new(),
        gate: Mutex::new(None),
    });
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(Arc::new(Provider::new(provider.clone()))),
            storage,
            metadata: repository.clone(),
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: audit.clone(),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
    )
    .unwrap();
    let id = id();
    assert!(matches!(
        service
            .create(
                id.clone(),
                caller("panel", "create-1"),
                crate::application::RequestedConversation::default()
            )
            .await,
        Err(ConversationError::Audit)
    ));
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), 0);
    assert!(repository.records.lock().unwrap().contains_key(&id));
    let records = audit.records.lock().unwrap();
    assert_eq!(records.len(), 1);
    let record = &records[0];
    assert_eq!(record.conversation_id, id);
    assert_eq!(record.owner.organization().as_str(), "org");
    assert_eq!(record.owner.subject().id(), "person");
    assert_eq!(
        (record.before, record.after),
        (
            ConversationOwnershipState::Absent,
            ConversationOwnershipState::Owned
        )
    );
    assert_eq!(
        record.cause,
        super::ConversationCreationCause::CallerRequested
    );
    assert_eq!(record.initiator_principal_id.as_str(), "person");
    assert_eq!(record.initiator_surface_id, "panel");
    assert_eq!(record.correlation_id, "create-1");
    assert_eq!(record.requested_at_ms, 1_700_000_000_123);
    assert_eq!(record.observed_at_ms, 1_700_000_000_123);
}

#[tokio::test]
async fn failed_creation_audit_is_recovered_once_from_stored_creator_evidence() {
    let (_, provider, repository, storage) = fixture(ConversationLimits::default());
    let audit = Arc::new(RecoveringCreationAudit {
        fail_first: AtomicBool::new(true),
        accepted: Mutex::new(Vec::new()),
    });
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(Arc::new(Provider::new(provider.clone()))),
            storage,
            metadata: repository.clone(),
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: audit.clone(),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
    )
    .unwrap();
    let id = id();

    assert!(matches!(
        service
            .create(
                id.clone(),
                caller("panel", "create-original"),
                crate::application::RequestedConversation::default()
            )
            .await,
        Err(ConversationError::Audit)
    ));
    assert!(repository.records.lock().unwrap().contains_key(&id));
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), 0);

    service
        .create(
            id,
            caller("phone", "create-retry"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();

    opened(&provider, 1).await;
    let accepted = audit.accepted.lock().unwrap();
    assert_eq!(accepted.len(), 2);
    let initial = accepted
        .iter()
        .filter(|record| record.before == ConversationOwnershipState::Absent)
        .collect::<Vec<_>>();
    assert_eq!(initial.len(), 1);
    assert_eq!(initial[0].after, ConversationOwnershipState::Owned);
    assert_eq!(
        initial[0].cause,
        super::ConversationCreationCause::CallerRequested
    );
    assert_eq!(initial[0].correlation_id, "create-original");
    assert_eq!(initial[0].initiator_surface_id, "panel");
    let reopen = accepted
        .iter()
        .find(|record| record.before == ConversationOwnershipState::Owned)
        .unwrap();
    assert_eq!(
        reopen.cause,
        super::ConversationCreationCause::IdempotentReopen
    );
    assert_eq!(reopen.correlation_id, "create-retry");
    assert_eq!(reopen.initiator_surface_id, "phone");
}

struct GatedCreationAudit {
    reject: AtomicBool,
    reject_reopen: AtomicBool,
    attempts: AtomicUsize,
    records: Mutex<Vec<ConversationCreationAuditRecord>>,
}
impl ConversationCreationAudit for GatedCreationAudit {
    fn record(&self, record: ConversationCreationAuditRecord) -> ConversationFuture<'_, ()> {
        Box::pin(async move {
            self.attempts.fetch_add(1, Ordering::SeqCst);
            let reopen = record.cause == super::ConversationCreationCause::IdempotentReopen;
            if self.reject.load(Ordering::SeqCst)
                || (reopen && self.reject_reopen.load(Ordering::SeqCst))
            {
                return Err(ConversationError::Audit);
            }
            // Caller-requested creation records are idempotent by conversation
            // identity; keep one so repeats are visible as repeats.
            let mut records = self.records.lock().unwrap();
            if !records.iter().any(|existing| {
                existing.conversation_id == record.conversation_id
                    && existing.cause == record.cause
                    && existing.correlation_id == record.correlation_id
            }) {
                records.push(record);
            }
            Ok(())
        })
    }
}

#[tokio::test]
async fn read_and_send_cannot_open_a_provider_before_the_creation_audit_is_reconciled() {
    let (_, provider, repository, storage) = fixture(ConversationLimits::default());
    let audit = Arc::new(GatedCreationAudit {
        reject: AtomicBool::new(true),
        reject_reopen: AtomicBool::new(false),
        attempts: AtomicUsize::new(0),
        records: Mutex::new(Vec::new()),
    });
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(Arc::new(Provider::new(provider.clone()))),
            storage,
            metadata: repository.clone(),
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: audit.clone(),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
    )
    .unwrap();
    let id = id();
    assert!(matches!(
        service
            .create(
                id.clone(),
                caller("panel", "create-1"),
                crate::application::RequestedConversation::default()
            )
            .await,
        Err(ConversationError::Audit)
    ));
    assert!(repository.records.lock().unwrap().contains_key(&id));

    // Ownership is published, so both direct wire entry points resolve it. Neither
    // may open the provider while the mandatory creation audit is unacknowledged.
    assert!(matches!(
        service.read(id.clone(), caller("panel", "read-1")).await,
        Err(ConversationError::Audit)
    ));
    assert!(matches!(
        service
            .submit(
                id.clone(),
                caller("panel", "send-1"),
                "send-1".into(),
                SubmittedMessage {
                    person_words: Vec::new(),
                    returns_ask: false,
                    follow_up_of: None,
                    expected_ask_id: None,
                    expected_selection: None,
                    sent_from: None,
                    voice_grant_id: None,
                    uploads: Vec::new(),
                    text: "Hello".into(),
                    images: Vec::new(),
                    files: Vec::new(),
                    artifact: None,
                },
                SubmissionMode::Queue,
            )
            .await,
        Err(ConversationError::Audit)
    ));
    assert!(matches!(
        service
            .reorder(
                id.clone(),
                caller("panel", "reorder-1"),
                vec!["send-1".into()],
            )
            .await,
        Err(ConversationError::Audit)
    ));
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), 0);
    assert!(provider.executions.lock().unwrap().is_empty());
    // Each refused entry point attempted the gate; none of them accepted it.
    assert_eq!(audit.attempts.load(Ordering::SeqCst), 4);
    assert!(audit.records.lock().unwrap().is_empty());

    audit.reject.store(false, Ordering::SeqCst);
    service
        .read(id.clone(), caller("phone", "read-2"))
        .await
        .unwrap();
    opened(&provider, 1).await;
    service
        .submit(
            id.clone(),
            caller("phone", "send-2"),
            "send-2".into(),
            SubmittedMessage {
                person_words: Vec::new(),
                returns_ask: false,
                follow_up_of: None,
                expected_ask_id: None,
                expected_selection: None,
                sent_from: None,
                voice_grant_id: None,
                uploads: Vec::new(),
                text: "Hello".into(),
                images: Vec::new(),
                files: Vec::new(),
                artifact: None,
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    completed(&service, &id, 1).await;

    // Recovery audits the original creator's evidence exactly once, and a later
    // read does not repeat it against the already opened provider.
    let records = audit.records.lock().unwrap().clone();
    assert_eq!(records.len(), 1);
    assert_eq!(
        records[0].cause,
        super::ConversationCreationCause::CallerRequested
    );
    assert_eq!(records[0].correlation_id, "create-1");
    assert_eq!(records[0].initiator_surface_id, "panel");
    assert_eq!(records[0].before, ConversationOwnershipState::Absent);
    assert_eq!(records[0].after, ConversationOwnershipState::Owned);
    opened(&provider, 1).await;
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_failed_reopen_audit_refuses_before_the_conversation_becomes_usable() {
    let (_, provider, repository, storage) = fixture(ConversationLimits::default());
    let audit = Arc::new(GatedCreationAudit {
        reject: AtomicBool::new(false),
        reject_reopen: AtomicBool::new(false),
        attempts: AtomicUsize::new(0),
        records: Mutex::new(Vec::new()),
    });
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(Arc::new(Provider::new(provider.clone()))),
            storage,
            metadata: repository.clone(),
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: audit.clone(),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
    )
    .unwrap();
    let id = id();
    service
        .create(
            id.clone(),
            caller("panel", "create-1"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    opened(&provider, 1).await;
    service.shutdown().await.unwrap();

    // A fresh owner map, so the next create must open the provider again.
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(Arc::new(Provider::new(provider.clone()))),
            storage: Arc::new(InMemoryStorage::new()),
            metadata: repository,
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: audit.clone(),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
    )
    .unwrap();
    // The original creation stays acknowledged; only this caller's reopen
    // attribution is refused.
    audit.reject_reopen.store(true, Ordering::SeqCst);
    assert!(matches!(
        service
            .create(
                id.clone(),
                caller("phone", "create-2"),
                crate::application::RequestedConversation::default()
            )
            .await,
        Err(ConversationError::Audit)
    ));
    // The reopen is attributed before its effect, so a refused attribution
    // leaves no reopened conversation behind.
    opened(&provider, 1).await;

    audit.reject_reopen.store(false, Ordering::SeqCst);
    service
        .create(
            id,
            caller("phone", "create-3"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    opened(&provider, 2).await;
    let records = audit.records.lock().unwrap().clone();
    assert_eq!(
        records
            .iter()
            .map(|record| (record.cause, record.correlation_id.as_str()))
            .collect::<Vec<_>>(),
        vec![
            (
                super::ConversationCreationCause::CallerRequested,
                "create-1"
            ),
            (
                super::ConversationCreationCause::IdempotentReopen,
                "create-3"
            ),
        ]
    );
    drop(records);
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn caller_loss_does_not_cancel_creation_audit_or_owned_provider_open() {
    let (_, provider, repository, storage) = fixture(ConversationLimits::default());
    let (release, gate) = oneshot::channel();
    let audit = Arc::new(RecordingCreationAudit {
        records: Mutex::new(Vec::new()),
        reject: false,
        started: Notify::new(),
        gate: Mutex::new(Some(gate)),
    });
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(Arc::new(Provider::new(provider.clone()))),
            storage,
            metadata: repository,
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: audit.clone(),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
    )
    .unwrap();
    let id = id();
    let caller_task = tokio::spawn({
        let service = service.clone();
        let id = id.clone();
        async move {
            service
                .create(
                    id,
                    caller("panel", "caller-lost"),
                    crate::application::RequestedConversation::default(),
                )
                .await
        }
    });
    audit.started.notified().await;
    caller_task.abort();
    release.send(()).unwrap();
    tokio::time::timeout(
        std::time::Duration::from_secs(2),
        provider.opening.notified(),
    )
    .await
    .unwrap();
    assert_eq!(
        audit.records.lock().unwrap()[0].correlation_id,
        "caller-lost"
    );
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn malformed_controls_do_not_open_a_dormant_owned_provider() {
    let (service, provider, repository, _) = fixture(ConversationLimits::default());
    let id = id();
    repository.records.lock().unwrap().insert(
        id.clone(),
        Conversation::new(
            id.clone(),
            Creation::new(
                nessa_auth::domain::Owner::person(
                    OrganizationId::new("org").unwrap(),
                    PrincipalId::new("person").unwrap(),
                ),
                PrincipalId::new("person").unwrap(),
                "panel".into(),
                "create".into(),
                1_700_000_000_123,
            )
            .unwrap(),
            AgentId::CLAUDE,
            ConversationModelId::new("test").unwrap(),
            ConversationApprovalMode::Ask,
        ),
    );

    assert!(matches!(
        service
            .remove(id.clone(), caller("panel", "remove"), "".into())
            .await,
        Err(ConversationError::InvalidInput)
    ));
    assert!(matches!(
        service
            .answer(
                id.clone(),
                caller("panel", "answer"),
                "execution".into(),
                "permission".into(),
                "0".repeat(32),
                "".into(),
                PermissionCaller::Owner,
            )
            .await,
        Err(ConversationError::InvalidInput)
    ));
    assert!(matches!(
        service
            .cancel_permission(
                id.clone(),
                caller("panel", "cancel"),
                "execution".into(),
                "permission".into(),
                "0".repeat(32),
                "   ".into(),
            )
            .await,
        Err(ConversationError::InvalidInput)
    ));
    assert!(matches!(
        service.read(id, caller("panel", "\n")).await,
        Err(ConversationError::InvalidInput)
    ));
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn current_permission_authority_tracks_consumption_before_audit() {
    permission_consumption_case(false, PermissionSelectionState::Pending).await;
    permission_consumption_case(false, PermissionSelectionState::Consumed).await;
    permission_consumption_case(true, PermissionSelectionState::Consumed).await;
}
async fn permission_consumption_case(
    consume_before_gate: bool,
    selection: PermissionSelectionState,
) {
    let (service, provider, _, _) = fixture(ConversationLimits::default());
    provider.request_permission.store(1, Ordering::SeqCst);
    provider
        .consume_before_answer_gate
        .store(consume_before_gate, Ordering::SeqCst);
    let (finish, execution_gate) = oneshot::channel();
    *provider.permission_gate.lock().unwrap() = Some(execution_gate);
    let id = id();
    service
        .create(
            id.clone(),
            caller("panel", "create"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    service
        .submit(
            id.clone(),
            caller("panel", "send"),
            "review".into(),
            SubmittedMessage {
                person_words: Vec::new(),
                returns_ask: false,
                follow_up_of: None,
                expected_ask_id: None,
                expected_selection: None,
                sent_from: None,
                voice_grant_id: None,
                uploads: Vec::new(),
                text: "change file".into(),
                images: Vec::new(),
                files: Vec::new(),
                artifact: None,
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(2), async {
        loop {
            if !service
                .read(id.clone(), caller("panel", "read"))
                .await
                .unwrap()
                .permissions
                .is_empty()
            {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    {
        let mut foreign =
            ExecutionController::new(ExecutionSessionId::new("foreign-context").unwrap());
        foreign
            .begin_execution(ExecutionId::new("review").unwrap())
            .unwrap();
        let handle = foreign
            .permission_authority_source()
            .read()
            .unwrap()
            .unwrap();
        for replacement in [
            Ok(None),
            Ok(Some(handle)),
            Err(PermissionAuthorityError::Poisoned),
        ] {
            *provider.authority_override.lock().unwrap() = Some(replacement);
            let view = service
                .read(id.clone(), caller("panel", "custom-authority-refusal"))
                .await
                .unwrap();
            assert!(view.permissions.is_empty());
            assert_eq!(view.messages.len(), 1);
            assert_eq!(view.transcript_state, ConversationTranscriptState::Complete);
        }
        *provider.authority_override.lock().unwrap() = None;
        assert_eq!(
            service
                .read(id.clone(), caller("panel", "owner-restored"))
                .await
                .unwrap()
                .permissions
                .len(),
            1
        );
    }
    *provider.answer_failure.lock().unwrap() = Some((AgentError::AuditFailure, selection));
    let (release, gate) = oneshot::channel();
    *provider.answer_gate.lock().unwrap() = Some(gate);
    let review = key_of(&service, &id, "permission").await;
    let answer = tokio::spawn({
        let service = service.clone();
        let id = id.clone();
        async move {
            service
                .answer(
                    id,
                    caller("panel", "answer"),
                    "review".into(),
                    "permission".into(),
                    review,
                    "allow".into(),
                    PermissionCaller::Owner,
                )
                .await
        }
    });
    provider.answer_started.notified().await;
    assert_eq!(
        service
            .read(
                id.clone(),
                caller("panel", "at-domain-consumption-boundary")
            )
            .await
            .unwrap()
            .permissions
            .len(),
        usize::from(!consume_before_gate)
    );
    release.send(()).unwrap();
    match answer.await.unwrap() {
        Err(ConversationError::PermissionAnswer(ReviewError::Unrecorded { selection: actual })) => {
            assert_eq!(actual, selection)
        }
        other => panic!("unexpected answer result: {other:?}"),
    }
    assert_eq!(
        service
            .read(id.clone(), caller("panel", "fresh-read"))
            .await
            .unwrap()
            .permissions
            .len(),
        usize::from(selection == PermissionSelectionState::Pending)
    );
    finish.send(()).unwrap();
    service.shutdown().await.unwrap();
}
#[tokio::test]
async fn settled_permission_answers_wake_readers_and_expose_the_next_review() {
    for (succeeds, abandon) in [(true, false), (false, false), (false, true)] {
        let (service, provider, _, _) = fixture(ConversationLimits::default());
        provider.request_permission.store(2, Ordering::SeqCst);
        provider.answer_succeeds.store(succeeds, Ordering::SeqCst);
        *provider.answer_failure.lock().unwrap() =
            Some((AgentError::AuditFailure, PermissionSelectionState::Consumed));
        let (finish, gate) = oneshot::channel();
        *provider.permission_gate.lock().unwrap() = Some(gate);
        let id = id();
        service
            .create(
                id.clone(),
                caller("panel", "create"),
                RequestedConversation::default(),
            )
            .await
            .unwrap();
        service
            .submit(
                id.clone(),
                caller("panel", "send"),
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
            loop {
                if service
                    .read(id.clone(), caller("panel", "read"))
                    .await
                    .unwrap()
                    .permissions
                    .len()
                    == 2
                {
                    break;
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        let mut changes = service.live_changes(&id);
        let release = abandon.then(|| {
            provider
                .consume_before_answer_gate
                .store(true, Ordering::SeqCst);
            let (release, gate) = oneshot::channel();
            *provider.answer_gate.lock().unwrap() = Some(gate);
            release
        });
        let review = key_of(&service, &id, "permission").await;
        let answer = tokio::spawn({
            let service = service.clone();
            let id = id.clone();
            async move {
                service
                    .answer(
                        id,
                        caller("panel", "answer"),
                        "reviews".into(),
                        "permission".into(),
                        review,
                        "allow".into(),
                        PermissionCaller::Owner,
                    )
                    .await
            }
        });
        if let Some(release) = release {
            provider.answer_started.notified().await;
            answer.abort();
            release.send(()).unwrap();
            assert!(answer.await.unwrap_err().is_cancelled());
            tokio::time::timeout(Duration::from_secs(2), async {
                while !changes.has_changed().unwrap() {
                    tokio::task::yield_now().await;
                }
            })
            .await
            .unwrap();
        } else if succeeds {
            answer.await.unwrap().unwrap();
        } else {
            assert!(matches!(
                answer.await.unwrap(),
                Err(ConversationError::PermissionAnswer(
                    ReviewError::Unrecorded {
                        selection: PermissionSelectionState::Consumed
                    }
                ))
            ));
        }
        assert!(
            changes.has_changed().unwrap(),
            "settled permission must wake its conversation reader"
        );
        changes.borrow_and_update();
        let shown = shown_reviews(&service, &id).await;
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].permission_id, "permission-1");
        assert_eq!(provider.permission_answers.lock().unwrap().len(), 1);
        finish.send(()).unwrap();
        service.shutdown().await.unwrap();
    }
}

// An answered review leaves no event in the committed history the view is
// folded from. When the open-review limit counted that history, a turn that
// had asked as many reviews as the limit hid every later one, and each hidden
// review waited out its deadline with nobody shown it. Now every review the
// SDK may hold open is shown, and only those still waiting.
#[tokio::test]
async fn every_review_the_agent_may_hold_open_is_offered_and_answered_ones_leave() {
    const LIMIT: usize = nessa_agent_domain::agent_execution::permissions::MAX_OPEN_REVIEWS;
    let (service, provider, _, _) = fixture(ConversationLimits::default());
    provider.request_permission.store(LIMIT, Ordering::SeqCst);
    provider.answer_succeeds.store(true, Ordering::SeqCst);
    let (finish, gate) = oneshot::channel();
    *provider.permission_gate.lock().unwrap() = Some(gate);
    let id = id();
    service
        .create(
            id.clone(),
            caller("panel", "create"),
            RequestedConversation::default(),
        )
        .await
        .unwrap();
    service
        .submit(
            id.clone(),
            caller("panel", "send"),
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
    let all = tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            let view = service
                .read(id.clone(), caller("panel", "read"))
                .await
                .unwrap();
            if view.permissions.len() == LIMIT {
                break view;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert_eq!(all.interaction_view_error, None);
    for permission in ["permission", "permission-1"] {
        service
            .answer(
                id.clone(),
                caller("panel", "answer"),
                "reviews".into(),
                permission.into(),
                key_of(&service, &id, permission).await,
                "allow".into(),
                PermissionCaller::Owner,
            )
            .await
            .unwrap();
    }
    // The end state is waited for itself: every review still waiting.
    let expected: Vec<String> = (2..LIMIT)
        .map(|index| format!("permission-{index}"))
        .collect();
    let view = tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            let view = service
                .read(id.clone(), caller("panel", "after-answers"))
                .await
                .unwrap();
            let shown: Vec<_> = shown_reviews(&service, &id)
                .await
                .into_iter()
                .map(|review| review.permission_id)
                .collect();
            if shown == expected && view.permissions.len() == expected.len() {
                break view;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the reviews still waiting are offered");
    assert_eq!(view.interaction_view_error, None);
    finish.send(()).unwrap();
    service.shutdown().await.unwrap();
}

// A review is offered whatever the size of its input: the view carries the
// start, and the whole is read range by range while the review waits, so a
// person can see all of it before they choose.
#[tokio::test]
async fn a_large_write_review_is_listed_and_read_whole_from_its_live_owner_before_it_is_answered() {
    let (service, provider, _, _) = fixture(ConversationLimits::default());
    let arguments =
        serde_json::json!({"file_path": "/tmp/big.txt", "content": "é".repeat(50_000)}).to_string();
    assert!(arguments.len() > 100_000);
    *provider.review_arguments.lock().unwrap() = Some(arguments.clone());
    provider.request_permission.store(1, Ordering::SeqCst);
    provider.answer_succeeds.store(true, Ordering::SeqCst);
    let (finish, gate) = oneshot::channel();
    *provider.permission_gate.lock().unwrap() = Some(gate);
    let id = id();
    service
        .create(
            id.clone(),
            caller("panel", "create"),
            RequestedConversation::default(),
        )
        .await
        .unwrap();
    service
        .submit(
            id.clone(),
            caller("panel", "send"),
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
                text: "write a big file".into(),
                images: Vec::new(),
                files: Vec::new(),
                artifact: None,
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    let entry = tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            let view = service
                .read(id.clone(), caller("panel", "read"))
                .await
                .unwrap();
            if let Some(entry) = view.permissions.into_iter().next() {
                break entry;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    // The view lists it by a key of its own, whatever the size of its input.
    assert_eq!(entry.review.len(), 32);
    assert_eq!(entry.tool_name, "write_file");
    let read = |offset: u64, caller_id: &'static str| {
        service.permission_review(
            id.clone(),
            caller("panel", caller_id),
            entry.review.clone(),
            offset,
            32_768,
        )
    };
    let mut whole = Vec::new();
    loop {
        let (range, total) = read(whole.len() as u64, "review").await.unwrap();
        assert!(!range.is_empty() && range.len() <= 32_768);
        whole.extend(range);
        if whole.len() as u64 == total {
            break;
        }
    }
    let shown: serde_json::Value = serde_json::from_slice(&whole).unwrap();
    assert_eq!(shown["argumentsJson"], arguments.as_str());
    assert_eq!(shown["toolName"], "write_file");
    let permission = shown["permissionId"].as_str().unwrap().to_owned();
    service
        .answer(
            id.clone(),
            caller("panel", "answer"),
            "reviews".into(),
            permission,
            entry.review.clone(),
            "allow".into(),
            PermissionCaller::Owner,
        )
        .await
        .unwrap();
    // Once answered, it is no longer listed or served.
    assert!(matches!(
        read(0, "late").await,
        Err(ConversationError::Review(ReviewError::NotWaiting))
    ));
    finish.send(()).unwrap();
    service.shutdown().await.unwrap();
}

/// The key the view lists the agent's waiting review `permission` under.
async fn key_of(service: &ConversationService, id: &ConversationId, permission: &str) -> String {
    shown_reviews(service, id)
        .await
        .into_iter()
        .find(|review| review.permission_id == permission)
        .map(|review| review.review)
        .expect("the review is listed")
}

/// Every review a read lists, each as its live owner shows it.
async fn shown_reviews(
    service: &ConversationService,
    id: &ConversationId,
) -> Vec<nessa_session_view::view::ConversationPermission> {
    let view = service
        .read(id.clone(), caller("panel", "listed"))
        .await
        .unwrap();
    let mut shown = Vec::new();
    for entry in view.permissions {
        if let Ok(review) = service
            .waiting_review(id.clone(), caller("panel", "review"), &entry.review)
            .await
        {
            shown.push(review);
        }
    }
    shown
}

use nessa_agent_domain::agent_execution::questions::{
    AgentQuestion, AnswerOption, AnswerShape, Question,
};

/// A question as large as one may be asked: its message, and each of its
/// questions, headers and options as long as each may be, in characters
/// that take the most an encoding can make of them.
fn largest_question(index: usize) -> AgentQuestion {
    AgentQuestion::new(
        "\"".repeat(1024),
        (0..3)
            .map(|sibling| {
                Question::new(
                    format!("pick_{index}_{sibling}"),
                    "\"".repeat(1024),
                    Some("\\".repeat(256)),
                    AnswerShape::One,
                    vec![
                        AnswerOption::new("yes", "\"".repeat(1024), Some("\\".repeat(256)))
                            .unwrap(),
                    ],
                    None,
                    false,
                )
                .unwrap()
            })
            .collect(),
    )
    .unwrap()
}

/// A conversation whose turn waits on what `provider` asks, until `finish`.
async fn asking(service: &ConversationService) -> ConversationId {
    let id = id();
    service
        .create(
            id.clone(),
            caller("panel", "create"),
            RequestedConversation::default(),
        )
        .await
        .unwrap();
    service
        .submit(
            id.clone(),
            caller("panel", "send"),
            "asks".into(),
            SubmittedMessage {
                person_words: Vec::new(),
                returns_ask: false,
                follow_up_of: None,
                expected_ask_id: None,
                expected_selection: None,
                sent_from: None,
                voice_grant_id: None,
                uploads: Vec::new(),
                text: "choose".into(),
                images: Vec::new(),
                files: Vec::new(),
                artifact: None,
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    id
}

// A question is listed by a small entry under a key of its own, however
// large it is: every one the agent may hold open, each at its largest, is
// listed, and all it asks is read whole from the live owner. An answer
// names the key, so one naming another is stale and changes nothing.
#[tokio::test]
async fn every_question_the_agent_may_hold_open_is_listed_read_whole_and_answered_by_its_key() {
    use nessa_agent_domain::agent_execution::questions::MAX_OPEN_QUESTIONS;
    let (service, provider, _, _) = fixture(ConversationLimits::default());
    *provider.ask_questions.lock().unwrap() =
        (0..MAX_OPEN_QUESTIONS).map(largest_question).collect();
    let (finish, gate) = oneshot::channel();
    *provider.permission_gate.lock().unwrap() = Some(gate);
    let id = asking(&service).await;
    let view = tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            let view = service
                .read(id.clone(), caller("panel", "read"))
                .await
                .unwrap();
            if view.questions.len() == MAX_OPEN_QUESTIONS {
                break view;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert_eq!(view.interaction_view_error, None);
    // The owner's list row lists the same entries, so a window learns what
    // waits on the person without following the conversation.
    let row = |listed: ConversationList| {
        listed
            .conversations
            .into_iter()
            .find(|row| row.conversation_id == id.to_string())
            .unwrap()
    };
    let listed = row(service.list(caller("panel", "list"), false).await.unwrap());
    assert_eq!(listed.questions, view.questions);
    let mut keys = std::collections::HashSet::new();
    for (index, entry) in view.questions.iter().enumerate() {
        assert!(keys.insert(entry.question.clone()));
        assert!("\"".repeat(1024).starts_with(&entry.message));
        let mut whole = Vec::new();
        loop {
            let (range, total) = service
                .question_review(
                    id.clone(),
                    caller("panel", "question"),
                    entry.question.clone(),
                    whole.len() as u64,
                    32_768,
                )
                .await
                .unwrap();
            assert!(!range.is_empty() && range.len() <= 32_768);
            whole.extend(range);
            if whole.len() as u64 == total {
                break;
            }
        }
        let shown: serde_json::Value = serde_json::from_slice(&whole).unwrap();
        assert_eq!(shown["questionSetId"], entry.question.as_str());
        let question_id = if index == 0 {
            "question".to_owned()
        } else {
            format!("question-{index}")
        };
        assert_eq!(shown["questionId"], question_id.as_str());
        assert_eq!(shown["message"], "\"".repeat(1024).as_str());
        assert_eq!(shown["questions"].as_array().unwrap().len(), 3);
        assert_eq!(shown["questions"][2]["prompt"], "\"".repeat(1024).as_str());
        assert_eq!(
            shown["questions"][2]["options"][0]["label"],
            "\"".repeat(1024).as_str()
        );
    }
    let execution = view.messages[0].execution_id.clone();
    let answer = |key: String| {
        service.answer_question(
            id.clone(),
            caller("panel", "answer"),
            execution.clone(),
            "question".into(),
            key,
            None,
        )
    };
    // Another question's key, or one no question has: the agent holding
    // the question refuses it as stale, and nothing is answered.
    for stale in [view.questions[1].question.clone(), "0".repeat(32)] {
        assert!(matches!(
            answer(stale).await,
            Err(ConversationError::Review(ReviewError::NotWaiting))
        ));
    }
    assert!(provider.question_answers.lock().unwrap().is_empty());
    answer(view.questions[0].question.clone()).await.unwrap();
    assert_eq!(provider.question_answers.lock().unwrap().len(), 1);
    // Answered, it is no longer listed or served.
    let after = service
        .read(id.clone(), caller("panel", "after"))
        .await
        .unwrap();
    assert_eq!(after.questions, view.questions[1..]);
    assert_eq!(
        row(service.list(caller("panel", "list"), false).await.unwrap()).questions,
        view.questions[1..],
        "an answered question leaves the list row with the view"
    );
    assert!(matches!(
        service
            .question_review(
                id.clone(),
                caller("panel", "late"),
                view.questions[0].question.clone(),
                0,
                1,
            )
            .await,
        Err(ConversationError::Review(ReviewError::NotWaiting))
    ));
    finish.send(()).unwrap();
    service.shutdown().await.unwrap();
}

// An answer or a cancel names the key of the review the person was shown;
// one naming another key answers nothing, whatever waits under the same
// identities, and that review waits on.
#[tokio::test]
async fn an_answer_naming_another_reviews_key_is_stale_and_answers_nothing() {
    let (service, provider, _, _) = fixture(ConversationLimits::default());
    provider.request_permission.store(2, Ordering::SeqCst);
    provider.answer_succeeds.store(true, Ordering::SeqCst);
    let (finish, gate) = oneshot::channel();
    *provider.permission_gate.lock().unwrap() = Some(gate);
    let id = asking(&service).await;
    tokio::time::timeout(Duration::from_secs(2), async {
        while shown_reviews(&service, &id).await.len() != 2 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    let other = key_of(&service, &id, "permission-1").await;
    let execution = shown_reviews(&service, &id).await[0].execution_id.clone();
    for stale in [other, "0".repeat(32)] {
        assert!(matches!(
            service
                .answer(
                    id.clone(),
                    caller("panel", "answer"),
                    execution.clone(),
                    "permission".into(),
                    stale.clone(),
                    "allow".into(),
                    PermissionCaller::Owner,
                )
                .await,
            Err(ConversationError::PermissionAnswer(ReviewError::NotWaiting))
        ));
        assert!(matches!(
            service
                .cancel_permission(
                    id.clone(),
                    caller("panel", "cancel"),
                    execution.clone(),
                    "permission".into(),
                    stale,
                    "no".into(),
                )
                .await,
            Err(ConversationError::Review(ReviewError::NotWaiting))
        ));
    }
    assert!(provider.permission_answers.lock().unwrap().is_empty());
    assert_eq!(shown_reviews(&service, &id).await.len(), 2);
    service
        .answer(
            id.clone(),
            caller("panel", "answer"),
            execution,
            "permission".into(),
            key_of(&service, &id, "permission").await,
            "allow".into(),
            PermissionCaller::Owner,
        )
        .await
        .unwrap();
    assert_eq!(provider.permission_answers.lock().unwrap().len(), 1);
    finish.send(()).unwrap();
    service.shutdown().await.unwrap();
}

#[test]
fn ownership_and_creation_context_are_domain_state() {
    let record = Conversation::new(
        id(),
        Creation::new(
            nessa_auth::domain::Owner::person(
                OrganizationId::new("org").unwrap(),
                PrincipalId::new("person").unwrap(),
            ),
            PrincipalId::new("person").unwrap(),
            "panel".into(),
            "create".into(),
            1_700_000_000_123,
        )
        .unwrap(),
        AgentId::CLAUDE,
        ConversationModelId::new("test").unwrap(),
        ConversationApprovalMode::Ask,
    );
    assert!(record.allows(&nessa_auth::domain::Owner::person(
        OrganizationId::new("org").unwrap().clone(),
        PrincipalId::new("person").unwrap().clone()
    )));
    assert!(!record.allows(&nessa_auth::domain::Owner::person(
        OrganizationId::new("elsewhere").unwrap().clone(),
        PrincipalId::new("person").unwrap().clone()
    )));
    assert_eq!(record.creation().surface(), "panel");
    assert_eq!(record.creation().action(), "create");
    assert_eq!(record.creation().requested_at_ms(), 1_700_000_000_123);
    assert!(ConversationId::new("../../file").is_err());
    assert!(ConversationId::new("00000000-0000-4000-8000-000000000001").is_ok());
    assert!(ConversationId::new("00000000-0000-4000-8000-00000000000A").is_err());
    assert!(ConversationId::new("{00000000-0000-4000-8000-000000000001}").is_err());
    assert!(Creation::new(
        record.owner().clone(),
        record.creation().creator().clone(),
        "\n".into(),
        "create".into(),
        1_700_000_000_123,
    )
    .is_err());
}
#[tokio::test]
async fn surfaces_share_one_agent_and_keep_original_creator() {
    let (service, provider, repository, _) = fixture(ConversationLimits::default());
    let id = id();
    let (a, b) = tokio::join!(
        service.create(
            id.clone(),
            caller("panel", "original"),
            crate::application::RequestedConversation::default()
        ),
        service.create(
            id.clone(),
            caller("phone", "retry"),
            crate::application::RequestedConversation::default()
        )
    );
    a.unwrap();
    b.unwrap();
    opened(&provider, 1).await;
    let record = repository.records.lock().unwrap().get(&id).unwrap().clone();
    assert!(["original", "retry"].contains(&record.creation().action()));
    let mut foreign = caller("phone", "read");
    foreign.principal_id = PrincipalId::new("other").unwrap();
    assert!(matches!(
        service.read(id.clone(), foreign).await,
        Err(ConversationError::NotFound)
    ));
    let mut other_org = caller("phone", "read");
    other_org.organization_id = OrganizationId::new("other").unwrap();
    assert!(matches!(
        service.read(id.clone(), other_org).await,
        Err(ConversationError::NotFound)
    ));
    service.shutdown().await.unwrap();
    assert_eq!(provider.close_calls.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn restart_rejects_non_owner_before_provider_open_or_capacity_reservation() {
    let (service, provider, repository, storage) = fixture(ConversationLimits {
        max_conversations: 1,
        ..ConversationLimits::default()
    });
    let id = id();
    service
        .create(
            id.clone(),
            caller("panel", "original"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    service.shutdown().await.unwrap();
    drop(service);
    tokio::task::yield_now().await;

    let restarted = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(Arc::new(Provider::new(provider.clone()))),
            storage,
            metadata: repository,
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits {
            max_conversations: 1,
            ..ConversationLimits::default()
        },
        None,
    )
    .unwrap();
    let mut foreign = caller("other-surface", "foreign-reopen");
    foreign.principal_id = PrincipalId::new("intruder").unwrap();
    assert!(matches!(
        restarted
            .create(
                id.clone(),
                foreign,
                crate::application::RequestedConversation::default()
            )
            .await,
        Err(ConversationError::NotFound)
    ));
    opened(&provider, 1).await;

    restarted
        .create(
            id,
            caller("phone", "owner-reopen"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    opened(&provider, 2).await;
    restarted.shutdown().await.unwrap();
}
#[tokio::test]
async fn queued_turns_finish_in_order_and_retries_do_not_dispatch_twice() {
    let (service, provider, _, _) = fixture(ConversationLimits::default());
    let id = id();
    service
        .create(
            id.clone(),
            caller("panel", "create"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    let (release, gate) = oneshot::channel();
    *provider.execution_gate.lock().unwrap() = Some(gate);
    service
        .submit(
            id.clone(),
            caller("panel", "first"),
            "first".into(),
            SubmittedMessage {
                person_words: Vec::new(),
                returns_ask: false,
                follow_up_of: None,
                expected_ask_id: None,
                expected_selection: None,
                sent_from: None,
                voice_grant_id: None,
                uploads: Vec::new(),
                text: "Hello".into(),
                images: Vec::new(),
                files: Vec::new(),
                artifact: None,
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    provider.execution_started.notified().await;
    service
        .submit(
            id.clone(),
            caller("phone", "second"),
            "second".into(),
            SubmittedMessage {
                person_words: Vec::new(),
                returns_ask: false,
                follow_up_of: None,
                expected_ask_id: None,
                expected_selection: None,
                sent_from: None,
                voice_grant_id: None,
                uploads: Vec::new(),
                text: "Again".into(),
                images: Vec::new(),
                files: Vec::new(),
                artifact: None,
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    let view = service
        .read(id.clone(), caller("panel", "read"))
        .await
        .unwrap();
    assert!(view.pending.iter().any(|p| p.execution_id == "second"));
    release.send(()).unwrap();
    completed(&service, &id, 2).await;
    service
        .submit(
            id.clone(),
            caller("panel", "first"),
            "first".into(),
            SubmittedMessage {
                person_words: Vec::new(),
                returns_ask: false,
                follow_up_of: None,
                expected_ask_id: None,
                expected_selection: None,
                sent_from: None,
                voice_grant_id: None,
                uploads: Vec::new(),
                text: "Hello".into(),
                images: Vec::new(),
                files: Vec::new(),
                artifact: None,
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    assert_eq!(
        *provider.executions.lock().unwrap(),
        vec!["first", "second"]
    );
    let view = service
        .read(id.clone(), caller("panel", "read"))
        .await
        .unwrap();
    assert_eq!(
        view.messages[0]
            .parts
            .iter()
            .filter(|part| part.kind == "text")
            .map(|part| part.text.as_str())
            .collect::<String>(),
        "Response: Hello"
    );
    service.shutdown().await.unwrap();
}
#[tokio::test]
async fn caller_loss_does_not_cancel_initialization() {
    let (service, provider, _, _) = fixture(ConversationLimits::default());
    let id = id();
    let (release, gate) = oneshot::channel();
    *provider.open_gate.lock().unwrap() = Some(gate);
    let task = tokio::spawn({
        let service = service.clone();
        let id = id.clone();
        async move {
            service
                .create(
                    id,
                    caller("panel", "create"),
                    crate::application::RequestedConversation::default(),
                )
                .await
        }
    });
    provider.opening.notified().await;
    task.abort();
    release.send(()).unwrap();
    service.read(id, caller("phone", "read")).await.unwrap();
    opened(&provider, 1).await;
    service.shutdown().await.unwrap();
}
#[tokio::test]
async fn first_read_caller_loss_cannot_leave_an_unstarted_shutdown_slot() {
    let (service, provider, repository, _) = fixture(ConversationLimits::default());
    let id = id();
    repository.records.lock().unwrap().insert(
        id.clone(),
        Conversation::new(
            id.clone(),
            Creation::new(
                nessa_auth::domain::Owner::person(
                    OrganizationId::new("org").unwrap(),
                    PrincipalId::new("person").unwrap(),
                ),
                PrincipalId::new("person").unwrap(),
                "panel".into(),
                "create".into(),
                1_700_000_000_123,
            )
            .unwrap(),
            AgentId::CLAUDE,
            ConversationModelId::new("test").unwrap(),
            ConversationApprovalMode::Ask,
        ),
    );
    let (release, gate) = oneshot::channel();
    *provider.open_gate.lock().unwrap() = Some(gate);
    let task = tokio::spawn({
        let service = service.clone();
        let id = id.clone();
        async move { service.read(id, caller("panel", "read")).await }
    });
    provider.opening.notified().await;
    task.abort();
    release.send(()).unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(2), service.shutdown())
        .await
        .unwrap()
        .unwrap();
    opened(&provider, 1).await;
}

struct FailOnceStorage {
    attempts: AtomicUsize,
    inner: Arc<InMemoryStorage>,
}
impl SessionStorage for FailOnceStorage {
    fn open(&self, id: SessionId) -> StorageFuture<'_, Box<dyn SessionStorageLease>> {
        let fail = self.attempts.fetch_add(1, Ordering::SeqCst) == 0;
        let inner = self.inner.clone();
        Box::pin(async move {
            if fail {
                Err(StorageError::Io("temporary storage outage".into()))
            } else {
                inner.open(id).await
            }
        })
    }
}
#[tokio::test]
async fn transient_storage_open_failure_retires_slot_and_retry_opens_once() {
    let (_, provider, repository, storage) = fixture(ConversationLimits::default());
    let storage = Arc::new(FailOnceStorage {
        attempts: AtomicUsize::new(0),
        inner: storage,
    });
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(Arc::new(Provider::new(provider.clone()))),
            storage: storage.clone(),
            metadata: repository,
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
    )
    .unwrap();
    let id = id();
    assert!(matches!(
        service
            .create(
                id.clone(),
                caller("panel", "create"),
                crate::application::RequestedConversation::default()
            )
            .await,
        Err(ConversationError::Storage(StorageError::Io(_)))
    ));
    service
        .create(
            id,
            caller("panel", "retry"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    assert_eq!(storage.attempts.load(Ordering::SeqCst), 2);
    opened(&provider, 1).await;
    service.shutdown().await.unwrap();
}

struct GatedCreateRepository {
    inner: Arc<crate::conversation_test_support::MemoryRepository>,
    gate: Mutex<Option<oneshot::Receiver<()>>>,
    started: Notify,
}
impl ConversationRepository for GatedCreateRepository {
    fn transfer(
        &self,
        id: &ConversationId,
        transfer: &crate::application::OwnerTransfer,
        moving: &OwnerMoving,
    ) -> ConversationFuture<'_, bool> {
        self.inner.transfer(id, transfer, moving)
    }
    fn begin_agent_switch(
        &self,
        request: crate::application::ConversationAgentSwitch,
    ) -> ConversationFuture<'_, crate::application::ConversationAgentSwitch> {
        self.inner.begin_agent_switch(request)
    }
    fn pending_agent_switch(
        &self,
        id: &ConversationId,
    ) -> ConversationFuture<'_, Option<crate::application::ConversationAgentSwitch>> {
        self.inner.pending_agent_switch(id)
    }
    fn selection(
        &self,
        id: &ConversationId,
        request_id: &str,
    ) -> ConversationFuture<'_, Option<SelectionRecord>> {
        self.inner.selection(id, request_id)
    }
    fn bind_switch_target(&self, bound: ConversationAgentSwitch) -> ConversationFuture<'_, ()> {
        self.inner.bind_switch_target(bound)
    }
    fn note_switch_failure(
        &self,
        id: &ConversationId,
        request_id: &str,
        code: SessionErrorCode,
    ) -> ConversationFuture<'_, ()> {
        self.inner.note_switch_failure(id, request_id, code)
    }
    fn hand_off_model_request(
        &self,
        request: crate::application::ConversationAgentSwitch,
    ) -> ConversationFuture<'_, crate::application::ConversationAgentSwitch> {
        self.inner.hand_off_model_request(request)
    }
    fn finish_agent_switch(
        &self,
        id: &ConversationId,
        request_id: &str,
        state: crate::application::ConversationAgentSwitchState,
    ) -> ConversationFuture<'_, crate::application::ConversationAgentSwitch> {
        self.inner.finish_agent_switch(id, request_id, state)
    }
    fn begin_model_change(
        &self,
        request: ConversationModelRequest,
    ) -> ConversationFuture<'_, ConversationModelRequest> {
        self.inner.begin_model_change(request)
    }
    fn pending_model_change(
        &self,
        id: &ConversationId,
    ) -> ConversationFuture<'_, Option<ConversationModelRequest>> {
        self.inner.pending_model_change(id)
    }

    fn observe_model_application(
        &self,
        id: &ConversationId,
        request_id: &str,
        application: ConversationModelApplication,
    ) -> ConversationFuture<'_, ConversationModelRequest> {
        self.inner
            .observe_model_application(id, request_id, application)
    }
    fn finish_model_change(
        &self,
        id: &ConversationId,
        request_id: &str,
        state: ConversationModelRequestState,
        terminal_failure_code: Option<SessionErrorCode>,
    ) -> ConversationFuture<'_, ConversationModelRequest> {
        self.inner
            .finish_model_change(id, request_id, state, terminal_failure_code)
    }

    fn load(&self, id: &ConversationId) -> ConversationFuture<'_, Option<Conversation>> {
        self.inner.load(id)
    }
    fn load_admission_snapshot(
        &self,
        id: &ConversationId,
    ) -> ConversationFuture<'_, Option<crate::application::ConversationAdmissionSnapshot>> {
        self.inner.load_admission_snapshot(id)
    }
    fn unfinished_deletions(&self) -> ConversationFuture<'_, UnfinishedDeletions> {
        self.inner.unfinished_deletions()
    }
    fn create(&self, conversation: Conversation) -> ConversationFuture<'_, ConversationCreation> {
        let gate = self.gate.lock().unwrap().take();
        let inner = self.inner.clone();
        self.started.notify_one();
        Box::pin(async move {
            if let Some(gate) = gate {
                let _ = gate.await;
            }
            inner.create(conversation).await
        })
    }
    fn begin_mode_change(
        &self,
        request: crate::application::ConversationModeRequest,
    ) -> ConversationFuture<'_, crate::application::ConversationModeRequest> {
        self.inner.begin_mode_change(request)
    }
    fn pending_mode_change(
        &self,
        id: &ConversationId,
    ) -> ConversationFuture<'_, Option<crate::application::ConversationModeRequest>> {
        self.inner.pending_mode_change(id)
    }
    fn mode_change(
        &self,
        id: &ConversationId,
        request_id: &str,
    ) -> ConversationFuture<'_, Option<crate::application::ConversationModeRequest>> {
        self.inner.mode_change(id, request_id)
    }
    fn requires_mode_verification(&self, id: &ConversationId) -> ConversationFuture<'_, bool> {
        self.inner.requires_mode_verification(id)
    }
    fn settle_choice(
        &self,
        id: &ConversationId,
        choice: crate::application::SettledChoice,
    ) -> ConversationFuture<'_, Conversation> {
        self.inner.settle_choice(id, choice)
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
    fn owned(
        &self,
        owner: &nessa_auth::domain::Owner,
    ) -> ConversationFuture<'_, Vec<ConversationId>> {
        self.inner.owned(owner)
    }
    fn of_app(
        &self,
        organization: &nessa_auth::domain::OrganizationId,
        app: &nessa_auth::domain::PrincipalId,
    ) -> ConversationFuture<'_, Vec<ConversationId>> {
        self.inner.of_app(organization, app)
    }
    fn work_of_app(
        &self,
        organization: &nessa_auth::domain::OrganizationId,
        app: &nessa_auth::domain::PrincipalId,
    ) -> ConversationFuture<'_, Vec<ConversationId>> {
        self.inner.work_of_app(organization, app)
    }
    fn observe_mode_application(
        &self,
        id: &ConversationId,
        request_id: &str,
        application: crate::application::ConversationModeApplication,
    ) -> ConversationFuture<'_, crate::application::ConversationModeRequest> {
        self.inner
            .observe_mode_application(id, request_id, application)
    }
    fn finish_mode_change(
        &self,
        id: &ConversationId,
        request_id: &str,
        state: crate::application::ConversationModeRequestState,
    ) -> ConversationFuture<'_, crate::application::ConversationModeRequest> {
        self.inner.finish_mode_change(id, request_id, state)
    }
    fn record_deletion(
        &self,
        id: &ConversationId,
        deletion: ConversationDeletion,
    ) -> ConversationFuture<'_, Conversation> {
        self.inner.record_deletion(id, deletion)
    }
}
#[tokio::test]
async fn blocked_metadata_create_does_not_hold_unrelated_live_owner_lock() {
    let (unused, provider, records, storage) = fixture(ConversationLimits::default());
    drop(unused);
    let (release, gate) = oneshot::channel();
    let repository = Arc::new(GatedCreateRepository {
        inner: records,
        gate: Mutex::new(None),
        started: Notify::new(),
    });
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(Arc::new(Provider::new(provider))),
            storage,
            metadata: repository.clone(),
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
    )
    .unwrap();
    let first = id();
    service
        .create(
            first.clone(),
            caller("panel", "first"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    *repository.gate.lock().unwrap() = Some(gate);
    let second = id();
    let creating = tokio::spawn({
        let service = service.clone();
        async move {
            service
                .create(
                    second,
                    caller("phone", "second"),
                    crate::application::RequestedConversation::default(),
                )
                .await
        }
    });
    repository.started.notified().await;
    tokio::time::timeout(
        std::time::Duration::from_secs(1),
        service.read(first, caller("panel", "read-first")),
    )
    .await
    .expect("unrelated owner lookup must not wait for metadata create")
    .unwrap();
    release.send(()).unwrap();
    creating.await.unwrap().unwrap();
    service.shutdown().await.unwrap();
}

struct FailOnceProvider {
    attempts: AtomicUsize,
    delegate: Provider,
}
impl AgentProvider for FailOnceProvider {
    fn harness_host_identity(&self) -> HarnessHostIdentity<'_> {
        self.delegate.harness_host_identity()
    }
    fn identity(&self) -> ProviderIdentity {
        self.delegate.identity()
    }
    fn capabilities(&self) -> &EffectiveCapabilities {
        self.delegate.capabilities()
    }
    fn open(&self, request: ProviderOpenRequest) -> ProviderOpenFuture<'_> {
        if self.attempts.fetch_add(1, Ordering::SeqCst) == 0 {
            Box::pin(async { Err(ProviderOpenError::no_resources(AgentError::Deadline)) })
        } else {
            self.delegate.open(request)
        }
    }
}
#[tokio::test]
async fn resource_free_provider_failure_waits_for_explicit_close_before_retry() {
    let (_, provider, repository, storage) = fixture(ConversationLimits::default());
    let provider = Arc::new(FailOnceProvider {
        attempts: AtomicUsize::new(0),
        delegate: Provider::new(provider.clone()),
    });
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(provider.clone()),
            storage,
            metadata: repository,
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
    )
    .unwrap();
    let id = id();
    service
        .create(
            id.clone(),
            caller("panel", "first"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    let failed = lifecycle(&service, &id, ConversationLifecyclePhase::Failed).await;
    assert_eq!(
        failed.lifecycle.failure.unwrap().code,
        ConversationStartupFailureCode::Provider
    );
    service
        .create(
            id.clone(),
            caller("panel", "same-generation"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    assert_eq!(provider.attempts.load(Ordering::SeqCst), 1);
    service
        .close(id.clone(), caller("panel", "close-failed"))
        .await
        .unwrap();
    service
        .create(
            id.clone(),
            caller("panel", "retry"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    lifecycle(&service, &id, ConversationLifecyclePhase::Attached).await;
    assert_eq!(provider.attempts.load(Ordering::SeqCst), 2);
    service.shutdown().await.unwrap();
}

struct UncertainCleanup;
impl ProviderCleanup for UncertainCleanup {
    fn retry_cleanup(&self) -> CleanupFuture<'_> {
        Box::pin(async { CleanupReport::unconfirmed(AgentError::CleanupUncertain) })
    }
}
struct UncertainOpenProvider {
    attempts: AtomicUsize,
    identity: ProviderIdentity,
    capabilities: EffectiveCapabilities,
}
impl AgentProvider for UncertainOpenProvider {
    fn harness_host_identity(&self) -> HarnessHostIdentity<'_> {
        HarnessHostIdentity::local()
    }
    fn identity(&self) -> ProviderIdentity {
        self.identity.clone()
    }
    fn capabilities(&self) -> &EffectiveCapabilities {
        &self.capabilities
    }
    fn open(&self, _request: ProviderOpenRequest) -> ProviderOpenFuture<'_> {
        self.attempts.fetch_add(1, Ordering::SeqCst);
        Box::pin(async {
            Err(ProviderOpenError::with_cleanup(
                AgentError::Deadline,
                Arc::new(UncertainCleanup),
            ))
        })
    }
}
/// Preparation the conversation must wait for, and which records whether the
/// conversation reached the provider before that wait finished.
/// One configured agent whose runtime something is preparing.
fn prepared(
    provider: Arc<dyn AgentProvider>,
    readiness: Arc<dyn RuntimeReadiness>,
) -> ConversationAgents {
    ConversationAgents::new(
        HashMap::from([(
            AgentId::CLAUDE,
            ConversationAgent {
                workspace: None,
                provider,
                execution_audit: Arc::new(crate::conversation_test_support::AcceptingAudit),
                reserved_output_tokens: 4096,
                readiness: Some(readiness),
                sandbox:
                    nessa_agent_domain::agent_execution::leases::SandboxProfiles::HARNESS_DEFAULT,
            },
        )]),
        AgentId::CLAUDE,
    )
    .expect("one configured agent is its own default")
}

struct GatedReadiness {
    release: Mutex<Option<oneshot::Receiver<()>>>,
    waited: AtomicBool,
}
impl RuntimeReadiness for GatedReadiness {
    fn wait(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(async move {
            self.waited.store(true, Ordering::SeqCst);
            let release = self.release.lock().unwrap().take();
            if let Some(release) = release {
                let _ = release.await;
            }
        })
    }
}

struct HeldReadiness {
    released: watch::Receiver<bool>,
    waited: AtomicUsize,
}
impl RuntimeReadiness for HeldReadiness {
    fn wait(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(async move {
            self.waited.fetch_add(1, Ordering::SeqCst);
            let mut released = self.released.clone();
            while !*released.borrow() {
                if released.changed().await.is_err() {
                    break;
                }
            }
        })
    }
}

async fn readiness_waiters(readiness: &HeldReadiness, count: usize) {
    tokio::time::timeout(std::time::Duration::from_secs(3), async {
        while readiness.waited.load(Ordering::SeqCst) < count {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("conversation attachment owners reach runtime readiness");
}

/// A first message arriving while the runtime is still being prepared gets a
/// stable conversation immediately without launching a second cold provider.
#[tokio::test]
async fn a_conversation_waits_for_runtime_preparation_before_opening_a_provider() {
    let (_, provider, repository, storage) = fixture(ConversationLimits::default());
    let (release, gate) = oneshot::channel();
    let readiness = Arc::new(GatedReadiness {
        release: Mutex::new(Some(gate)),
        waited: AtomicBool::new(false),
    });
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: prepared(Arc::new(Provider::new(provider.clone())), readiness.clone()),
            storage,
            metadata: repository,
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
    )
    .unwrap();
    let id = id();
    service
        .create(
            id.clone(),
            caller("panel", "first"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    // The retained attachment owner is held at the gate, while the command is
    // already complete and the lifecycle is available to readers.
    tokio::time::timeout(std::time::Duration::from_secs(3), async {
        while !readiness.waited.load(Ordering::SeqCst) {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the opening gate waits for preparation");
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), 0);
    assert_eq!(
        service
            .read(id.clone(), caller("panel", "read-starting"))
            .await
            .unwrap()
            .lifecycle
            .phase,
        ConversationLifecyclePhase::Starting
    );
    release.send(()).unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(3), async {
        while provider.open_calls.load(Ordering::SeqCst) != 1 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the provider starts after readiness settles");
    opened(&provider, 1).await;
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn close_releases_only_its_waiting_attachment_owner_and_stale_authorization_cannot_start() {
    let (_, provider, repository, storage) = fixture(ConversationLimits::default());
    let (release, released) = watch::channel(false);
    let readiness = Arc::new(HeldReadiness {
        released,
        waited: AtomicUsize::new(0),
    });
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: prepared(Arc::new(Provider::new(provider.clone())), readiness.clone()),
            storage,
            metadata: repository,
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
    )
    .unwrap();
    let first = id();
    let second = id();

    service
        .create(
            first.clone(),
            caller("panel", "create-first"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    service
        .create(
            second.clone(),
            caller("panel", "create-second"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    readiness_waiters(&readiness, 2).await;
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), 0);
    assert_eq!(
        service
            .read(second.clone(), caller("panel", "read-second"))
            .await
            .unwrap()
            .lifecycle
            .phase,
        ConversationLifecyclePhase::Starting
    );

    tokio::time::timeout(
        std::time::Duration::from_secs(3),
        service.close(first.clone(), caller("panel", "close-first")),
    )
    .await
    .expect("close joins the targeted attachment owner before readiness")
    .unwrap();

    // The old Agent and its storage lease are gone, so the same durable
    // conversation can prepare a fresh generation while readiness stays held.
    service
        .create(
            first.clone(),
            caller("panel", "recreate-first"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    readiness_waiters(&readiness, 3).await;
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), 0);
    assert_eq!(
        service
            .read(second.clone(), caller("panel", "read-second-again"))
            .await
            .unwrap()
            .lifecycle
            .phase,
        ConversationLifecyclePhase::Starting
    );

    release.send_replace(true);
    tokio::time::timeout(std::time::Duration::from_secs(3), async {
        while provider.open_calls.load(Ordering::SeqCst) != 2 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the surviving and replacement generations attach");
    opened(&provider, 2).await;
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn bounded_queue_controls_complete_while_attachment_waits_for_runtime() {
    let (_, provider, repository, storage) = fixture(ConversationLimits::default());
    let (release, released) = watch::channel(false);
    let readiness = Arc::new(HeldReadiness {
        released,
        waited: AtomicUsize::new(0),
    });
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: prepared(Arc::new(Provider::new(provider.clone())), readiness.clone()),
            storage,
            metadata: repository,
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
    )
    .unwrap();
    let id = id();
    service
        .create(
            id.clone(),
            caller("panel", "create"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    readiness_waiters(&readiness, 1).await;

    tokio::time::timeout(std::time::Duration::from_secs(3), async {
        for (execution_id, text) in [("one", "First"), ("two", "Second")] {
            service
                .submit(
                    id.clone(),
                    caller("panel", execution_id),
                    execution_id.into(),
                    SubmittedMessage {
                        person_words: Vec::new(),
                        returns_ask: false,
                        follow_up_of: None,
                        expected_ask_id: None,
                        expected_selection: None,
                        sent_from: None,
                        voice_grant_id: None,
                        uploads: Vec::new(),
                        text: text.into(),
                        images: Vec::new(),
                        files: Vec::new(),
                        artifact: None,
                    },
                    SubmissionMode::Queue,
                )
                .await
                .unwrap();
        }
        service
            .reorder(
                id.clone(),
                caller("panel", "reorder"),
                vec!["two".into(), "one".into()],
            )
            .await
            .unwrap();
        assert!(service
            .remove(id.clone(), caller("panel", "remove"), "one".into(),)
            .await
            .unwrap());
    })
    .await
    .expect("queue admission and controls do not inherit runtime readiness");

    let waiting = service
        .read(id.clone(), caller("panel", "read-waiting"))
        .await
        .unwrap();
    assert_eq!(
        waiting.lifecycle.phase,
        ConversationLifecyclePhase::Starting
    );
    assert_eq!(waiting.pending.len(), 1);
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), 0);

    release.send_replace(true);
    completed(&service, &id, 1).await;
    assert_eq!(*provider.executions.lock().unwrap(), vec!["two"]);
    service.shutdown().await.unwrap();
}

/// The desktop quit path is the same guarantee in another delivery mode.
///
/// It stops agents without fencing admission, so it never set the signal a
/// parked opening watches: quit spent its whole per-owner budget waiting for an
/// opening that was itself waiting for the runtime, reported the owner as
/// uncleaned, and then let that opening launch a provider the pass had already
/// walked past — a Claude Code process tree left behind by quitting.
#[tokio::test]
async fn stopping_agents_supersedes_a_conversation_waiting_for_runtime_preparation() {
    let (_, provider, repository, storage) = fixture(ConversationLimits::default());
    // Never released: this stands in for a cold launch still in progress.
    let (_release, gate) = oneshot::channel();
    let readiness = Arc::new(GatedReadiness {
        release: Mutex::new(Some(gate)),
        waited: AtomicBool::new(false),
    });
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: prepared(Arc::new(Provider::new(provider.clone())), readiness.clone()),
            storage,
            metadata: repository,
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
    )
    .unwrap();
    let id = id();
    service
        .create(
            id.clone(),
            caller("panel", "first"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(3), async {
        while !readiness.waited.load(Ordering::SeqCst) {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the opening gate waits for preparation");
    // Well inside the 10s per-owner budget, so passing is not that timeout
    // expiring and reporting success by another name.
    tokio::time::timeout(
        std::time::Duration::from_secs(3),
        service.stop_active_agents(),
    )
    .await
    .expect("quit must not wait out a preparation with no deadline")
    .unwrap();
    // Nothing was launched past the stop, so quit leaves no provider behind.
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), 0);

    // And admission is untouched: stopping the agents is not retirement, so the
    // conversation this released can be opened again afterwards.
    *readiness.release.lock().unwrap() = None;
    service
        .create(
            id,
            caller("panel", "after-quit"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(3), async {
        while provider.open_calls.load(Ordering::SeqCst) != 1 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the conversation can attach after the transient stop");
    service.shutdown().await.unwrap();
}

/// Preparation has no deadline of its own, and a conversation waiting for it
/// holds a shared admission guard. Teardown therefore has to supersede the
/// wait, or shutdown waits out its own admission budget and reports unconfirmed
/// cleanup for an ordinary boot-time race.
#[tokio::test]
async fn retirement_supersedes_a_conversation_waiting_for_runtime_preparation() {
    let (_, provider, repository, storage) = fixture(ConversationLimits::default());
    // Never released: this stands in for a cold launch still in progress.
    let (_release, gate) = oneshot::channel();
    let readiness = Arc::new(GatedReadiness {
        release: Mutex::new(Some(gate)),
        waited: AtomicBool::new(false),
    });
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: prepared(Arc::new(Provider::new(provider.clone())), readiness.clone()),
            storage,
            metadata: repository,
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
    )
    .unwrap();
    service
        .create(
            id(),
            caller("panel", "first"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(3), async {
        while !readiness.waited.load(Ordering::SeqCst) {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the opening gate waits for preparation");
    // Well inside the 10s admission budget, so this passing is not the timeout
    // expiring and reporting success by another name.
    tokio::time::timeout(std::time::Duration::from_secs(3), service.shutdown())
        .await
        .expect("shutdown must not wait out a preparation with no deadline")
        .unwrap();
    // The retained attachment owner is joined, and no provider is launched
    // past the fence for nothing to close.
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), 0);
}

fn startup_deadline() -> AgentError {
    AgentError::StartupDeadline(AgentStartupStep::new(
        AgentStartupPhase::Session,
        AgentStartupContext::New,
    ))
}
struct StartupDeadlineOnceProvider {
    attempts: AtomicUsize,
    delegate: Provider,
}
impl AgentProvider for StartupDeadlineOnceProvider {
    fn harness_host_identity(&self) -> HarnessHostIdentity<'_> {
        self.delegate.harness_host_identity()
    }
    fn identity(&self) -> ProviderIdentity {
        self.delegate.identity()
    }
    fn capabilities(&self) -> &EffectiveCapabilities {
        self.delegate.capabilities()
    }
    fn open(&self, request: ProviderOpenRequest) -> ProviderOpenFuture<'_> {
        if self.attempts.fetch_add(1, Ordering::SeqCst) == 0 {
            Box::pin(async { Err(ProviderOpenError::no_resources(startup_deadline())) })
        } else {
            self.delegate.open(request)
        }
    }
}
/// Attachment failure is a late lifecycle result, retained until an explicit
/// close releases that generation and a new caller-authorized attempt replaces it.
#[tokio::test]
async fn a_startup_deadline_is_projected_and_explicit_close_allows_retry() {
    let (_, provider, repository, storage) = fixture(ConversationLimits::default());
    let provider = Arc::new(StartupDeadlineOnceProvider {
        attempts: AtomicUsize::new(0),
        delegate: Provider::new(provider.clone()),
    });
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(provider.clone()),
            storage,
            metadata: repository,
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
    )
    .unwrap();
    let id = id();
    service
        .create(
            id.clone(),
            caller("panel", "first"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    let failed = lifecycle(&service, &id, ConversationLifecyclePhase::Failed).await;
    let failure = failed.lifecycle.failure.as_ref().unwrap();
    assert_eq!(failure.code, ConversationStartupFailureCode::Provider);
    assert_eq!(failure.message, "The agent provider could not attach.");
    let revision = failed.revision;

    // Re-reading and reconnect-style creation retain one failed generation;
    // diagnostics do not authorize a replay.
    service
        .create(
            id.clone(),
            caller("phone", "reconnect"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    let repeated = service
        .read(id.clone(), caller("phone", "read-again"))
        .await
        .unwrap();
    assert_eq!(repeated.revision, revision);
    assert_eq!(provider.attempts.load(Ordering::SeqCst), 1);

    service
        .close(id.clone(), caller("panel", "close-failed"))
        .await
        .unwrap();
    service
        .create(
            id.clone(),
            caller("panel", "retry"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    lifecycle(&service, &id, ConversationLifecyclePhase::Attached).await;
    assert_eq!(provider.attempts.load(Ordering::SeqCst), 2);
    service.shutdown().await.unwrap();
}
struct UncertainStartupDeadlineProvider {
    attempts: AtomicUsize,
    identity: ProviderIdentity,
    capabilities: EffectiveCapabilities,
}
impl AgentProvider for UncertainStartupDeadlineProvider {
    fn harness_host_identity(&self) -> HarnessHostIdentity<'_> {
        HarnessHostIdentity::local()
    }
    fn identity(&self) -> ProviderIdentity {
        self.identity.clone()
    }
    fn capabilities(&self) -> &EffectiveCapabilities {
        &self.capabilities
    }
    fn open(&self, _request: ProviderOpenRequest) -> ProviderOpenFuture<'_> {
        self.attempts.fetch_add(1, Ordering::SeqCst);
        Box::pin(async {
            Err(ProviderOpenError::with_cleanup(
                startup_deadline(),
                Arc::new(UncertainCleanup),
            ))
        })
    }
}
/// Unconfirmed cleanup stays a separate typed lifecycle fact. Repeating create
/// cannot discard its owner or reinterpret the provider attempt as unowned.
#[tokio::test]
async fn a_startup_deadline_with_unconfirmed_cleanup_retains_its_slot() {
    let (_, _, repository, storage) = fixture(ConversationLimits::default());
    let provider = Arc::new(UncertainStartupDeadlineProvider {
        attempts: AtomicUsize::new(0),
        identity: ProviderIdentity::new("gateway-test", "test", "test").unwrap(),
        capabilities: capabilities(false),
    });
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(provider.clone()),
            storage,
            metadata: repository,
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
    )
    .unwrap();
    let id = id();
    service
        .create(
            id.clone(),
            caller("panel", "first"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    let failed = lifecycle(&service, &id, ConversationLifecyclePhase::Failed).await;
    assert_eq!(
        failed.lifecycle.failure.unwrap().code,
        ConversationStartupFailureCode::Provider
    );
    service
        .create(
            id,
            caller("panel", "retry"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    assert_eq!(provider.attempts.load(Ordering::SeqCst), 1);
    assert!(service.shutdown().await.is_err());
}
#[tokio::test]
async fn uncertain_provider_cleanup_keeps_one_slot_and_blocks_reopening() {
    let (_, _, repository, storage) = fixture(ConversationLimits::default());
    let provider = Arc::new(UncertainOpenProvider {
        attempts: AtomicUsize::new(0),
        identity: ProviderIdentity::new("gateway-test", "test", "test").unwrap(),
        capabilities: capabilities(false),
    });
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(provider.clone()),
            storage,
            metadata: repository,
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
    )
    .unwrap();
    let id = id();
    service
        .create(
            id.clone(),
            caller("panel", "first"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    let failed = lifecycle(&service, &id, ConversationLifecyclePhase::Failed).await;
    assert_eq!(
        failed.lifecycle.failure.unwrap().code,
        ConversationStartupFailureCode::Provider
    );
    service
        .create(
            id,
            caller("panel", "retry"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    assert_eq!(provider.attempts.load(Ordering::SeqCst), 1);
    assert!(service.shutdown().await.is_err());
    assert_eq!(provider.attempts.load(Ordering::SeqCst), 1);
}
#[tokio::test]
async fn rejected_capacity_does_not_write_metadata_even_with_concurrent_creates() {
    let (service, provider, repository, _) = fixture(ConversationLimits {
        max_conversations: 1,
        ..ConversationLimits::default()
    });
    // Only an agent that can resume its provider session is parked.
    provider.session_resume.store(true, Ordering::SeqCst);
    let busy = id();
    service
        .create(
            busy.clone(),
            caller("panel", "a"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    opened(&provider, 1).await;
    // An agent at work is never let go to make room.
    let (release, held) = tokio::sync::oneshot::channel::<()>();
    *provider.execution_gate.lock().unwrap() = Some(held);
    let running = provider.execution_started.notified();
    service
        .submit(
            busy.clone(),
            caller("panel", "work"),
            "work".into(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: "Hold on".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    running.await;
    let (b, c) = tokio::join!(
        service.create(
            id(),
            caller("panel", "b"),
            crate::application::RequestedConversation::default()
        ),
        service.create(
            id(),
            caller("phone", "c"),
            crate::application::RequestedConversation::default()
        )
    );
    assert!(matches!(b, Err(ConversationError::Capacity)), "{b:?}");
    assert!(matches!(c, Err(ConversationError::Capacity)), "{c:?}");
    assert_eq!(repository.records.lock().unwrap().len(), 1);
    assert_eq!(provider.close_calls.load(Ordering::SeqCst), 0);
    // Once it has nothing to do, it is let go for the next one; its
    // conversation stays and opens again when asked for.
    release.send(()).unwrap();
    completed(&service, &busy, 1).await;
    // Its receipt settles a moment before the runner lets it go idle.
    let next = id();
    tokio::time::timeout(std::time::Duration::from_secs(3), async {
        loop {
            match service
                .create(
                    next.clone(),
                    caller("panel", "d"),
                    crate::application::RequestedConversation::default(),
                )
                .await
            {
                Err(ConversationError::Capacity) => tokio::task::yield_now().await,
                created => break created.unwrap(),
            }
        }
    })
    .await
    .unwrap();
    assert_eq!(provider.close_calls.load(Ordering::SeqCst), 1);
    assert_eq!(repository.records.lock().unwrap().len(), 2);
    service.shutdown().await.unwrap();
}
#[tokio::test]
async fn a_creation_saving_at_the_last_place_holds_it_from_another() {
    // The first creation has passed its capacity check and is saving its row;
    // a second, of another conversation, finds the place taken and saves
    // nothing, rather than taking it and leaving the first refused after its
    // row was written.
    let (service, provider, repository, _) = fixture(ConversationLimits {
        max_conversations: 1,
        ..ConversationLimits::default()
    });
    let (entered, saving) = tokio::sync::oneshot::channel();
    let (release, released) = tokio::sync::oneshot::channel();
    *repository.creation_gate.lock().unwrap() = Some((entered, released));
    let first = {
        let service = service.clone();
        tokio::spawn(async move {
            service
                .create(
                    id(),
                    caller("panel", "a"),
                    crate::application::RequestedConversation::default(),
                )
                .await
        })
    };
    saving.await.unwrap();
    assert!(matches!(
        service
            .create(
                id(),
                caller("phone", "b"),
                crate::application::RequestedConversation::default()
            )
            .await,
        Err(ConversationError::Capacity)
    ));
    assert_eq!(repository.records.lock().unwrap().len(), 1);
    release.send(()).unwrap();
    first.await.unwrap().unwrap();
    opened(&provider, 1).await;
    service.shutdown().await.unwrap();
}
#[tokio::test]
async fn restart_restores_saved_messages_without_replaying_input() {
    let (service, provider, repository, storage) = fixture(ConversationLimits::default());
    let id = id();
    service
        .create(
            id.clone(),
            caller("panel", "create"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    service
        .submit(
            id.clone(),
            caller("panel", "first"),
            "first".into(),
            SubmittedMessage {
                person_words: Vec::new(),
                returns_ask: false,
                follow_up_of: None,
                expected_ask_id: None,
                expected_selection: None,
                sent_from: None,
                voice_grant_id: None,
                uploads: Vec::new(),
                text: "Hello".into(),
                images: Vec::new(),
                files: Vec::new(),
                artifact: None,
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    completed(&service, &id, 1).await;
    service.shutdown().await.unwrap();
    drop(service);
    // Receipt and observation supervisors release their temporary Agent references.
    tokio::task::yield_now().await;
    let restored = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(Arc::new(Provider::new(provider.clone()))),
            storage,
            metadata: repository,
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
    )
    .unwrap();
    let view = restored.read(id, caller("phone", "read")).await.unwrap();
    assert_eq!(
        view.messages[0]
            .parts
            .iter()
            .filter(|part| part.kind == "text")
            .map(|part| part.text.as_str())
            .collect::<String>(),
        "Response: Hello"
    );
    assert_eq!(provider.executions.lock().unwrap().len(), 1);
    restored.shutdown().await.unwrap();
}

struct PanickingStorage;
impl SessionStorage for PanickingStorage {
    fn open(&self, _: SessionId) -> StorageFuture<'_, Box<dyn SessionStorageLease>> {
        Box::pin(async { panic!("storage initialization test panic") })
    }
}
#[tokio::test]
async fn initialization_panic_is_published_and_does_not_strand_shutdown() {
    let (_, provider, repository, _) = fixture(ConversationLimits::default());
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(Arc::new(Provider::new(provider))),
            storage: Arc::new(PanickingStorage),
            metadata: repository,
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
    )
    .unwrap();
    assert!(matches!(
        tokio::time::timeout(
            std::time::Duration::from_secs(2),
            service.create(
                id(),
                caller("panel", "create"),
                crate::application::RequestedConversation::default()
            )
        )
        .await
        .unwrap(),
        Err(ConversationError::Unavailable)
    ));
    let shutdown = tokio::time::timeout(std::time::Duration::from_secs(2), service.shutdown())
        .await
        .expect("shutdown reports unknowable panic ownership without hanging");
    assert!(matches!(shutdown, Err(ConversationError::Retirement(_))));
}
/// A delete of a conversation whose provider launch failed without its
/// cleanup being confirmed — an agent that holds what it launched, or an
/// opening that failed while holding it: a stop that is not confirmed leaves
/// the deletion unfinished, erasing nothing.
async fn delete_after_a_held_opening(
    agents: ConversationAgents,
    storage: Arc<dyn SessionStorage>,
    repository: Arc<MemoryRepository>,
    id: ConversationId,
) {
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents,
            storage,
            metadata: repository.clone(),
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
    )
    .unwrap();
    let _ = service
        .create(
            id.clone(),
            caller("panel", "create"),
            crate::application::RequestedConversation::default(),
        )
        .await;
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    let Err(ConversationError::DeletionIncomplete(failures)) =
        service.delete(id.clone(), caller("panel", "delete")).await
    else {
        panic!("the delete finished though the opening's cleanup is unconfirmed");
    };
    assert!(
        matches!(
            failures.stop,
            Some(crate::application::StopFailure::Failed(ref fault))
                if matches!(
                    fault.first(),
                    StopCause::Unreleased | StopCause::Close(CloseError::Kept { .. })
                )
        ),
        "{failures:?}"
    );
    let record = repository.records.lock().unwrap()[&id].clone();
    assert!(!record.deletion().unwrap().erased());
}

#[tokio::test]
async fn an_agent_whose_failed_launch_cannot_be_cleaned_up_leaves_the_delete_unfinished() {
    let (_, _, repository, storage) = fixture(ConversationLimits::default());
    let provider = Arc::new(UncertainStartupDeadlineProvider {
        attempts: AtomicUsize::new(0),
        identity: ProviderIdentity::new("gateway-test", "test", "test").unwrap(),
        capabilities: capabilities(false),
    });
    let id = id();
    delete_after_a_held_opening(only(provider), storage, repository, id).await;
}

#[tokio::test]
async fn a_failed_opening_holding_what_it_launched_leaves_the_delete_unfinished() {
    let (_, provider, repository, _) = fixture(ConversationLimits::default());
    let id = id();
    delete_after_a_held_opening(
        only(Arc::new(Provider::new(provider))),
        Arc::new(PanickingStorage),
        repository,
        id,
    )
    .await;
}

#[tokio::test]
async fn boundary_steering_can_be_removed_without_dispatch() {
    let (service, provider, _, _) = fixture(ConversationLimits::default());
    let id = id();
    service
        .create(
            id.clone(),
            caller("panel", "create"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    let (release, gate) = oneshot::channel();
    *provider.execution_gate.lock().unwrap() = Some(gate);
    service
        .submit(
            id.clone(),
            caller("panel", "running"),
            "running".into(),
            SubmittedMessage {
                person_words: Vec::new(),
                returns_ask: false,
                follow_up_of: None,
                expected_ask_id: None,
                expected_selection: None,
                sent_from: None,
                voice_grant_id: None,
                uploads: Vec::new(),
                text: "Hello".into(),
                images: Vec::new(),
                files: Vec::new(),
                artifact: None,
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    provider.execution_started.notified().await;
    service
        .submit(
            id.clone(),
            caller("phone", "steer"),
            "steer".into(),
            SubmittedMessage {
                person_words: Vec::new(),
                returns_ask: false,
                follow_up_of: None,
                expected_ask_id: None,
                expected_selection: None,
                sent_from: None,
                voice_grant_id: None,
                uploads: Vec::new(),
                text: "Followup".into(),
                images: Vec::new(),
                files: Vec::new(),
                artifact: None,
            },
            SubmissionMode::Steer,
        )
        .await
        .unwrap();
    assert!(service
        .remove(id.clone(), caller("phone", "remove"), "steer".into())
        .await
        .unwrap());
    let view = service
        .read(id.clone(), caller("panel", "read"))
        .await
        .unwrap();
    assert!(!view.pending.iter().any(|p| p.execution_id == "steer"));
    assert_eq!(
        view.messages
            .iter()
            .find(|m| m.execution_id == "steer")
            .unwrap()
            .status,
        ConversationMessageStatus::Cancelled
    );
    release.send(()).unwrap();
    completed(&service, &id, 1).await;
    assert_eq!(*provider.executions.lock().unwrap(), vec!["running"]);
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn close_then_replay_recovers_without_redispatch_and_new_input_still_works() {
    let (service, provider, _, _) = fixture(ConversationLimits::default());
    let id = id();
    service
        .create(
            id.clone(),
            caller("panel", "create"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    service
        .submit(
            id.clone(),
            caller("panel", "original"),
            "original".into(),
            SubmittedMessage {
                person_words: Vec::new(),
                returns_ask: false,
                follow_up_of: None,
                expected_ask_id: None,
                expected_selection: None,
                sent_from: None,
                voice_grant_id: None,
                uploads: Vec::new(),
                text: "Hello".into(),
                images: Vec::new(),
                files: Vec::new(),
                artifact: None,
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    completed(&service, &id, 1).await;
    service
        .close(id.clone(), caller("panel", "close"))
        .await
        .unwrap();
    let replay = service
        .submit(
            id.clone(),
            caller("panel", "original"),
            "original".into(),
            SubmittedMessage {
                person_words: Vec::new(),
                returns_ask: false,
                follow_up_of: None,
                expected_ask_id: None,
                expected_selection: None,
                sent_from: None,
                voice_grant_id: None,
                uploads: Vec::new(),
                text: "Hello".into(),
                images: Vec::new(),
                files: Vec::new(),
                artifact: None,
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    assert_eq!(replay.disposition, ConversationDisposition::Settled);
    assert_eq!(provider.executions.lock().unwrap().len(), 1);
    let view = service
        .read(id.clone(), caller("phone", "read"))
        .await
        .unwrap();
    assert!(view.pending.is_empty());
    assert_eq!(
        view.messages[0].status,
        ConversationMessageStatus::Completed
    );
    service
        .submit(
            id.clone(),
            caller("phone", "new"),
            "new".into(),
            SubmittedMessage {
                person_words: Vec::new(),
                returns_ask: false,
                follow_up_of: None,
                expected_ask_id: None,
                expected_selection: None,
                sent_from: None,
                voice_grant_id: None,
                uploads: Vec::new(),
                text: "Again".into(),
                images: Vec::new(),
                files: Vec::new(),
                artifact: None,
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    completed(&service, &id, 2).await;
    assert_eq!(provider.executions.lock().unwrap().len(), 2);
    opened(&provider, 2).await;
    service.shutdown().await.unwrap();
}
struct PanicOnDrop;
impl Drop for PanicOnDrop {
    fn drop(&mut self) {
        panic!("panic payload drop")
    }
}
struct HostileStorage;
impl SessionStorage for HostileStorage {
    fn open(&self, _: SessionId) -> StorageFuture<'_, Box<dyn SessionStorageLease>> {
        Box::pin(async { std::panic::panic_any(PanicOnDrop) })
    }
}
#[tokio::test]
async fn hostile_panic_payload_does_not_strand_initialization_waiters() {
    let (_, provider, repository, _) = fixture(ConversationLimits::default());
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(Arc::new(Provider::new(provider))),
            storage: Arc::new(HostileStorage),
            metadata: repository,
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
    )
    .unwrap();
    assert!(matches!(
        tokio::time::timeout(
            std::time::Duration::from_secs(2),
            service.create(
                id(),
                caller("panel", "create"),
                crate::application::RequestedConversation::default()
            )
        )
        .await
        .unwrap(),
        Err(ConversationError::Unavailable)
    ));
    let shutdown = tokio::time::timeout(std::time::Duration::from_secs(2), service.shutdown())
        .await
        .expect("shutdown reports hostile panic ownership without hanging");
    assert!(matches!(shutdown, Err(ConversationError::Retirement(_))));
}

#[tokio::test]
async fn a_context_only_fingerprint_change_opens_fresh_and_keeps_the_conversation() {
    let (service, provider, repository, storage) = fixture(ConversationLimits::default());
    let id = id();
    repository.records.lock().unwrap().insert(
        id.clone(),
        Conversation::new(
            id.clone(),
            Creation::new(
                nessa_auth::domain::Owner::person(
                    OrganizationId::new("org").unwrap(),
                    PrincipalId::new("person").unwrap(),
                ),
                PrincipalId::new("person").unwrap(),
                "panel".into(),
                "create".into(),
                1_700_000_000_123,
            )
            .unwrap(),
            AgentId::CLAUDE,
            ConversationModelId::new("test").unwrap(),
            ConversationApprovalMode::Ask,
        ),
    );
    let session_id = SessionId::new(id.to_string()).unwrap();
    let lease = storage.open(session_id.clone()).await.unwrap();
    let saved = SessionSnapshot {
        model_change: None,
        current_configuration: None,
        id: session_id.clone(),
        provider: ProviderIdentity::new("gateway-test", "test", "previous-config").unwrap(),
        provider_context: ProviderContext::recorded_after(
            ExecutionSessionId::new("retained-context").unwrap(),
            0,
        ),
        queue_history: vec![],
        invocations: vec![],
        lease: None,
        handoffs: Vec::new(),
        plan: None,
        earlier_plans: Vec::new(),
        turn_outcomes: Vec::new(),
        posts: None,
        notes: Vec::new(),
    };
    lease
        .save_changes(
            lease.load().await.unwrap().binding().clone(),
            vec![SessionSaveUnit::new(vec![SessionChange::Opened {
                id: saved.id.clone(),
                provider: saved.provider.clone(),
                context: saved.provider_context.clone(),
            }])
            .unwrap()],
        )
        .await
        .unwrap();
    drop(lease);
    // Same provider and model, a different context fingerprint. The saved
    // native session is not resumed; a new one is opened and recorded with
    // the fingerprint that opened it. The conversation itself stays.
    service
        .read(id.clone(), caller("panel", "read"))
        .await
        .unwrap();
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), 1);
    let opened = provider.provider_opens.lock().unwrap().clone();
    assert_eq!(opened.len(), 1);
    assert_eq!(opened[0].1, None);
    // The attached agent holds the storage lease, so the saved identity is
    // read without taking it.
    let saved = storage
        .read_committed(session_id.clone())
        .await
        .unwrap()
        .unwrap()
        .snapshot()
        .unwrap()
        .clone();
    assert_eq!(saved.provider_context.recorded(), Some(&opened[0].0));
    assert_ne!(
        saved.provider_context.recorded().unwrap().as_str(),
        "retained-context"
    );
    assert_eq!(
        saved.provider,
        ProviderIdentity::new("gateway-test", "test", "test").unwrap()
    );
    service
        .read(id.clone(), caller("panel", "read-again"))
        .await
        .unwrap();
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), 1);
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn desktop_quit_keeps_gateway_admission_open() {
    let (service, _, _, _) = fixture(ConversationLimits::default());
    let first = id();
    service
        .create(
            first,
            caller("panel", "create-first"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    service.stop_active_agents().await.unwrap();
    let next = id();
    service
        .create(
            next.clone(),
            caller("panel", "create-next"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    service
        .submit(
            next.clone(),
            caller("panel", "submit-next"),
            "next".into(),
            SubmittedMessage {
                person_words: Vec::new(),
                returns_ask: false,
                follow_up_of: None,
                expected_ask_id: None,
                expected_selection: None,
                sent_from: None,
                voice_grant_id: None,
                uploads: Vec::new(),
                text: "Hello".into(),
                images: Vec::new(),
                files: Vec::new(),
                artifact: None,
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    completed(&service, &next, 1).await;
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_conversation_runs_on_the_agent_it_was_created_on_and_not_on_the_default() {
    // Two agents configured, the default being the one the conversation was not
    // created on. What proves the record decided is which process was opened.
    let claude = Arc::new(ProviderFactory::default());
    let codex = Arc::new(ProviderFactory::default());
    let repository = Arc::new(MemoryRepository::default());
    let storage = Arc::new(InMemoryStorage::new());
    // Claude is the default, so a creation naming nothing would go to it.
    let both = || {
        ConversationAgents::new(
            HashMap::from([
                (
                    AgentId::CLAUDE,
                    ConversationAgent {
                workspace: None,
                        provider: Arc::new(Provider::new(claude.clone())),
                        execution_audit: Arc::new(crate::conversation_test_support::AcceptingAudit),
                        reserved_output_tokens: 4096,
                        readiness: None,
                        sandbox: nessa_agent_domain::agent_execution::leases::SandboxProfiles::HARNESS_DEFAULT,
                    },
                ),
                (
                    AgentId::CODEX,
                    ConversationAgent {
                workspace: None,
                        provider: Arc::new(Provider::new(codex.clone())),
                        execution_audit: Arc::new(crate::conversation_test_support::AcceptingAudit),
                        reserved_output_tokens: 4096,
                        readiness: None,
                        sandbox: nessa_agent_domain::agent_execution::leases::SandboxProfiles::HARNESS_DEFAULT,
                    },
                ),
            ]),
            AgentId::CLAUDE,
        )
        .unwrap()
    };
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: both(),
            storage: storage.clone(),
            metadata: repository.clone(),
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
    )
    .unwrap();
    let id = ConversationId::new(&uuid::Uuid::new_v4().to_string()).unwrap();
    service
        .create(
            id.clone(),
            caller("panel", "create"),
            crate::application::RequestedConversation {
                channel: None,
                agent: Some(RequestedAgent::Known(AgentId::CODEX)),
                model: None,
                approval_mode: None,
                environment: None,
                begun_by: None,
                fork: false,
                effort: None,
            },
        )
        .await
        .unwrap();
    opened(&codex, 1).await;
    assert_eq!(claude.open_calls.load(Ordering::SeqCst), 0);
    assert_eq!(
        repository.records.lock().unwrap()[&id].agent(),
        Some(AgentId::CODEX)
    );

    // Reopened after a restart, still on Codex, although a creation that names
    // nothing would start on Claude.
    service.shutdown().await.unwrap();
    drop(service);
    tokio::task::yield_now().await;
    let restarted = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: both(),
            storage,
            metadata: repository,
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
    )
    .unwrap();
    restarted
        .create(
            id.clone(),
            caller("panel", "reopen"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    opened(&codex, 2).await;
    assert_eq!(claude.open_calls.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn a_conversation_whose_own_agent_is_gone_is_refused_without_taking_its_storage() {
    // The other side of the record deciding: an operator drops an agent from the
    // configuration and restarts, and every conversation created on it is now
    // unopenable. It must say so as a refusal nobody should retry, and it must
    // not take the exclusive storage lease to find that out — the answer is the
    // same on every attempt and leasing is what a reopen that could work does.
    let codex = Arc::new(ProviderFactory::default());
    let claude = Arc::new(ProviderFactory::default());
    let repository = Arc::new(MemoryRepository::default());
    let storage = Arc::new(InMemoryStorage::new());
    let agent = |id, factory: &Arc<ProviderFactory>| {
        (
            id,
            ConversationAgent {
                workspace: None,
                provider: Arc::new(Provider::new(factory.clone())) as Arc<dyn AgentProvider>,
                execution_audit: Arc::new(crate::conversation_test_support::AcceptingAudit),
                reserved_output_tokens: 4096,
                readiness: None,
                sandbox:
                    nessa_agent_domain::agent_execution::leases::SandboxProfiles::HARNESS_DEFAULT,
            },
        )
    };
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: ConversationAgents::new(
                HashMap::from([
                    agent(AgentId::CLAUDE, &claude),
                    agent(AgentId::CODEX, &codex),
                ]),
                AgentId::CLAUDE,
            )
            .unwrap(),
            storage: storage.clone(),
            metadata: repository.clone(),
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
    )
    .unwrap();
    let id = ConversationId::new(&uuid::Uuid::new_v4().to_string()).unwrap();
    service
        .create(
            id.clone(),
            caller("panel", "create"),
            crate::application::RequestedConversation {
                channel: None,
                agent: Some(RequestedAgent::Known(AgentId::CODEX)),
                model: None,
                approval_mode: None,
                environment: None,
                begun_by: None,
                fork: false,
                effort: None,
            },
        )
        .await
        .unwrap();
    service.shutdown().await.unwrap();
    drop(service);
    tokio::task::yield_now().await;

    // Restarted with Codex no longer configured at all.
    let without_codex = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: ConversationAgents::new(
                HashMap::from([agent(AgentId::CLAUDE, &claude)]),
                AgentId::CLAUDE,
            )
            .unwrap(),
            storage: storage.clone(),
            metadata: repository,
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
    )
    .unwrap();
    assert!(matches!(
        without_codex
            .create(
                id.clone(),
                caller("panel", "reopen"),
                crate::application::RequestedConversation::default()
            )
            .await,
        Err(ConversationError::AgentNotConfigured)
    ));
    // Never opened on the agent that is still here, and never opened at all.
    assert_eq!(claude.open_calls.load(Ordering::SeqCst), 0);
    opened(&codex, 1).await;
}

#[tokio::test]
async fn a_conversation_refused_for_its_missing_agent_does_not_keep_the_slot_it_was_given() {
    // The same operator, one step further on. Every panel tab for the dropped
    // agent is read once on reconnect, and each of those reads is refused
    // instantly, having acquired nothing: no lease, no provider, nothing to
    // clean up. A refusal like that must give its `max_conversations` slot
    // back, or the panel's own reconnect exhausts the server — at the default
    // limit, thirty-two dead tabs and no new conversation can be created on the
    // agent that is still configured.
    //
    // "Do not retry this" and "this attempt still owns something" were one flag
    // when that was true of every permanent failure. It is not true of this one.
    let codex = Arc::new(ProviderFactory::default());
    let claude = Arc::new(ProviderFactory::default());
    let repository = Arc::new(MemoryRepository::default());
    let storage = Arc::new(InMemoryStorage::new());
    let agent = |id, factory: &Arc<ProviderFactory>| {
        (
            id,
            ConversationAgent {
                workspace: None,
                provider: Arc::new(Provider::new(factory.clone())) as Arc<dyn AgentProvider>,
                execution_audit: Arc::new(crate::conversation_test_support::AcceptingAudit),
                reserved_output_tokens: 4096,
                readiness: None,
                sandbox:
                    nessa_agent_domain::agent_execution::leases::SandboxProfiles::HARNESS_DEFAULT,
            },
        )
    };
    // One slot, so the leak is one refusal away rather than thirty-two.
    let limits = ConversationLimits {
        max_conversations: 1,
        ..ConversationLimits::default()
    };
    let stranded = ConversationId::new(&uuid::Uuid::new_v4().to_string()).unwrap();
    {
        let service = ConversationService::new(
            ConversationDependencies {
                input_files: None,
                access_policy: crate::conversation_test_support::access_policy(),
                agents: ConversationAgents::new(
                    HashMap::from([
                        agent(AgentId::CLAUDE, &claude),
                        agent(AgentId::CODEX, &codex),
                    ]),
                    AgentId::CLAUDE,
                )
                .unwrap(),
                storage: storage.clone(),
                metadata: repository.clone(),
                mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

                creation_audit: Arc::new(AcceptingCreationAudit),
                file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
                turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
                attachments: None,
                summaries: Arc::new(MemorySummaries::default()),
                listing: Arc::new(Unlisted),
                deletion_audit: Arc::new(AcceptingDeletionAudit),
                provider_sessions: ProviderSessionErasers::default(),
                deletion_budgets: DELETION_BUDGETS,
                message_commit_clock: Arc::new(
                    nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
                ),
                clock: Arc::new(TestClock),
                environment: crate::infrastructure::in_process_environment().into(),
            },
            limits,
            None,
        )
        .unwrap();
        service
            .create(
                stranded.clone(),
                caller("panel", "create"),
                crate::application::RequestedConversation {
                    channel: None,
                    agent: Some(RequestedAgent::Known(AgentId::CODEX)),
                    model: None,
                    approval_mode: None,
                    environment: None,
                    begun_by: None,
                    fork: false,
                    effort: None,
                },
            )
            .await
            .unwrap();
        service.shutdown().await.unwrap();
    }
    tokio::task::yield_now().await;

    let without_codex = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: ConversationAgents::new(
                HashMap::from([agent(AgentId::CLAUDE, &claude)]),
                AgentId::CLAUDE,
            )
            .unwrap(),
            storage,
            metadata: repository,
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        limits,
        None,
    )
    .unwrap();
    for _ in 0..2 {
        let view = without_codex
            .read(stranded.clone(), caller("panel", "reopen"))
            .await
            .unwrap();
        assert_eq!(
            view.lifecycle.phase,
            nessa_session_view::view::ConversationLifecyclePhase::Absent
        );
    }
    assert!(matches!(
        without_codex
            .submit(
                stranded,
                caller("panel", "send"),
                "refused-send".into(),
                SubmittedMessage {
                    text: "still here?".into(),
                    ..Default::default()
                },
                SubmissionMode::Queue,
            )
            .await,
        Err(ConversationError::AgentNotConfigured)
    ));
    // And the one slot is still free for the agent that is still here.
    let fresh = ConversationId::new(&uuid::Uuid::new_v4().to_string()).unwrap();
    assert!(
        without_codex
            .create(
                fresh,
                caller("panel", "create"),
                crate::application::RequestedConversation::default()
            )
            .await
            .is_ok(),
        "a refusal that acquired nothing still held its slot",
    );
}

#[tokio::test]
async fn a_conversation_this_build_cannot_open_is_refused_before_its_storage_is_leased() {
    // Held by someone else, this conversation's storage would answer `Busy` to
    // anyone who opened it. So a refusal that still says `AgentNotConfigured` is
    // proof the agent was settled first — and that a conversation no build here
    // can open stops taking and dropping an exclusive lease on every attempt.
    let claude = Arc::new(ProviderFactory::default());
    let codex = Arc::new(ProviderFactory::default());
    let repository = Arc::new(MemoryRepository::default());
    let storage = Arc::new(InMemoryStorage::new());
    let agent = |id, factory: &Arc<ProviderFactory>| {
        (
            id,
            ConversationAgent {
                workspace: None,
                provider: Arc::new(Provider::new(factory.clone())) as Arc<dyn AgentProvider>,
                execution_audit: Arc::new(crate::conversation_test_support::AcceptingAudit),
                reserved_output_tokens: 4096,
                readiness: None,
                sandbox:
                    nessa_agent_domain::agent_execution::leases::SandboxProfiles::HARNESS_DEFAULT,
            },
        )
    };
    let id = ConversationId::new(&uuid::Uuid::new_v4().to_string()).unwrap();
    {
        let service = ConversationService::new(
            ConversationDependencies {
                input_files: None,
                access_policy: crate::conversation_test_support::access_policy(),
                agents: ConversationAgents::new(
                    HashMap::from([
                        agent(AgentId::CLAUDE, &claude),
                        agent(AgentId::CODEX, &codex),
                    ]),
                    AgentId::CLAUDE,
                )
                .unwrap(),
                storage: storage.clone(),
                metadata: repository.clone(),
                mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

                creation_audit: Arc::new(AcceptingCreationAudit),
                file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
                turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
                attachments: None,
                summaries: Arc::new(MemorySummaries::default()),
                listing: Arc::new(Unlisted),
                deletion_audit: Arc::new(AcceptingDeletionAudit),
                provider_sessions: ProviderSessionErasers::default(),
                deletion_budgets: DELETION_BUDGETS,
                message_commit_clock: Arc::new(
                    nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
                ),
                clock: Arc::new(TestClock),
                environment: crate::infrastructure::in_process_environment().into(),
            },
            ConversationLimits::default(),
            None,
        )
        .unwrap();
        service
            .create(
                id.clone(),
                caller("panel", "create"),
                crate::application::RequestedConversation {
                    channel: None,
                    agent: Some(RequestedAgent::Known(AgentId::CODEX)),
                    model: None,
                    approval_mode: None,
                    environment: None,
                    begun_by: None,
                    fork: false,
                    effort: None,
                },
            )
            .await
            .unwrap();
        service.shutdown().await.unwrap();
    }
    tokio::task::yield_now().await;

    // Somebody else is holding this conversation's storage.
    let held = storage
        .open(SessionId::new(id.to_string()).unwrap())
        .await
        .unwrap();

    let without_codex = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: ConversationAgents::new(
                HashMap::from([agent(AgentId::CLAUDE, &claude)]),
                AgentId::CLAUDE,
            )
            .unwrap(),
            storage: storage.clone(),
            metadata: repository,
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
    )
    .unwrap();
    let refusal = without_codex
        .create(
            id.clone(),
            caller("panel", "reopen"),
            crate::application::RequestedConversation::default(),
        )
        .await;
    assert!(
        matches!(refusal, Err(ConversationError::AgentNotConfigured)),
        "the agent must be settled before the storage lease is asked for, got {refusal:?}"
    );
    drop(held);
}

#[tokio::test]
async fn an_agent_this_server_cannot_start_is_refused_before_anything_is_written() {
    let (service, provider, repository, _) = fixture(ConversationLimits::default());
    let id = ConversationId::new(&uuid::Uuid::new_v4().to_string()).unwrap();
    assert!(matches!(
        service
            .create(
                id.clone(),
                caller("panel", "create"),
                crate::application::RequestedConversation {
                    channel: None,
                    agent: Some(RequestedAgent::Known(AgentId::CODEX)),
                    model: None,
                    approval_mode: None,
                    environment: None,
                    begun_by: None,
                    fork: false,
                    effort: None,
                }
            )
            .await,
        Err(ConversationError::AgentNotConfigured)
    ));
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), 0);
    assert!(!repository.records.lock().unwrap().contains_key(&id));
}

#[tokio::test]
async fn reopening_is_never_refused_over_an_agent_that_conversation_does_not_need() {
    // The panel sends the agent it remembers on every creation, reopens
    // included. A conversation already on record runs on the agent it was
    // created with, so a remembered choice this server can no longer start is
    // nothing to do with it.
    let (service, provider, _, _) = fixture(ConversationLimits::default());
    let id = id();
    service
        .create(
            id.clone(),
            caller("panel", "create"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    service
        .create(
            id.clone(),
            caller("panel", "reopen"),
            crate::application::RequestedConversation {
                channel: None,
                agent: Some(RequestedAgent::Known(AgentId::CODEX)),
                model: None,
                approval_mode: None,
                environment: None,
                begun_by: None,
                fork: false,
                effort: None,
            },
        )
        .await
        .unwrap();
    opened(&provider, 1).await;
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_name_this_build_knows_nothing_about_refuses_a_creation_and_not_a_reopen() {
    // The same rule one step further out. The host keeps whatever name setup
    // wrote, on purpose — throwing away an unfamiliar one would throw away a
    // choice somebody made — so a name from another build, or from one this
    // machine was rolled back from, reaches every creation the panel sends.
    // Refused where it was parsed, that failed every send, close, reorder and
    // permission answer in every existing conversation, none of which needs the
    // name at all.
    let (service, provider, _, _) = fixture(ConversationLimits::default());
    let existing = id();
    let fresh = id();
    service
        .create(
            existing.clone(),
            caller("panel", "create"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    service
        .create(
            existing,
            caller("panel", "reopen"),
            crate::application::RequestedConversation {
                channel: None,
                agent: Some(RequestedAgent::Unknown),
                model: None,
                approval_mode: None,
                environment: None,
                begun_by: None,
                fork: false,
                effort: None,
            },
        )
        .await
        .unwrap();
    opened(&provider, 1).await;

    // A conversation that does not exist yet has nothing else to be run on, so
    // the name is refused there — and as the misspelling it is, not as a fact
    // about what this installation has configured.
    assert!(matches!(
        service
            .create(
                fresh,
                caller("panel", "create-unknown"),
                crate::application::RequestedConversation {
                    channel: None,
                    agent: Some(RequestedAgent::Unknown),
                    model: None,
                    approval_mode: None,
                    environment: None,
                    begun_by: None,
                    fork: false,
                    effort: None,
                },
            )
            .await,
        Err(ConversationError::InvalidInput)
    ));
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_caller_context_too_damaged_to_record_is_refused_on_a_reopen_too() {
    // A reopen builds no conversation — it writes this caller's surface and
    // action into the reopen's own audit record instead. `ActionContext`
    // refuses a blank and bounds the length; it allows control characters,
    // which the conversation entity does not. So the same context was refused
    // for a new conversation and accepted for a reopen, where it landed
    // unvalidated in a durable `correlation_id`.
    //
    // Built on a recording audit rather than the fixture's accepting one,
    // because the refusal is not the whole claim. A check that sat after the
    // reopen's own `record` would still answer `InvalidInput`, and would have
    // handed the damaged context to the audit port on the way — refused, and
    // written down anyway. Only the port can say which happened.
    let (_, provider, repository, storage) = fixture(ConversationLimits::default());
    let audit = Arc::new(RecordingCreationAudit {
        records: Mutex::new(Vec::new()),
        reject: false,
        started: Notify::new(),
        gate: Mutex::new(None),
    });
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(Arc::new(Provider::new(provider.clone()))),
            storage,
            metadata: repository,
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: audit.clone(),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
    )
    .unwrap();
    let existing = id();
    let fresh = id();
    service
        .create(
            existing.clone(),
            caller("panel", "create"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    // Whatever an accepted creation writes is the baseline; the claim is that a
    // refused caller adds nothing to it.
    let before = audit.records.lock().unwrap().len();
    let wiped = "reopen\u{0}\u{1b}[2Jwiped";
    assert!(matches!(
        service
            .create(
                existing,
                caller("panel", wiped),
                crate::application::RequestedConversation::default()
            )
            .await,
        Err(ConversationError::InvalidInput)
    ));
    // Refused before anything was reopened, so the record never existed to be
    // written: the same answer this context gets for a new conversation.
    opened(&provider, 1).await;
    assert!(matches!(
        service
            .create(
                fresh,
                caller("panel", wiped),
                crate::application::RequestedConversation::default()
            )
            .await,
        Err(ConversationError::InvalidInput)
    ));
    // The evidence the finding was actually about: prior evidence unchanged,
    // and nothing of this caller's written down. Only the first creation's
    // record is there, and no correlation id carries what it sent.
    {
        let records = audit.records.lock().unwrap();
        assert_eq!(
            records.len(),
            before,
            "a refused caller reached the audit port"
        );
        assert!(
            !records
                .iter()
                .any(|record| record.correlation_id.contains('\u{0}')),
            "a control character was written into durable correlation evidence"
        );
    }
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_caller_context_too_damaged_to_record_is_refused_by_every_command() {
    // The rule belongs to the attribution, not to one command. Every command on
    // this service writes the caller's surface and action into a durable record
    // — the execution audit carries the action as `requestId` — so a context
    // that cannot be written down honestly is refused wherever it arrives, not
    // only where a conversation happens to be constructed.
    //
    // `submit` and `close` stand for the rest: they share the one function that
    // builds the attribution, so a command that stopped asking would have to
    // stop calling it.
    let (service, _, _, _) = fixture(ConversationLimits::default());
    let id = id();
    service
        .create(
            id.clone(),
            caller("panel", "create"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    let wiped = "send\u{0}\u{1b}[2Jwiped";
    assert!(matches!(
        service
            .submit(
                id.clone(),
                caller("panel", wiped),
                "execution".into(),
                SubmittedMessage {
                    person_words: Vec::new(),
                    returns_ask: false,
                    follow_up_of: None,
                    expected_ask_id: None,
                    expected_selection: None,
                    sent_from: None,
                    voice_grant_id: None,
                    uploads: Vec::new(),
                    text: "Hello".into(),
                    images: Vec::new(),
                    files: Vec::new(),
                    artifact: None,
                },
                SubmissionMode::Queue,
            )
            .await,
        Err(ConversationError::InvalidInput)
    ));
    assert!(matches!(
        service.close(id.clone(), caller("panel", wiped)).await,
        Err(ConversationError::InvalidInput)
    ));
    // And an ordinary context still gets through both, so the rule refuses the
    // damage rather than the command.
    service
        .submit(
            id.clone(),
            caller("panel", "send"),
            "execution".into(),
            SubmittedMessage {
                person_words: Vec::new(),
                returns_ask: false,
                follow_up_of: None,
                expected_ask_id: None,
                expected_selection: None,
                sent_from: None,
                voice_grant_id: None,
                uploads: Vec::new(),
                text: "Hello".into(),
                images: Vec::new(),
                files: Vec::new(),
                artifact: None,
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    completed(&service, &id, 1).await;
    service.close(id, caller("panel", "close")).await.unwrap();
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_default_agent_nobody_configured_is_refused_before_any_conversation_exists() {
    // The pairing is the invariant, not either half of it. A default that is not
    // among the configured agents would accept a creation naming nothing and
    // then have nothing to open it with — at which point the conversation is
    // already on disk.
    let factory = Arc::new(ProviderFactory::default());
    let configured = || {
        HashMap::from([(
            AgentId::CLAUDE,
            ConversationAgent {
                workspace: None,
                provider: Arc::new(Provider::new(factory.clone())) as Arc<dyn AgentProvider>,
                execution_audit: Arc::new(crate::conversation_test_support::AcceptingAudit),
                reserved_output_tokens: 4096,
                readiness: None,
                sandbox:
                    nessa_agent_domain::agent_execution::leases::SandboxProfiles::HARNESS_DEFAULT,
            },
        )])
    };
    assert!(matches!(
        ConversationAgents::new(configured(), AgentId::CODEX),
        Err(ConversationError::InvalidInput)
    ));
    assert!(ConversationAgents::new(configured(), AgentId::CLAUDE).is_ok());

    // An agent that reserves no output at all is refused for its own reason: a
    // submission would be admitted against a budget with nothing left in it.
    let nothing_reserved = HashMap::from([(
        AgentId::CLAUDE,
        ConversationAgent {
            workspace: None,
            provider: Arc::new(Provider::new(factory.clone())) as Arc<dyn AgentProvider>,
            execution_audit: Arc::new(crate::conversation_test_support::AcceptingAudit),
            reserved_output_tokens: 0,
            readiness: None,
            sandbox: nessa_agent_domain::agent_execution::leases::SandboxProfiles::HARNESS_DEFAULT,
        },
    )]);
    assert!(matches!(
        ConversationAgents::new(nothing_reserved, AgentId::CLAUDE),
        Err(ConversationError::InvalidInput)
    ));
}

/// A conversation waits for its own agent's runtime to be prepared, and for no
/// other agent's.
///
/// The scan being paid for belongs to the runtime this conversation is about to
/// launch. One readiness for the whole server would have a Codex conversation
/// park behind Claude's 199 MB binary being scanned — work it gains nothing
/// from, on the very first message, which is the failure preparation exists to
/// prevent rather than to relocate.
#[tokio::test]
async fn a_conversation_waits_for_its_own_agent_and_not_for_another() {
    let (_, claude, repository, storage) = fixture(ConversationLimits::default());
    let codex = Arc::new(ProviderFactory::default());
    // Never released: Claude's runtime is still being scanned for the whole of
    // this test.
    let (_release, gate) = oneshot::channel();
    let claude_readiness = Arc::new(GatedReadiness {
        release: Mutex::new(Some(gate)),
        waited: AtomicBool::new(false),
    });
    let service = ConversationService::new(
        ConversationDependencies {
 input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: ConversationAgents::new(
                HashMap::from([
                    (
                        AgentId::CLAUDE,
                        ConversationAgent {
                workspace: None,
                            provider: Arc::new(Provider::new(claude.clone())),
                            execution_audit: Arc::new(
                                crate::conversation_test_support::AcceptingAudit,
                            ),
                            reserved_output_tokens: 4096,
                            readiness: Some(claude_readiness.clone()),
                            sandbox: nessa_agent_domain::agent_execution::leases::SandboxProfiles::HARNESS_DEFAULT,
                        },
                    ),
                    (
                        AgentId::CODEX,
                        ConversationAgent {
                workspace: None,
                            provider: Arc::new(Provider::new(codex.clone())),
                            execution_audit: Arc::new(
                                crate::conversation_test_support::AcceptingAudit,
                            ),
                            reserved_output_tokens: 4096,
                            readiness: None,
                            sandbox: nessa_agent_domain::agent_execution::leases::SandboxProfiles::HARNESS_DEFAULT,
                        },
                    ),
                ]),
                AgentId::CLAUDE,
            )
            .expect("the default is among the configured agents"),
            storage,
            metadata: repository,
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
    )
    .unwrap();

    // Well inside any budget, so passing is this returning rather than a
    // timeout expiring and reporting success by another name.
    tokio::time::timeout(
        std::time::Duration::from_secs(3),
        service.create(
            id(),
            caller("panel", "first"),
            crate::application::RequestedConversation {
                channel: None,
                agent: Some(RequestedAgent::Known(AgentId::CODEX)),
                model: None,
                approval_mode: None,
                environment: None,
                begun_by: None,
                fork: false,
                effort: None,
            },
        ),
    )
    .await
    .expect("a Codex conversation must not wait for Claude's runtime")
    .expect("the conversation opens");
    opened(&codex, 1).await;
    // Claude's preparation was neither joined nor started by a conversation
    // that runs on something else.
    assert!(!claude_readiness.waited.load(Ordering::SeqCst));
    assert_eq!(claude.open_calls.load(Ordering::SeqCst), 0);
    service.shutdown().await.unwrap();
}

struct SubstitutedCommittedStorage {
    inner: Arc<InMemoryStorage>,
    substitute: AtomicBool,
}
impl SessionStorage for SubstitutedCommittedStorage {
    fn open(&self, id: SessionId) -> StorageFuture<'_, Box<dyn SessionStorageLease>> {
        self.inner.open(id)
    }
    fn open_existing(
        &self,
        id: SessionId,
    ) -> StorageFuture<'_, Option<Box<dyn SessionStorageLease>>> {
        self.inner.open_existing(id)
    }
    fn read_committed(&self, id: SessionId) -> StorageFuture<'_, Option<CommittedSession>> {
        Box::pin(async move {
            if self.substitute.load(Ordering::SeqCst) {
                Ok(Some(CommittedSession::new(
                    SessionId::new("another-session").unwrap(),
                    "foreign-incarnation".into(),
                    0,
                    0,
                    0,
                    None,
                    CommittedStatus::new(
                        CommittedCompleteness::CompleteEmpty,
                        CommittedFreshness::Current,
                    ),
                )?))
            } else {
                self.inner.read_committed(id).await
            }
        })
    }
}
#[tokio::test]
async fn custom_committed_adapter_cannot_substitute_requested_session_or_destroy_prior_view() {
    let (_, provider, repository, storage) = fixture(ConversationLimits::default());
    let storage = Arc::new(SubstitutedCommittedStorage {
        inner: storage,
        substitute: AtomicBool::new(false),
    });
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(Arc::new(Provider::new(provider))),
            storage: storage.clone(),
            metadata: repository,
            mode_audit: Arc::new(AcceptingModeAudit),
            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(RuntimeMessageCommitClock::new()),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
    )
    .unwrap();
    let id = id();
    service
        .create(
            id.clone(),
            caller("panel", "create"),
            RequestedConversation::default(),
        )
        .await
        .unwrap();
    let before = service
        .read(id.clone(), caller("panel", "read-before"))
        .await
        .unwrap();
    storage.substitute.store(true, Ordering::SeqCst);
    assert!(matches!(
        service
            .read(id.clone(), caller("panel", "read-foreign"))
            .await,
        Err(ConversationError::Storage(StorageError::IdentityMismatch))
    ));
    storage.substitute.store(false, Ordering::SeqCst);
    let after = service
        .read(id, caller("panel", "read-after"))
        .await
        .unwrap();
    assert_eq!(
        serde_json::to_value(before).unwrap(),
        serde_json::to_value(after).unwrap()
    );
    service.shutdown().await.unwrap();
}

/// A committed read that has taken none of the records yet the first time it
/// is asked, as one read of a long history stops at its bound.
struct ShortFirstRead {
    inner: Arc<InMemoryStorage>,
    short: AtomicBool,
}
impl SessionStorage for ShortFirstRead {
    fn open(&self, id: SessionId) -> StorageFuture<'_, Box<dyn SessionStorageLease>> {
        self.inner.open(id)
    }
    fn open_existing(
        &self,
        id: SessionId,
    ) -> StorageFuture<'_, Option<Box<dyn SessionStorageLease>>> {
        self.inner.open_existing(id)
    }
    fn read_committed(&self, id: SessionId) -> StorageFuture<'_, Option<CommittedSession>> {
        Box::pin(async move {
            if self.short.swap(false, Ordering::SeqCst) {
                Ok(Some(CommittedSession::new(
                    id,
                    "short".into(),
                    0,
                    0,
                    5,
                    None,
                    CommittedStatus::new(
                        CommittedCompleteness::NotLoaded,
                        CommittedFreshness::Stale,
                    ),
                )?))
            } else {
                self.inner.read_committed(id).await
            }
        })
    }
}
#[tokio::test]
async fn a_note_past_where_one_committed_read_stops_is_still_found() {
    let (_, provider, repository, storage) = fixture(ConversationLimits::default());
    let storage = Arc::new(ShortFirstRead {
        inner: storage,
        short: AtomicBool::new(false),
    });
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(Arc::new(Provider::new(provider))),
            storage: storage.clone(),
            metadata: repository,
            mode_audit: Arc::new(AcceptingModeAudit),
            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(RuntimeMessageCommitClock::new()),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
    )
    .unwrap();
    let id = id();
    service
        .create(
            id.clone(),
            caller("panel", "create"),
            RequestedConversation::default(),
        )
        .await
        .unwrap();
    service
        .leave_note(
            id.clone(),
            caller("panel", "note"),
            nessa_agent_domain::agent_execution::executions::Initiator::Owner,
            "a note".into(),
            nessa_agent_ports::agent_execution::sessions::NoteDelivery::NextTurn,
        )
        .await
        .unwrap();
    storage.short.store(true, Ordering::SeqCst);
    let status = service
        .note_status(id, caller("panel", "note"))
        .await
        .unwrap();
    assert!(
        !storage.short.load(Ordering::SeqCst),
        "the short read was met"
    );
    assert!(
        status.is_some(),
        "the saved note is found past the short read"
    );
    service.shutdown().await.unwrap();
}

/// Two granted peers that reuse one request id each keep their own note.
/// Opening the conversation uses the grantor. The note records the peer.
#[tokio::test]
async fn two_peers_keep_separate_notes_under_one_request_id() {
    use nessa_agent_domain::agent_execution::executions::Initiator;
    use nessa_agent_ports::agent_execution::sessions::NoteDelivery;
    let (_, provider, repository, storage) = fixture(ConversationLimits::default());
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(Arc::new(Provider::new(provider))),
            storage,
            metadata: repository,
            mode_audit: Arc::new(AcceptingModeAudit),
            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(RuntimeMessageCommitClock::new()),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
    )
    .unwrap();
    let id = id();
    service
        .create(
            id.clone(),
            caller("panel", "create"),
            RequestedConversation::default(),
        )
        .await
        .unwrap();
    let owner = caller("panel", "same");
    let mut first = owner.clone();
    first.principal_id = PrincipalId::new("gateway:one").unwrap();
    let mut second = owner.clone();
    second.principal_id = PrincipalId::new("gateway:two").unwrap();
    service
        .leave_attributed_note(
            id.clone(),
            owner.clone(),
            first.actor().unwrap(),
            Initiator::Owner,
            "from one".into(),
            NoteDelivery::RecordOnly,
        )
        .await
        .unwrap();
    service
        .leave_attributed_note(
            id.clone(),
            owner.clone(),
            second.actor().unwrap(),
            Initiator::Owner,
            "from two".into(),
            NoteDelivery::RecordOnly,
        )
        .await
        .unwrap();
    let one = service
        .note_status_of(id.clone(), owner.clone(), &first.principal_id)
        .await
        .unwrap()
        .unwrap();
    let two = service
        .note_status_of(id, owner, &second.principal_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(one.0.text.as_str(), "from one");
    assert_eq!(one.0.actor.principal_id(), "gateway:one");
    assert_eq!(two.0.text.as_str(), "from two");
    assert_eq!(two.0.actor.principal_id(), "gateway:two");
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn committed_reads_recheck_tombstone_after_title_lookup() {
    for pending_mode in [false, true] {
        let provider = Arc::new(ProviderFactory::default());
        let records = Arc::new(MemoryRepository::default());
        let summaries = Arc::new(MemorySummaries::default());
        let mode_audit = Arc::new(RecordingModeAudit::default());
        let service = ConversationService::new(
            ConversationDependencies {
                input_files: None,
                access_policy: crate::conversation_test_support::access_policy(),
                agents: mode_agents(provider, Arc::new(RecordingModeExecutionAudit::default())),
                storage: Arc::new(InMemoryStorage::new()),
                metadata: records.clone(),
                mode_audit: mode_audit.clone(),
                creation_audit: Arc::new(AcceptingCreationAudit),
                file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
                turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
                attachments: None,
                summaries: summaries.clone(),
                listing: Arc::new(Unlisted),
                deletion_audit: Arc::new(AcceptingDeletionAudit),
                provider_sessions: ProviderSessionErasers::default(),
                deletion_budgets: DELETION_BUDGETS,
                message_commit_clock: Arc::new(RuntimeMessageCommitClock::new()),
                clock: Arc::new(TestClock),
                environment: crate::infrastructure::in_process_environment().into(),
            },
            ConversationLimits::default(),
            None,
        )
        .unwrap();
        let id = id();
        service
            .create(
                id.clone(),
                caller("panel", "create-read-race"),
                RequestedConversation::default(),
            )
            .await
            .unwrap();
        service
            .read(id.clone(), caller("panel", "load-read-race"))
            .await
            .unwrap();
        if pending_mode {
            mode_audit
                .fail_application_once
                .store(true, Ordering::SeqCst);
            mode_audit.refuse_recovery.store(true, Ordering::SeqCst);
            assert!(matches!(
                service
                    .set_approval_mode(
                        id.clone(),
                        caller("panel", "mode-race"),
                        ConversationApprovalMode::Auto
                    )
                    .await,
                Err(ConversationError::Audit)
            ));
        }
        let (entered, waiting) = oneshot::channel();
        let (release, held) = oneshot::channel();
        *summaries.load_gate.lock().unwrap() = Some((entered, held));
        let reading = tokio::spawn({
            let service = service.clone();
            let id = id.clone();
            async move { service.read(id, caller("panel", "held-read")).await }
        });
        tokio::time::timeout(Duration::from_secs(3), waiting)
            .await
            .unwrap()
            .unwrap();
        // Another metadata writer commits the authoritative deletion while the
        // candidate is waiting for its title. The view must never publish it.
        records
            .record_deletion(
                &id,
                ConversationDeletion::new(
                    OrganizationId::new("org").unwrap(),
                    PrincipalId::new("person").unwrap(),
                    "other-gateway".into(),
                    "delete-race".into(),
                    1_700_000_000_123,
                )
                .unwrap(),
            )
            .await
            .unwrap();
        release.send(()).unwrap();
        assert!(matches!(
            reading.await.unwrap(),
            Err(ConversationError::Deleted)
        ));
        service.shutdown().await.unwrap();
    }
}

struct BudgetCommittedStorage {
    inner: Arc<InMemoryStorage>,
    snapshot: Mutex<Option<SessionSnapshot>>,
    position: AtomicUsize,
}
impl SessionStorage for BudgetCommittedStorage {
    fn open(&self, id: SessionId) -> StorageFuture<'_, Box<dyn SessionStorageLease>> {
        self.inner.open(id)
    }
    fn open_existing(
        &self,
        id: SessionId,
    ) -> StorageFuture<'_, Option<Box<dyn SessionStorageLease>>> {
        self.inner.open_existing(id)
    }
    fn read_committed(&self, id: SessionId) -> StorageFuture<'_, Option<CommittedSession>> {
        let snapshot = self.snapshot.lock().unwrap().clone();
        Box::pin(async move {
            if let Some(snapshot) = snapshot {
                let position = self.position.load(Ordering::SeqCst) as u64;
                Ok(Some(CommittedSession::new(
                    id.clone(),
                    self.inner
                        .read_committed(id.clone())
                        .await?
                        .unwrap()
                        .incarnation()
                        .into(),
                    position,
                    position,
                    position,
                    Some(snapshot),
                    CommittedStatus::new(
                        CommittedCompleteness::Complete,
                        CommittedFreshness::Current,
                    ),
                )?))
            } else {
                self.inner.read_committed(id).await
            }
        })
    }
}

#[tokio::test]
async fn returned_committed_views_bound_late_titles_and_preserve_pending_selection() {
    for pending_mode in [false, true] {
        let provider = Arc::new(ProviderFactory::default());
        let records = Arc::new(MemoryRepository::default());
        let summaries = Arc::new(MemorySummaries::default());
        let mode_audit = Arc::new(RecordingModeAudit::default());
        let storage = Arc::new(BudgetCommittedStorage {
            inner: Arc::new(InMemoryStorage::new()),
            snapshot: Mutex::new(None),
            position: AtomicUsize::new(100),
        });
        let service = ConversationService::new(
            ConversationDependencies {
                input_files: None,
                access_policy: crate::conversation_test_support::access_policy(),
                agents: mode_agents(
                    provider.clone(),
                    Arc::new(RecordingModeExecutionAudit::default()),
                ),
                storage: storage.clone(),
                metadata: records,
                mode_audit: mode_audit.clone(),
                creation_audit: Arc::new(AcceptingCreationAudit),
                file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
                turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
                attachments: None,
                summaries: summaries.clone(),
                listing: Arc::new(Unlisted),
                deletion_audit: Arc::new(AcceptingDeletionAudit),
                provider_sessions: ProviderSessionErasers::default(),
                deletion_budgets: DELETION_BUDGETS,
                message_commit_clock: Arc::new(RuntimeMessageCommitClock::new()),
                clock: Arc::new(TestClock),
                environment: crate::infrastructure::in_process_environment().into(),
            },
            ConversationLimits::default(),
            None,
        )
        .unwrap();
        let id = id();
        service
            .create(
                id.clone(),
                caller("panel", "budget-create"),
                RequestedConversation::default(),
            )
            .await
            .unwrap();
        for index in 0..4 {
            *provider.execution_updates.lock().unwrap() = vec![ExecutionUpdate::Message(
                MessageChunk::text("\"".repeat(if index == 3 { 500 } else { 8192 }))
                    .with_message_id(MessageId::new(format!("budget-{index}")).unwrap()),
            )];
            let execution = format!("budget-turn-{index}");
            service
                .submit(
                    id.clone(),
                    caller("panel", "budget-send"),
                    execution.clone(),
                    SubmittedMessage {
                        uploads: Vec::new(),
                        text: "Input".into(),
                        ..SubmittedMessage::default()
                    },
                    SubmissionMode::Queue,
                )
                .await
                .unwrap();
            let baseline = tokio::time::timeout(Duration::from_secs(3), async {
                loop {
                    let view = service
                        .read(id.clone(), caller("panel", "budget-wait"))
                        .await
                        .unwrap();
                    if view.messages.iter().any(|message| {
                        message.execution_id == execution
                            && message.status == ConversationMessageStatus::Completed
                    }) {
                        break view;
                    }
                    tokio::task::yield_now().await;
                }
            })
            .await
            .unwrap();
            assert!(!baseline.truncated);
        }
        if pending_mode {
            mode_audit
                .fail_application_once
                .store(true, Ordering::SeqCst);
            mode_audit.refuse_recovery.store(true, Ordering::SeqCst);
            assert!(matches!(
                service
                    .set_approval_mode(
                        id.clone(),
                        caller("panel", "budget-mode"),
                        ConversationApprovalMode::Auto
                    )
                    .await,
                Err(ConversationError::Audit)
            ));
        }
        let mut snapshot = storage
            .inner
            .read_committed(SessionId::new(id.to_string()).unwrap())
            .await
            .unwrap()
            .unwrap()
            .snapshot()
            .unwrap()
            .clone();
        *storage.snapshot.lock().unwrap() = Some(snapshot.clone());
        let baseline = service
            .read(id.clone(), caller("panel", "budget-baseline"))
            .await
            .unwrap();
        assert!(!baseline.truncated);
        // Calibrate from the actual service result, excluding the metadata whose
        // late addition this regression exercises. The semantic snapshot remains
        // complete and valid at the custom adapter boundary.
        let mut without_metadata = baseline.clone();
        without_metadata.title = None;
        without_metadata.selection = None;
        let size = serde_json::to_vec(&without_metadata).unwrap().len();
        assert!(size < 59_980);
        let length = 500 + (59_980 - size) / 2;
        assert!(length <= 8192);
        let record = snapshot
            .invocations
            .iter_mut()
            .find(|record| record.request.execution_id.as_str() == "budget-turn-3")
            .unwrap();
        let event = record.events.iter_mut().find(|event| matches!(event.update(), ExecutionUpdate::Message(chunk) if chunk.message_id().is_some_and(|id| id == "budget-3"))).unwrap();
        *event = ExecutionEvent::new(
            record.request.execution_id.clone(),
            ExecutionUpdate::Message(
                MessageChunk::text("\"".repeat(length))
                    .with_message_id(MessageId::new("budget-3").unwrap()),
            ),
        );
        *storage.snapshot.lock().unwrap() = Some(snapshot);
        storage.position.store(101, Ordering::SeqCst);
        summaries.summaries.lock().unwrap().insert(
            id.clone(),
            ConversationSummary::new(
                Some(ConversationTitle::new(&"🦀".repeat(48)).unwrap()),
                None,
                1_700_000_000_123,
                false,
            )
            .unwrap(),
        );
        let view = service
            .read(id, caller("panel", "budget-final"))
            .await
            .unwrap();
        assert!(
            view.earlier,
            "metadata addition must reach the budget owner: pending={pending_mode}, size={}, baseline={size}, length={length}", serde_json::to_vec(&view).unwrap().len()
        );
        assert!(serde_json::to_vec(&view).unwrap().len() <= 60_000);
        if pending_mode {
            assert!(view.selection.is_some());
            assert!(view.approval_mode_change.is_some());
        } else {
            assert_eq!(view.title.as_deref(), Some("🦀".repeat(48).as_str()));
        }
        service.shutdown().await.unwrap();
    }
}

use super::*;
use crate::application::lease_tests::Host;
use crate::application::service::{
    sharing::team_profiles::ChangedBy, stop_release_tests::OpeningLog,
};
use crate::application::Environment;
use crate::application::SubmittedMessage;
use crate::application::{
    ConversationAgentSwitchState, ConversationModelApplication, ConversationModelRequest,
    ConversationModelSelection, ModelRecovery, SwitchAuditPhase, SwitchOrigin,
};
use crate::conversation_test_support::{MemoryRepository, ProviderFactory, RecordingModeAudit};
use async_trait::async_trait;
use nessa_agent_domain::agent_execution::leases::{LeaseId, LeasePhase};
use nessa_agent_ports::agent_execution::agents::OwnedLifetime;
use nessa_agent_ports::agent_execution::providers::ApprovalMode;
use nessa_agent_ports::agent_execution::providers::ProviderIdentity;
use nessa_agent_ports::agent_execution::sessions::{CurrentLease, LeaseRecord};
use nessa_conversation_core::selection::Cause;
use nessa_protocol::product_contract::generated::ConversationErrorCode;
use nessa_session_view::domain::ConversationModelId;
use nessa_session_view::view::ConversationView;
use std::sync::Mutex as StdMutex;
use uuid::Uuid;

struct Case {
    service: ConversationService,
    provider: Arc<ProviderFactory>,
    metadata: Arc<MemoryRepository>,
    audit: Arc<RecordingModeAudit>,
    actor: ConversationCaller,
    id: ConversationId,
}

impl Case {
    async fn new() -> Self {
        Self::configured(|_| {}).await
    }

    async fn configured(configure: impl FnOnce(&mut Inner)) -> Self {
        let (mut service, provider, metadata, _, audit) = mode_fixture();
        configure(Arc::get_mut(&mut service.inner).unwrap());
        let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
        service
            .create(id.clone(), caller(), RequestedConversation::default())
            .await
            .unwrap();
        Self {
            service,
            provider,
            metadata,
            audit,
            actor: caller(),
            id,
        }
    }

    async fn ready() -> Self {
        Self::new().await.with_turn().await
    }

    async fn with_turn(self) -> Self {
        let case = self;
        case.service
            .submit(
                case.id.clone(),
                caller(),
                "before".into(),
                SubmittedMessage {
                    text: "before".into(),
                    ..Default::default()
                },
                SubmissionMode::Queue,
            )
            .await
            .unwrap();
        tokio::time::timeout(Duration::from_secs(5), async {
            while case.service.holds_work(&case.id).await.unwrap() {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        case
    }

    async fn change(&self) -> Result<ConversationModelSelection, ConversationError> {
        self.service
            .set_model(
                self.id.clone(),
                self.actor.clone(),
                Some(AgentId::CLAUDE),
                ConversationModelId::new("second-model").unwrap(),
            )
            .await
    }

    async fn saved(&self) -> Option<SelectionRecord> {
        self.metadata
            .selection(&self.id, &self.actor.action_id)
            .await
            .unwrap()
    }

    async fn pending(&self, application: Option<ConversationModelApplication>) {
        let live = self.service.resolve(&self.id, &self.actor).await.unwrap();
        let prior = live.agent.provider_identity();
        let request = ConversationModelRequest {
            conversation_id: self.id.clone(),
            organization_id: self.actor.organization_id.clone(),
            initiator_principal_id: self.actor.principal_id.clone(),
            initiator_surface_id: self.actor.surface_id.clone(),
            request_id: self.actor.action_id.clone(),
            agent: AgentId::CLAUDE,
            prior_model: ConversationModelId::new("test").unwrap(),
            prior_approval_mode: ConversationApprovalMode::Ask,
            requested_model: ConversationModelId::new("second-model").unwrap(),
            requested_identity: ProviderIdentity::new(
                prior.name(),
                "second-model",
                prior.context(),
            )
            .unwrap(),
            prior_identity: prior,
            state: ConversationModelRequestState::Pending,
            requested_at_ms: 1,
            application: None,
            recovery: None,
            terminal_failure_code: None,
        };
        self.metadata.begin_model_change(request).await.unwrap();
        if let Some(app) = application {
            self.metadata
                .observe_model_application(&self.id, &self.actor.action_id, app)
                .await
                .unwrap();
        }
    }
}

#[tokio::test]
async fn spec_model_030_s1_native_pending() {
    let c = Case::ready().await;
    let (release, gate) = tokio::sync::oneshot::channel();
    *c.provider.model_gate.lock().unwrap() = Some(gate);
    let change = c.change();
    tokio::pin!(change);
    tokio::select! {_=c.provider.model_started.notified()=>{},answer=&mut change=>panic!("{answer:?}")}
    let m = c.saved().await.unwrap().native().unwrap();
    assert_eq!(m.state, ConversationModelRequestState::Pending);
    assert_eq!(m.application, None);
    release.send(()).unwrap();
    change.await.unwrap();
    c.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_model_030_s5_native_fallback() {
    let c = Case::ready().await;
    c.provider.decline_model.store(true, Ordering::SeqCst);
    let answer = c.change().await.unwrap();
    assert_eq!(answer.effect, ConversationModelChangeEffect::NextTurn);
    assert_eq!(c.change().await.unwrap(), answer);
    let Some(SelectionRecord::Switch(s, Some(m))) = c.saved().await else {
        panic!("missing fallback")
    };
    assert_eq!(s.state, ConversationAgentSwitchState::Applied);
    assert_eq!(m.state, ConversationModelRequestState::HandedOff);
    assert_eq!(
        m.application,
        Some(ConversationModelApplication::Refused(
            Cause::ProviderDeclined
        ))
    );
    assert_eq!(c.provider.model_updates.lock().unwrap().len(), 1);
    let phases = c.audit.switches.lock().unwrap().clone();
    for phase in [
        SwitchAuditPhase::Requested,
        SwitchAuditPhase::PriorStopped,
        SwitchAuditPhase::Opened,
        SwitchAuditPhase::Verified,
        SwitchAuditPhase::HistorySaved,
        SwitchAuditPhase::Applied,
    ] {
        assert!(phases
            .iter()
            .any(|(request, recorded, cause)| request.same_request(&s)
                && *recorded == phase
                && *cause == Some(Cause::ProviderDeclined)));
    }
    c.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_model_030_s7_ineligible_refusal() {
    let c = Case::ready().await;
    c.pending(Some(ConversationModelApplication::Refused(Cause::Audit)))
        .await;
    assert!(matches!(
        c.change().await,
        Err(ConversationError::ModelChangeNotApplied)
    ));
    let m = c.saved().await.unwrap().native().unwrap();
    assert_eq!(
        m.application,
        Some(ConversationModelApplication::Refused(Cause::Audit))
    );
    assert_eq!(m.state, ConversationModelRequestState::NotApplied);
    c.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_model_031_s2_direct_handoff() {
    let c = Case::ready().await;
    c.provider.no_live_model.store(true, Ordering::SeqCst);
    let selected = c.change().await.unwrap();
    assert_eq!(selected.model.as_str(), "second-model");
    let s = c.saved().await.unwrap().switch().unwrap();
    assert_eq!(s.origin, SwitchOrigin::SetModelDirect);
    assert_eq!(s.state, ConversationAgentSwitchState::Applied);
    assert!(c.provider.model_updates.lock().unwrap().is_empty());
    c.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_catalog_036_a_chat_on_a_model_no_longer_offered_hands_off_to_an_offered_one() {
    let c = Case::ready().await;
    c.provider.prior_unoffered.store(true, Ordering::SeqCst);
    c.provider.initiators.lock().unwrap().clear();
    let selected = c.change().await.unwrap();
    assert_eq!(selected.model.as_str(), "second-model");
    let s = c.saved().await.unwrap().switch().unwrap();
    assert_eq!(s.origin, SwitchOrigin::SetModelDirect);
    assert_eq!(s.state, ConversationAgentSwitchState::Applied);
    assert!(c.provider.model_updates.lock().unwrap().is_empty());
    let asked_by = c.provider.initiators.lock().unwrap().clone();
    let asked_in = Some(c.id.to_string());
    assert!(asked_by.contains(&(
        "second-model".to_owned(),
        Some("person".to_owned()),
        asked_in.clone()
    )));
    assert!(asked_by.contains(&("test".to_owned(), Some("person".to_owned()), asked_in)));
    c.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_catalog_036_live_chat_refuses_fresh_turn_when_model_is_withdrawn_but_allows_retry() {
    let c = Case::ready().await;
    let first_caller = caller();
    let admitted = c
        .service
        .submit(
            c.id.clone(),
            first_caller.clone(),
            "turn-before-withdrawal".into(),
            SubmittedMessage {
                text: "before withdrawal".into(),
                ..Default::default()
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    assert_eq!(admitted.execution_id, "turn-before-withdrawal");
    c.provider.prior_unoffered.store(true, Ordering::SeqCst);
    c.provider.initiators.lock().unwrap().clear();

    let refused = c
        .service
        .submit(
            c.id.clone(),
            caller(),
            "turn-after-withdrawal".into(),
            SubmittedMessage {
                text: "after withdrawal".into(),
                ..Default::default()
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap_err();
    assert!(matches!(
        refused,
        ConversationError::ModelNotOfferedByProvider
    ));
    let asked_by = c.provider.initiators.lock().unwrap().clone();
    assert_eq!(
        asked_by,
        vec![(
            "test".to_owned(),
            Some("person".to_owned()),
            Some(c.id.to_string()),
        )]
    );

    let retried = c
        .service
        .submit(
            c.id.clone(),
            first_caller,
            "turn-before-withdrawal".into(),
            SubmittedMessage {
                text: "before withdrawal".into(),
                ..Default::default()
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    assert_eq!(retried.execution_id, "turn-before-withdrawal");
    c.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_model_050_full_to_ask_only_step_down() {
    let c = Case::ready().await;
    c.service
        .set_approval_mode(c.id.clone(), caller(), ConversationApprovalMode::Full)
        .await
        .unwrap();
    c.provider.no_live_model.store(true, Ordering::SeqCst);
    let selected = c.change().await.unwrap();
    assert_eq!(selected.approval_mode, ConversationApprovalMode::Ask);
    let s = c.saved().await.unwrap().switch().unwrap();
    assert_eq!(s.prior_mode, ConversationApprovalMode::Full);
    assert_eq!(s.target_mode, ConversationApprovalMode::Ask);
    let view = c.service.read(c.id.clone(), caller()).await.unwrap();
    assert_eq!(
        view.selection.unwrap().approval_mode,
        selected.approval_mode
    );
    c.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_model_032_s13_resume_refused_from_row() {
    let c = Case::ready().await;
    c.pending(Some(ConversationModelApplication::Refused(
        Cause::ProviderDeclined,
    )))
    .await;
    let before = c.provider.open_calls.load(Ordering::SeqCst);
    c.change().await.unwrap();
    assert_eq!(c.provider.open_calls.load(Ordering::SeqCst), before + 1);
    assert!(c.provider.model_updates.lock().unwrap().is_empty());
    assert_eq!(
        c.saved().await.unwrap().switch().unwrap().origin,
        SwitchOrigin::SetModelFallback
    );
    c.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_model_030_s8a_restart_interrupted() {
    let c = Case::ready().await;
    c.pending(None).await;
    assert!(matches!(
        c.change().await,
        Err(ConversationError::ModelChangeNotApplied)
    ));
    let m = c.saved().await.unwrap().native().unwrap();
    assert_eq!(
        m.application,
        Some(ConversationModelApplication::Refused(Cause::Interrupted))
    );
    assert_eq!(m.recovery, Some(ModelRecovery::PriorVerified));
    assert!(c.provider.model_updates.lock().unwrap().is_empty());
    c.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_model_032_s10_recover_prior_fallback() {
    let c = Case::ready().await;
    c.pending(Some(ConversationModelApplication::Uncertain(
        Cause::ProviderAnswer,
    )))
    .await;
    c.change().await.unwrap();
    let Some(SelectionRecord::Switch(s, Some(m))) = c.saved().await else {
        panic!("missing recovery")
    };
    assert_eq!(m.recovery, Some(ModelRecovery::PriorVerified));
    assert_eq!(s.state, ConversationAgentSwitchState::Applied);
    assert!(c.provider.model_updates.lock().unwrap().is_empty());
    c.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_model_032_s11_recover_prior_not_applied() {
    let c = Case::ready().await;
    c.pending(Some(ConversationModelApplication::Uncertain(
        Cause::Persistence,
    )))
    .await;
    assert!(matches!(
        c.change().await,
        Err(ConversationError::ModelChangeNotApplied)
    ));
    assert_eq!(
        c.saved().await.unwrap().native().unwrap().recovery,
        Some(ModelRecovery::PriorVerified)
    );
    c.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_model_033_s18_request_conflict() {
    let c = Case::ready().await;
    c.change().await.unwrap();
    for (agent, model, surface) in [
        (AgentId::CODEX, "second-model", "desktop"),
        (AgentId::CLAUDE, "test", "desktop"),
        (AgentId::CLAUDE, "second-model", "phone"),
    ] {
        let actor = ConversationCaller {
            surface_id: surface.into(),
            ..c.actor.clone()
        };
        assert!(matches!(
                   c.service
                       .set_model(
                           c.id.clone(),
                           actor,
                           Some(agent),
                           ConversationModelId::new(model).unwrap()
                       )
                       .await,
                   Err(ConversationError::AfterItBegan(cause))
        if matches!(*cause, ConversationError::RequestConflict)
               ));
    }
    assert!(matches!(
        c.service
            .switch_agent(
                c.id.clone(),
                c.actor.clone(),
                AgentId::CODEX,
                ConversationModelId::new("second-model").unwrap()
            )
            .await,
        Err(ConversationError::AfterItBegan(cause))
            if matches!(*cause, ConversationError::RequestConflict)
    ));
    c.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_model_070_selection_changed_send_steer_set_model() {
    let c = Case::ready().await;
    let target = ConversationModelId::new("second-model").unwrap();
    assert!(matches!(
        c.service
            .set_model(
                c.id.clone(),
                c.actor.clone(),
                Some(AgentId::CODEX),
                target.clone()
            )
            .await,
        Err(ConversationError::SelectionChanged)
    ));
    assert!(c.saved().await.is_none());
    for mode in [SubmissionMode::Queue, SubmissionMode::Steer] {
        let message = SubmittedMessage {
            text: "stale".into(),
            expected_selection: Some((AgentId::CLAUDE, target.clone())),
            ..Default::default()
        };
        let result = c
            .service
            .submit(c.id.clone(), caller(), "stale".into(), message, mode)
            .await;
        assert!(matches!(result, Err(ConversationError::SelectionChanged)));
    }
    assert_eq!(c.provider.messages.lock().unwrap().len(), 1);
    c.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_model_040_lost_answer_replays_failure_code() {
    let c = Case::ready().await;
    c.provider.no_live_model.store(true, Ordering::SeqCst);
    *c.provider.open_failure.lock().unwrap() =
        Some(AgentError::AuthenticationRequired { diagnostic: None });
    for _ in 0..2 {
        assert!(matches!(
            c.change().await,
            Err(ConversationError::SelectionNotApplied {
                code: ConversationErrorCode::AgentSignInRequired
            })
        ));
    }
    assert_eq!(
        c.saved().await.unwrap().switch().unwrap().failure_code,
        Some(ConversationErrorCode::AgentSignInRequired)
    );
    c.service.shutdown().await.unwrap();
}

async fn fail_preflight(c: &Case, error: ConversationError, restart: bool) -> ConversationError {
    if restart {
        c.pending(Some(ConversationModelApplication::Refused(
            Cause::ProviderDeclined,
        )))
        .await;
        *c.provider.target_error.lock().unwrap() = Some(error);
        return c.change().await.unwrap_err();
    }
    let (release, gate) = tokio::sync::oneshot::channel();
    *c.provider.model_gate.lock().unwrap() = Some(gate);
    c.provider.decline_model.store(true, Ordering::SeqCst);
    let change = c.change();
    tokio::pin!(change);
    tokio::select! {
        _ = c.provider.model_started.notified() => {},
        answer = &mut change => panic!("{answer:?}"),
    }
    *c.provider.target_error.lock().unwrap() = Some(error);
    release.send(()).unwrap();
    change.await.unwrap_err()
}

#[tokio::test]
async fn spec_model_030_s5a_fallback_preflight_refused() {
    for restart in [false, true] {
        for error in [
            ConversationError::ModelUnavailable,
            ConversationError::ApprovalModeUnavailable,
            ConversationError::AgentUnsupported,
        ] {
            let c = Case::ready().await;
            let expected = crate::application::error_code(&error);
            let refusal = fail_preflight(&c, error, restart).await;
            for answer in [refusal, c.change().await.unwrap_err()] {
                assert!(
                    matches!(answer, ConversationError::SelectionNotApplied {code} if code == expected),
                    "{answer:?}"
                );
            }
            let m = c.saved().await.unwrap().native().unwrap();
            assert_eq!(m.state, ConversationModelRequestState::NotApplied);
            assert_eq!(m.terminal_failure_code, Some(expected));
            assert_eq!(
                m.application,
                Some(ConversationModelApplication::Refused(
                    Cause::ProviderDeclined
                ))
            );
            assert_eq!(
                c.provider.model_updates.lock().unwrap().len(),
                usize::from(!restart)
            );
            c.service.shutdown().await.unwrap();
        }
    }
}

#[tokio::test]
async fn spec_model_030_s5b_fallback_preflight_transient() {
    for restart in [false, true] {
        let c = Case::ready().await;
        let refusal = fail_preflight(&c, ConversationError::Metadata, restart).await;
        assert!(
            matches!(refusal, ConversationError::Metadata),
            "{refusal:?}"
        );
        let m = c.saved().await.unwrap().native().unwrap();
        assert_eq!(m.state, ConversationModelRequestState::Pending);
        assert_eq!(
            m.application,
            Some(ConversationModelApplication::Refused(
                Cause::ProviderDeclined
            ))
        );
        assert_eq!(m.terminal_failure_code, None);
        c.change().await.unwrap();
        assert_eq!(
            c.saved().await.unwrap().switch().unwrap().state,
            ConversationAgentSwitchState::Applied
        );
        assert_eq!(
            c.provider.model_updates.lock().unwrap().len(),
            usize::from(!restart)
        );
        c.service.shutdown().await.unwrap();
    }
}

async fn busy_selection(direct: bool) {
    let c = Case::new().await;
    let (finish, gate) = tokio::sync::oneshot::channel();
    *c.provider.execution_gate.lock().unwrap() = Some(gate);
    c.service
        .submit(
            c.id.clone(),
            caller(),
            "busy".into(),
            SubmittedMessage {
                text: "busy".into(),
                ..Default::default()
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    tokio::time::timeout(
        Duration::from_secs(5),
        c.provider.execution_started.notified(),
    )
    .await
    .unwrap();
    c.provider.no_live_model.store(direct, Ordering::SeqCst);
    c.provider.decline_model.store(true, Ordering::SeqCst);
    let result = c.change().await;
    if direct {
        assert!(
            matches!(result, Err(ConversationError::TurnRunning)),
            "{result:?}"
        );
        assert!(c.saved().await.is_none());
    } else {
        assert!(
            matches!(result, Err(ConversationError::ModelChangeNotApplied)),
            "{result:?}"
        );
        let m = c.saved().await.unwrap().native().unwrap();
        assert_eq!(m.state, ConversationModelRequestState::NotApplied);
        assert_eq!(
            m.terminal_failure_code,
            Some(ConversationErrorCode::ModelChangeNotApplied)
        );
    }
    assert_eq!(c.provider.close_calls.load(Ordering::SeqCst), 0);
    finish.send(()).unwrap();
    c.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_model_031_s3_direct_turn_running() {
    busy_selection(true).await;
}

#[tokio::test]
async fn spec_model_030_s6_fallback_turn_running() {
    busy_selection(false).await;
}

#[tokio::test]
async fn spec_model_031_s2b_live_open_failed() {
    let c = Case::ready().await;
    c.service.close(c.id.clone(), caller()).await.unwrap();
    *c.provider.open_failure.lock().unwrap() =
        Some(AgentError::AuthenticationRequired { diagnostic: None });
    let result = c.change().await;
    assert!(
        matches!(
            result,
            Err(ConversationError::Agent(
                AgentError::AuthenticationRequired { .. }
            ))
        ),
        "{result:?}"
    );
    assert!(c.saved().await.is_none());
    c.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_model_031_s2a_direct_no_history() {
    let source = Case::new().await;
    let record = source.metadata.load(&source.id).await.unwrap().unwrap();
    source.service.shutdown().await.unwrap();
    let (service, provider, metadata, _, _) = mode_fixture();
    metadata.create(record).await.unwrap();
    provider.no_live_model.store(true, Ordering::SeqCst);
    let result = service
        .set_model(
            source.id.clone(),
            source.actor.clone(),
            None,
            ConversationModelId::new("second-model").unwrap(),
        )
        .await;
    assert!(
        matches!(result, Err(ConversationError::ModelChangeNotApplied)),
        "{result:?}"
    );
    assert!(metadata
        .selection(&source.id, &source.actor.action_id)
        .await
        .unwrap()
        .is_none());
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), 0);
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_model_032_s12_recover_uncertain() {
    let c = Case::ready().await;
    c.pending(Some(ConversationModelApplication::Uncertain(
        Cause::ProviderAnswer,
    )))
    .await;
    *c.provider.open_failure.lock().unwrap() =
        Some(AgentError::AuthenticationRequired { diagnostic: None });
    assert!(matches!(
        c.change().await,
        Err(ConversationError::ModelChangeUncertain)
    ));
    let m = c.saved().await.unwrap().native().unwrap();
    assert_eq!(m.state, ConversationModelRequestState::Pending);
    assert_eq!(m.recovery, None);
    assert!(c.provider.model_updates.lock().unwrap().is_empty());
    c.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_model_033_s17_replay_terminal() {
    let c = Case::ready().await;
    let first = c.change().await.unwrap();
    c.service
        .set_model(
            c.id.clone(),
            caller(),
            None,
            ConversationModelId::new("test").unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(first, c.change().await.unwrap());
    assert_eq!(
        c.metadata
            .load(&c.id)
            .await
            .unwrap()
            .unwrap()
            .model()
            .as_str(),
        "test"
    );
    assert_eq!(c.provider.model_updates.lock().unwrap().len(), 2);
    c.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_model_030_s8_uncertain() {
    let c = Case::ready().await;
    *c.provider.model_failure.lock().unwrap() = Some(ProviderOperationFailure::new(
        AgentError::Protocol("reply unavailable".into()),
        ProviderSessionState::CleanupRequired,
    ));
    *c.provider.open_failure.lock().unwrap() = Some(AgentError::Closed);
    let answer = c.change().await;
    assert!(
        matches!(answer, Err(ConversationError::ModelChangeUncertain)),
        "{answer:?}"
    );
    let m = c.saved().await.unwrap().native().unwrap();
    assert_eq!(m.state, ConversationModelRequestState::Pending);
    assert!(matches!(
        m.application,
        Some(ConversationModelApplication::Uncertain(_))
    ));
    assert_eq!(m.recovery, None);
    c.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_model_032_s9_recover_applied() {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("conversations");
    nessa_local_storage::create_directory(&private).unwrap();
    let path = private.join("metadata.sqlite3");
    let metadata = Arc::new(
        LocalConversationStore::open(&path)
            .unwrap()
            .with_access_policy(access_policy()),
    );
    let (mut service, provider, _, _, _) = mode_fixture();
    Arc::get_mut(&mut service.inner).unwrap().metadata = metadata.clone();
    let schedule = private.join("scheduled.sqlite3");
    service.bind_scheduled_messages(Arc::new(
        crate::infrastructure::LocalScheduledMessages::open(&schedule).unwrap(),
    ));
    let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    service
        .create(id.clone(), caller(), RequestedConversation::default())
        .await
        .unwrap();
    let actor = caller();
    let raw = nessa_local_database::rusqlite::Connection::open(&path).unwrap();
    raw.execute_batch("CREATE TRIGGER block_observation BEFORE UPDATE OF application ON model_requests BEGIN SELECT RAISE(ABORT,'fail'); END;").unwrap();
    let target = ConversationModelId::new("second-model").unwrap();
    assert!(matches!(
        service
            .set_model(id.clone(), actor.clone(), None, target.clone())
            .await,
        Err(ConversationError::ModelChangeUncertain)
    ));
    assert!(metadata
        .pending_model_change(&id)
        .await
        .unwrap()
        .unwrap()
        .application
        .is_none());
    raw.execute_batch("DROP TRIGGER block_observation").unwrap();
    *provider.target_error.lock().unwrap() = Some(ConversationError::ModelUnavailable);
    let selected = service
        .set_model(id.clone(), actor.clone(), None, target.clone())
        .await
        .unwrap();
    assert_eq!(selected.model, target);
    let m = metadata
        .selection(&id, &actor.action_id)
        .await
        .unwrap()
        .unwrap()
        .native()
        .unwrap();
    assert_eq!(m.recovery, Some(ModelRecovery::RequestedCommitted));
    assert_eq!(m.state, ConversationModelRequestState::Applied);
    assert_eq!(provider.model_updates.lock().unwrap().len(), 1);
    let record = load_conversation(metadata.as_ref(), &id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(record.model(), &target);
    assert_eq!(record.approval_mode(), ConversationApprovalMode::Ask);
    assert!(provider.target_error.lock().unwrap().is_some());
    let db = nessa_local_database::rusqlite::Connection::open(schedule).unwrap();
    let invalidations: i64 = db.query_row("SELECT count(*) FROM usage_limit_invalidation WHERE request_id = ?1 AND selection_kind = 'model'",[&actor.action_id], |row|row.get(0)).unwrap();
    assert_eq!(invalidations, 1);
    service.shutdown().await.unwrap();
}

impl Case {
    async fn issued_target(&self) -> CurrentLease {
        let history = self
            .service
            .committed_history(&self.id)
            .await
            .unwrap()
            .unwrap();
        let snapshot = history.snapshot().unwrap();
        assert!(snapshot.handoffs.is_empty());
        let lease = snapshot.lease.clone().unwrap();
        let actor = self.actor.actor().unwrap();
        assert_eq!(lease.issued_by(), Some(&actor));
        assert_eq!(lease.ended_by(), Some(&actor));
        lease
    }

    async fn assert_closed(&self) -> LeaseId {
        let lease = self.issued_target().await;
        let [LeaseRecord::Issued { lease: issued, .. }, LeaseRecord::Ending {
            lease: ending,
            cause: LeaseEndCause::Closed,
            ..
        }, LeaseRecord::Ended {
            lease: ended,
            cleanup: LeaseCleanup::Confirmed { .. },
        }] = lease.records()
        else {
            panic!("{lease:?}");
        };
        assert_eq!(issued, ending);
        assert_eq!(issued, ended);
        issued.clone()
    }

    async fn assert_refusal(&self, code: ConversationErrorCode) {
        let result = self.change().await;
        assert!(
            matches!(result, Err(ConversationError::SelectionNotApplied { code: saved }) if saved == code),
            "{result:?}"
        );
        let saved = self.saved().await.unwrap().switch().unwrap();
        assert_eq!(saved.state, ConversationAgentSwitchState::NotApplied);
        assert_eq!(saved.failure_code, Some(code));
    }
}

#[tokio::test]
async fn spec_model_050_verify_mismatch_clean_close() {
    for (phase, wrong_model) in [
        (None, false),
        (None, true),
        (Some(SwitchAuditPhase::Opened), false),
        (Some(SwitchAuditPhase::Verified), false),
    ] {
        let c = Case::admitted_switch().await;
        let code = if let Some(phase) = phase {
            *c.audit.refuse_switch_phase.lock().unwrap() = Some(phase);
            ConversationErrorCode::AuditUnavailable
        } else {
            if wrong_model {
                *c.provider.target_model_override.lock().unwrap() = Some("different-model".into());
            } else {
                *c.provider.target_mode_override.lock().unwrap() = Some(ApprovalMode::Auto);
            }
            ConversationErrorCode::ApprovalModeUncertain
        };
        let before = c.provider.open_calls.load(Ordering::SeqCst);
        c.assert_refusal(code).await;
        let issued = c.assert_closed().await;
        c.assert_refusal(code).await;
        assert_eq!(c.assert_closed().await, issued);
        assert_eq!(c.provider.open_calls.load(Ordering::SeqCst), before);
        assert_eq!(
            load_conversation(c.metadata.as_ref(), &c.id)
                .await
                .unwrap()
                .unwrap()
                .model()
                .as_str(),
            "test"
        );
        c.service.shutdown().await.unwrap();
    }
}

#[tokio::test]
async fn spec_model_060_initiator_dropped_after_insert() {
    let c = Case::ready().await;
    c.provider.no_live_model.store(true, Ordering::SeqCst);
    let (release, gate) = tokio::sync::oneshot::channel();
    *c.provider.open_gate.lock().unwrap() = Some(gate);
    let mut change = Box::pin(c.change());
    tokio::time::timeout(Duration::from_secs(5), async {
        tokio::select! {
            _ = async { while c.provider.open_gate.lock().unwrap().is_some() { tokio::task::yield_now().await; } } => {},
            answer = &mut change => panic!("{answer:?}"),
        }
    }).await.unwrap();
    assert_eq!(
        c.saved().await.unwrap().switch().unwrap().state,
        ConversationAgentSwitchState::Pending
    );
    drop(change);
    release.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(5), async {
        while c
            .metadata
            .pending_agent_switch(&c.id)
            .await
            .unwrap()
            .is_some()
        {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert_eq!(c.change().await.unwrap().model.as_str(), "second-model");
    assert_eq!(c.provider.open_calls.load(Ordering::SeqCst), 2);
    c.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_model_060_no_submission_between_failure_and_handoff() {
    let c = Case::ready().await;
    c.provider.decline_model.store(true, Ordering::SeqCst);
    let (release, gate) = tokio::sync::oneshot::channel();
    *c.provider.open_gate.lock().unwrap() = Some(gate);
    let change = c.change();
    tokio::pin!(change);
    tokio::select! {
        _ = async { while c.provider.open_gate.lock().unwrap().is_some() { tokio::task::yield_now().await; } } => {},
        answer = &mut change => panic!("{answer:?}"),
    }
    let submission = c.service.submit(
        c.id.clone(),
        caller(),
        "after".into(),
        SubmittedMessage {
            text: "after".into(),
            expected_selection: Some((
                AgentId::CLAUDE,
                ConversationModelId::new("second-model").unwrap(),
            )),
            ..Default::default()
        },
        SubmissionMode::Queue,
    );
    tokio::pin!(submission);
    tokio::time::timeout(Duration::from_secs(5), async {
        tokio::select! {
            _ = async { while c.service.inner.records.mode_changes().holders_and_waiters(&c.id) < 2 { tokio::task::yield_now().await; } } => {},
            answer = &mut submission => panic!("unexpected early admission {answer:?}"),
        }
    }).await.unwrap();
    assert_eq!(c.provider.messages.lock().unwrap().len(), 1);
    assert_eq!(
        c.saved().await.unwrap().switch().unwrap().state,
        ConversationAgentSwitchState::Pending
    );
    release.send(()).unwrap();
    change.await.unwrap();
    submission.await.unwrap();
    assert_eq!(
        c.saved().await.unwrap().switch().unwrap().state,
        ConversationAgentSwitchState::Applied
    );
    c.service.shutdown().await.unwrap();
}

impl Case {
    async fn admitted_switch() -> Self {
        Self::ready().await.admit_switch().await
    }

    async fn admit_switch(self) -> Self {
        let c = self;
        c.service
            .set_approval_mode(c.id.clone(), caller(), ConversationApprovalMode::Full)
            .await
            .unwrap();
        c.service.close(c.id.clone(), caller()).await.unwrap();
        c.metadata
            .begin_agent_switch(crate::application::ConversationAgentSwitch {
                conversation_id: c.id.clone(),
                organization_id: c.actor.organization_id.clone(),
                request_id: c.actor.action_id.clone(),
                initiator_principal_id: c.actor.principal_id.clone(),
                initiator_surface_id: c.actor.surface_id.clone(),
                origin: SwitchOrigin::SetModelDirect,
                prior_mode: ConversationApprovalMode::Full,
                target_mode: ConversationApprovalMode::Ask,
                prior_identity: ProviderIdentity::new("gateway-test", "test", "test").unwrap(),
                requested_identity: None,
                catalog_identity: ProviderIdentity::new("gateway-test", "second-model", "test")
                    .unwrap(),
                prior_agent: AgentId::CLAUDE,
                requested_agent: AgentId::CLAUDE,
                prior_model: ConversationModelId::new("test").unwrap(),
                requested_model: ConversationModelId::new("second-model").unwrap(),
                state: ConversationAgentSwitchState::Pending,
                failure_code: None,
                requested_at_ms: 1,
            })
            .await
            .unwrap();
        c
    }
}

#[tokio::test]
async fn spec_model_050_catalog_restores_prior_ignored() {
    let c = Case::admitted_switch().await;
    c.provider.target_offers_full.store(true, Ordering::SeqCst);
    let result = c.change().await.unwrap();
    assert_eq!(result.approval_mode, ConversationApprovalMode::Ask);
    assert_eq!(
        c.service
            .read(c.id.clone(), caller())
            .await
            .unwrap()
            .selection
            .unwrap()
            .approval_mode,
        result.approval_mode
    );
    c.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_model_050_catalog_drops_target_before_save() {
    let c = Case::admitted_switch().await;
    let before = c.provider.open_calls.load(Ordering::SeqCst);
    *c.provider.target_error.lock().unwrap() = Some(ConversationError::ApprovalModeUnavailable);
    for _ in 0..2 {
        let result = c.change().await;
        assert!(
            matches!(
                result,
                Err(ConversationError::SelectionNotApplied {
                    code: ConversationErrorCode::ApprovalModeUnavailable
                })
            ),
            "{result:?}"
        );
    }
    assert_eq!(c.provider.open_calls.load(Ordering::SeqCst), before);
    assert_eq!(
        c.saved().await.unwrap().switch().unwrap().state,
        ConversationAgentSwitchState::NotApplied
    );
    c.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_model_060_opening_fails_while_initiator_holds_guard() {
    let c = Case::admitted_switch().await;
    let (notify, entered) = tokio::sync::oneshot::channel();
    let (release, gate) = tokio::sync::oneshot::channel();
    *c.metadata.diagnostic_gate.lock().unwrap() = Some((notify, gate));
    *c.provider.target_error.lock().unwrap() = Some(ConversationError::ApprovalModeUnavailable);
    let change = c.change();
    tokio::pin!(change);
    tokio::select! {
        _ = entered => {},
        result = &mut change => panic!("{result:?}"),
    }
    let slot = c
        .service
        .inner
        .conversations
        .lock()
        .await
        .get(&c.id)
        .cloned()
        .unwrap();
    assert!(slot.value.get().is_none());
    assert!(c
        .service
        .inner
        .records
        .mode_changes()
        .try_lock(&c.id)
        .is_none());
    assert!(c
        .saved()
        .await
        .unwrap()
        .switch()
        .unwrap()
        .failure_code
        .is_none());
    release.send(()).unwrap();
    let result = tokio::time::timeout(Duration::from_secs(5), change)
        .await
        .unwrap();
    assert!(
        matches!(
            result,
            Err(ConversationError::SelectionNotApplied {
                code: ConversationErrorCode::ApprovalModeUnavailable
            })
        ),
        "{result:?}"
    );
    assert!(matches!(slot.value.get(), Some(Err(failure)) if failure.pending_diagnostic.is_none()));
    assert!(c
        .service
        .inner
        .records
        .mode_changes()
        .try_lock(&c.id)
        .is_some());
    c.service
        .submit(
            c.id.clone(),
            caller(),
            "after-failure".into(),
            SubmittedMessage {
                text: "after".into(),
                ..Default::default()
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    c.service.shutdown().await.unwrap();
}

#[derive(Default)]
struct SealOnInstall {
    sealed: Arc<AtomicBool>,
    scope: Arc<StdMutex<()>>,
}

#[async_trait]
impl OwnedLifetime for SealOnInstall {
    fn admission_scope(&self) -> Arc<StdMutex<()>> {
        self.sealed.store(true, Ordering::Release);
        self.scope.clone()
    }

    fn seal(&self) -> Arc<AtomicBool> {
        self.sealed.clone()
    }

    fn seal_for_disposal(&self) {
        self.sealed.store(true, Ordering::Release);
    }

    async fn seal_for_host(&self, _: &ActionContext) -> Result<(), AgentError> {
        self.seal_for_disposal();
        Ok(())
    }

    async fn note_attachment(&self, _: bool, _: bool) {}

    async fn join_descendants(&self) -> Result<(), AgentError> {
        Ok(())
    }
}

#[tokio::test]
async fn attachment_authorization_refusal_ends_the_issued_lease() {
    let c = Case::ready().await;
    c.service.close(c.id.clone(), caller()).await.unwrap();
    let before = c.provider.open_calls.load(Ordering::SeqCst);
    let slot = Arc::new(Slot::new(1));
    c.service
        .inner
        .conversations
        .lock()
        .await
        .insert(c.id.clone(), slot.clone());
    c.service.start_slot(
        c.id.clone(),
        slot.clone(),
        c.actor.actor().unwrap(),
        Some(Arc::new(SealOnInstall::default())),
        false,
        None,
    );
    assert!(matches!(
        c.service.wait_for_slot(&c.id, slot).await,
        Err(ConversationError::Agent(AgentError::Closed))
    ));
    c.assert_closed().await;
    assert!(!c
        .service
        .inner
        .conversations
        .lock()
        .await
        .contains_key(&c.id));
    assert_eq!(c.provider.open_calls.load(Ordering::SeqCst), before);
    c.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_model_050_verify_mismatch_cleanup_uncertain() {
    let host = Arc::new(Host::new());
    let c =
        Case::configured(|inner| inner.environment = (host.clone() as Arc<dyn Environment>).into())
            .await
            .with_turn()
            .await
            .admit_switch()
            .await;
    *host.release.lock().unwrap() = None;
    host.end_ids.lock().unwrap().clear();
    *c.provider.target_mode_override.lock().unwrap() = Some(ApprovalMode::Auto);
    let before = c.provider.open_calls.load(Ordering::SeqCst);
    let pending = c.saved().await.unwrap().switch().unwrap();
    let hold = c
        .service
        .hold_selection(&c.id, ChangedBy::Person)
        .await
        .unwrap();
    let result = c
        .service
        .carry_switch(hold.held(), &caller(), &pending)
        .await;
    drop(hold);
    assert!(
        matches!(result, Err(ConversationError::Unavailable)),
        "{result:?}"
    );
    let lease = c.issued_target().await;
    let held = lease.held().unwrap();
    assert_eq!(
        held.phase(),
        LeasePhase::Interrupted {
            cause: LeaseEndCause::Closed,
            late_cleanup: None
        }
    );
    assert_eq!(
        c.saved().await.unwrap().switch().unwrap().state,
        ConversationAgentSwitchState::Pending
    );
    assert!(c
        .service
        .inner
        .conversations
        .lock()
        .await
        .contains_key(&c.id));
    *host.release.lock().unwrap() = Some(LeaseCleanup::Confirmed { forced: false });
    c.assert_refusal(ConversationErrorCode::ApprovalModeUncertain)
        .await;
    let accounted = c.issued_target().await;
    assert_eq!(accounted.held().unwrap().id(), held.id());
    assert!(matches!(
        accounted.held().unwrap().phase(),
        LeasePhase::Interrupted {
            cause: LeaseEndCause::Closed,
            late_cleanup: Some(LeaseCleanup::Confirmed { .. })
        }
    ));
    assert!(host
        .end_ids
        .lock()
        .unwrap()
        .iter()
        .all(|id| id == held.id()));
    assert_eq!(c.provider.open_calls.load(Ordering::SeqCst), before);
    c.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn issuance_panic_after_commit_keeps_the_original_owner() {
    let storage = Arc::new(OpeningLog::new());
    let c = Case::configured(|inner| inner.storage = storage.clone())
        .await
        .with_turn()
        .await
        .admit_switch()
        .await;
    let writers = storage.opens();
    let providers = c.provider.open_calls.load(Ordering::SeqCst);
    let pending = c.saved().await.unwrap().switch().unwrap();
    let recovering = caller();
    assert_ne!(recovering.action_id, c.actor.action_id);
    storage.panic_after_issue.store(true, Ordering::SeqCst);
    *storage.failing.lock().unwrap() = Some(|record| matches!(record, LeaseRecord::Ended { .. }));
    let hold = c
        .service
        .hold_selection(&c.id, ChangedBy::Person)
        .await
        .unwrap();
    let result = c
        .service
        .carry_switch(hold.held(), &recovering, &pending)
        .await;
    drop(hold);
    assert!(
        matches!(result, Err(ConversationError::Unavailable)),
        "{result:?}"
    );
    assert!(!storage.panic_after_issue.load(Ordering::SeqCst));
    let lease = c.issued_target().await;
    let held = lease.held().unwrap();
    assert_eq!(
        held.phase(),
        LeasePhase::Ending {
            cause: LeaseEndCause::Closed
        }
    );
    let pending = c.saved().await.unwrap().switch().unwrap();
    let code = crate::application::error_code(&ConversationError::Unavailable);
    assert_eq!(pending.state, ConversationAgentSwitchState::Pending);
    assert_eq!(pending.failure_code, Some(code));
    *storage.failing.lock().unwrap() = None;
    for _ in 0..2 {
        c.assert_refusal(code).await;
        assert_eq!(&c.assert_closed().await, held.id());
    }
    assert_eq!(storage.opens(), writers + 1);
    assert_eq!(c.provider.open_calls.load(Ordering::SeqCst), providers);
    c.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn issued_cleanup_retries_the_evidence_writer() {
    let storage = Arc::new(OpeningLog::new());
    let c = Case::configured(|inner| inner.storage = storage.clone())
        .await
        .with_turn()
        .await
        .admit_switch()
        .await;
    let before = storage.opens();
    *storage.failing.lock().unwrap() = Some(|record| matches!(record, LeaseRecord::Ended { .. }));
    *c.audit.refuse_switch_phase.lock().unwrap() = Some(SwitchAuditPhase::Verified);
    assert!(matches!(
        c.change().await,
        Err(ConversationError::Unavailable)
    ));
    let lease = c.issued_target().await;
    assert!(matches!(
        lease.held().unwrap().phase(),
        LeasePhase::Ending {
            cause: LeaseEndCause::Closed
        }
    ));
    let pending = c.saved().await.unwrap().switch().unwrap();
    assert_eq!(pending.state, ConversationAgentSwitchState::Pending);
    assert_eq!(
        pending.failure_code,
        Some(ConversationErrorCode::AuditUnavailable)
    );
    *storage.failing.lock().unwrap() = None;
    c.assert_refusal(ConversationErrorCode::AuditUnavailable)
        .await;
    assert_eq!(&c.assert_closed().await, lease.held().unwrap().id());
    assert_eq!(storage.opens(), before + 1);
    c.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn failed_opening_keeps_its_diagnostic_until_recorded() {
    for panics in [true, false] {
        let c = Case::admitted_switch().await;
        let fault = if panics {
            &c.metadata.panic_diagnostic
        } else {
            &c.metadata.refuse_diagnostic
        };
        fault.store(true, Ordering::SeqCst);
        *c.audit.refuse_switch_phase.lock().unwrap() = Some(SwitchAuditPhase::Opened);
        assert!(matches!(
            c.change().await,
            Err(ConversationError::Unavailable)
        ));
        let lease = c.assert_closed().await;
        let pending = c.saved().await.unwrap().switch().unwrap();
        assert_eq!(pending.state, ConversationAgentSwitchState::Pending);
        assert!(pending.failure_code.is_none());
        assert!(c
            .service
            .inner
            .conversations
            .lock()
            .await
            .contains_key(&c.id));
        fault.store(false, Ordering::SeqCst);
        c.assert_refusal(ConversationErrorCode::AuditUnavailable)
            .await;
        assert_eq!(c.assert_closed().await, lease);
        c.service.shutdown().await.unwrap();
    }
}

#[tokio::test]
async fn a_missing_audit_sink_blocks_the_handoff_and_replays_the_refusal_after_recovery() {
    let c = Case::ready().await;
    c.provider.no_live_model.store(true, Ordering::SeqCst);
    c.audit.refuse_switch.store(true, Ordering::SeqCst);
    let before = c.provider.open_calls.load(Ordering::SeqCst);
    assert!(matches!(c.change().await, Err(ConversationError::Audit)));
    assert_eq!(c.provider.open_calls.load(Ordering::SeqCst), before);
    assert_eq!(c.provider.close_calls.load(Ordering::SeqCst), 0);
    let pending = c.saved().await.unwrap().switch().unwrap();
    assert_eq!(
        pending.failure_code,
        Some(ConversationErrorCode::AuditUnavailable)
    );
    assert_eq!(pending.state, ConversationAgentSwitchState::Pending);
    c.audit.refuse_switch.store(false, Ordering::SeqCst);
    for _ in 0..2 {
        assert!(matches!(
            c.change().await,
            Err(ConversationError::SelectionNotApplied {
                code: ConversationErrorCode::AuditUnavailable
            })
        ));
    }
    assert_eq!(
        c.saved().await.unwrap().switch().unwrap().state,
        ConversationAgentSwitchState::NotApplied
    );
    assert_eq!(c.provider.open_calls.load(Ordering::SeqCst), before);
    c.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_parked_chat_cannot_open_the_target_while_requested_audit_waits() {
    let c = Case::ready().await;
    c.service.close(c.id.clone(), caller()).await.unwrap();
    c.provider.no_live_model.store(true, Ordering::SeqCst);
    let before = c.provider.open_calls.load(Ordering::SeqCst);
    let (entered, waiting) = tokio::sync::oneshot::channel();
    let (resume, release) = tokio::sync::oneshot::channel();
    *c.audit.requested_gate.lock().unwrap() = Some((entered, release));
    let change = c.change();
    tokio::pin!(change);
    tokio::select! {
        result = &mut change => panic!("acknowledged before audit {result:?}"),
        result = waiting => result.unwrap(),
    }
    assert!(matches!(
        c.service.resolve(&c.id, &caller()).await,
        Err(ConversationError::RequestConflict)
    ));
    assert_eq!(c.provider.open_calls.load(Ordering::SeqCst), before);
    resume.send(()).unwrap();
    change.await.unwrap();
    assert_eq!(c.provider.open_calls.load(Ordering::SeqCst), before + 1);
    c.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_closed_chat_whose_model_is_no_longer_offered_is_read_without_opening() {
    let c = Case::ready().await;
    c.service.close(c.id.clone(), caller()).await.unwrap();
    c.provider.prior_unoffered.store(true, Ordering::SeqCst);
    let view = c.service.read(c.id.clone(), caller()).await.unwrap();
    assert_eq!(
        view.lifecycle.phase,
        nessa_session_view::view::ConversationLifecyclePhase::Absent
    );
    assert!(view
        .messages
        .iter()
        .any(|message| serde_json::to_string(message).unwrap().contains("before")));
    assert_eq!(
        view.selection.map(|selection| selection.model),
        Some("test".to_owned())
    );
    assert_eq!(
        c.service
            .active_execution(c.id.clone(), caller())
            .await
            .unwrap(),
        None
    );
    c.service.shutdown().await.unwrap();
}

async fn read_refused_as(
    refusal: ConversationError,
) -> Result<nessa_session_view::view::ConversationView, ConversationError> {
    let c = Case::ready().await;
    c.service.close(c.id.clone(), caller()).await.unwrap();
    *c.provider.resolve_refusal.lock().unwrap() = Some(refusal);
    let read = c.service.read(c.id.clone(), caller()).await;
    c.service.shutdown().await.unwrap();
    read
}

#[tokio::test]
async fn a_selection_not_offered_here_is_read_without_opening() {
    for refusal in [
        ConversationError::EnvironmentNotConfigured,
        ConversationError::AgentNotConfigured,
        ConversationError::AgentUnavailable,
        ConversationError::ModelUnavailable,
        ConversationError::ModelNotOfferedByProvider,
        ConversationError::ApprovalModeUnavailable,
    ] {
        let named = format!("{refusal:?}");
        let view = read_refused_as(refusal).await.unwrap();
        assert_eq!(
            view.lifecycle.phase,
            nessa_session_view::view::ConversationLifecyclePhase::Absent,
            "{named}"
        );
        assert!(
            view.messages
                .iter()
                .any(|message| serde_json::to_string(message).unwrap().contains("before")),
            "{named}"
        );
    }
}

#[tokio::test]
async fn every_other_refusal_still_refuses_the_read() {
    use nessa_agent_domain::agent_execution::leases::LeaseRefusal;
    for refusal in [
        ConversationError::LeaseRefused(LeaseRefusal::EnvironmentBusy),
        ConversationError::LeaseRefused(LeaseRefusal::AgentUnavailable),
        ConversationError::LeaseUnreadable,
        ConversationError::PlacementUnreadable,
        ConversationError::ProfileNotUsable,
        ConversationError::ModelAccountMissing,
    ] {
        let named = format!("{refusal:?}");
        let refused = read_refused_as(refusal).await.unwrap_err();
        assert_eq!(format!("{refused:?}"), named);
    }
}

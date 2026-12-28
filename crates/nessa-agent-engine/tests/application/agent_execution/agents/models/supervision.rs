//! One existing control owner supervises every callback through terminal audit.
use super::*;
use std::{future::poll_fn, task::Poll};
use tokio::task::JoinHandle;

struct HostilePayload(Arc<AtomicUsize>);
impl Drop for HostilePayload {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::SeqCst);
        panic!("hostile panic payload destructor");
    }
}
pub(super) fn hostile_payload(drops: Arc<AtomicUsize>) -> ! {
    std::panic::panic_any(HostilePayload(drops))
}
fn records(prior: &Provider) -> Vec<ConfigurationControlRecord> {
    prior
        .backend
        .audit
        .lock()
        .unwrap()
        .iter()
        .filter_map(|record| match record {
            ExecutionAuditRecord::ConfigurationControlled(record) => Some(record.clone()),
            _ => None,
        })
        .collect()
}
pub(super) fn assert_model_failed(prior: &Provider) {
    let records = records(prior);
    assert_eq!(
        records.iter().map(|r| r.stage()).collect::<Vec<_>>(),
        [
            ConfigurationControlStage::Requested,
            ConfigurationControlStage::Failed
        ]
    );
    assert!(records.iter().all(|r| r.actor() == &close_action()
        && r.before() == &prior.identity()
        && r.acknowledged().is_none()));
}
async fn check(model: bool, panics: bool, audit_fails: bool, hostile: bool) {
    let (agent, prior, _) = prepared_with_normalization(
        None,
        if !model && panics {
            Normalization::PanicRetained
        } else {
            Normalization::Exact
        },
        None,
    )
    .await;
    *prior.backend.reject_audit.lock().unwrap() =
        audit_fails.then_some(ConfigurationControlStage::Failed);
    *prior.backend.model_mode.lock().unwrap() = ApprovalMode::Auto;
    let result = if model {
        let mut chosen = (*target(&prior)).clone();
        if panics {
            chosen.normalization = if hostile {
                Normalization::PanicHostileAdjusted
            } else {
                Normalization::PanicAdjusted
            };
        }
        agent
            .set_model(Arc::new(chosen), close_action())
            .await
            .map(|_| ())
    } else {
        agent
            .set_approval_mode(ApprovalMode::Auto, close_action())
            .await
    };
    assert_eq!(
        prior.backend.model_calls.load(Ordering::SeqCst),
        usize::from(model)
    );
    assert_eq!(
        prior.backend.approval_calls.load(Ordering::SeqCst),
        usize::from(!model)
    );
    let snapshot = agent.session_manager().snapshot().await.unwrap();
    if panics {
        let failure = result.unwrap_err();
        assert_eq!(
            failure.session_state(),
            &ProviderSessionState::CleanupRequired
        );
        if model {
            assert_eq!(
                failure.model_change_cause(),
                Some(if audit_fails {
                    ModelChangeCause::Audit
                } else {
                    ModelChangeCause::Interrupted
                })
            );
        }
        let expected = if audit_fails {
            AgentError::MultipleOperationFailures {
                first_error: Box::new(AgentError::SubmissionUnresolved),
                subsequent_error: Box::new(AgentError::AuditFailure),
            }
        } else {
            AgentError::SubmissionUnresolved
        };
        assert_eq!(failure.error(), &expected);
        assert_eq!(agent.provider_identity(), prior.identity());
        assert!(matches!(
            agent
                .enqueue(
                    input("after-supervised-panic", 1),
                    Submitter::owner(close_action())
                )
                .await,
            Err(AgentError::Closed)
        ));
    } else {
        result.unwrap();
        assert_eq!(agent.approval_mode(), Some(ApprovalMode::Auto));
    }
    if model && panics {
        assert!(snapshot.model_change.is_none());
        assert!(snapshot.current_configuration.is_none());
    } else {
        let configuration = snapshot.current_configuration.as_ref().unwrap();
        assert_eq!(
            configuration.after().approval_mode(),
            Some(ApprovalMode::Auto)
        );
        assert_eq!(configuration.actor(), &close_action());
        assert_eq!(snapshot.model_change.is_some(), model);
    }
    agent.close(close_action()).await.unwrap();
    assert_eq!(prior.backend.closes.load(Ordering::SeqCst), 1);
    let records = records(&prior);
    let expected = if model && panics {
        vec![
            ConfigurationControlStage::Requested,
            ConfigurationControlStage::Failed,
        ]
    } else {
        vec![
            ConfigurationControlStage::Requested,
            ConfigurationControlStage::Acknowledged,
            if panics {
                ConfigurationControlStage::Failed
            } else {
                ConfigurationControlStage::Applied
            },
        ]
    };
    assert_eq!(
        records.iter().map(|r| r.stage()).collect::<Vec<_>>(),
        expected
    );
    assert!(records
        .iter()
        .all(|r| r.actor() == &close_action() && r.before() == &prior.identity()));
    for record in &records {
        if record.stage() == ConfigurationControlStage::Acknowledged {
            let (_, configuration) = record.acknowledged().unwrap();
            assert_eq!(configuration.approval_mode(), Some(ApprovalMode::Auto));
        } else if record.stage() != ConfigurationControlStage::Applied {
            assert!(record.acknowledged().is_none());
        }
    }
    if hostile {
        assert_eq!(
            prior.payload_drops.load(Ordering::SeqCst),
            0,
            "panic payload must not be destroyed"
        );
    }
}
#[tokio::test]
async fn shared_supervision_matrix() {
    let cases = [
        ("before_model_panic", true, true, false, false),
        ("before_approval_panic", false, true, false, false),
        ("before_model_positive", true, false, false, false),
        ("before_approval_positive", false, false, false, false),
        ("model_panic_audit_failure", true, true, true, false),
        ("approval_panic_audit_failure", false, true, true, false),
        ("hostile_payload", true, true, false, true),
    ];
    let mut failures = Vec::new();
    for (name, model, panics, audit_fails, hostile) in cases {
        if let Err(error) = tokio::spawn(check(model, panics, audit_fails, hostile)).await {
            failures.push(format!("{name}: {error}"));
        }
    }
    assert!(
        failures.is_empty(),
        "shared supervision matrix failures:\n{}",
        failures.join("\n")
    );
}

async fn refused_model(
    agent: &Agent,
    prior: &Provider,
    response: ModelResponse,
    cause: ModelChangeCause,
) {
    *prior.backend.response.lock().unwrap() = Some(response);
    let failure = agent
        .set_model(target(prior), close_action())
        .await
        .unwrap_err();
    assert_eq!(failure.stage(), ProviderOperationStage::BeforeEffect);
    assert_eq!(failure.session_state(), &ProviderSessionState::Usable);
    assert_eq!(failure.model_change_cause(), Some(cause));
    assert_eq!(agent.provider_identity(), prior.identity());
    let controls = records(prior);
    assert_eq!(controls.len(), 2);
    assert_eq!(controls[1].stage(), ConfigurationControlStage::Refused);
    assert_eq!(controls[1].model_change_cause(), Some(cause));
    assert_eq!(
        controls[0].attachment_generation(),
        controls[1].attachment_generation()
    );
}

#[tokio::test]
async fn a_current_decline_keeps_the_generation_usable() {
    let (agent, prior, _) = prepared(None).await;
    refused_model(
        &agent,
        &prior,
        ModelResponse::Decline,
        ModelChangeCause::ProviderDeclined,
    )
    .await;
    prior.backend.replayed_failure.lock().unwrap().take();
    let effect = agent
        .set_model(target(&prior), close_action())
        .await
        .unwrap();
    assert_eq!(effect.identity(), &target(&prior).identity());
    let controls = records(&prior);
    assert_eq!(
        controls.last().unwrap().stage(),
        ConfigurationControlStage::Applied
    );
    assert!(controls
        .iter()
        .all(|r| r.attachment_generation() == controls[0].attachment_generation()));
    agent.close(close_action()).await.unwrap();
}

#[tokio::test]
async fn the_default_backend_declines_the_current_control_as_unsupported() {
    let (agent, prior, _) = prepared(None).await;
    refused_model(
        &agent,
        &prior,
        ModelResponse::Unsupported,
        ModelChangeCause::LiveChangeUnsupported,
    )
    .await;
    agent
        .set_approval_mode(ApprovalMode::Auto, close_action())
        .await
        .unwrap();
    agent.close(close_action()).await.unwrap();
}

#[tokio::test]
async fn a_repeated_model_request_needs_fresh_evidence() {
    let (agent, prior, _) = prepared(None).await;
    refused_model(
        &agent,
        &prior,
        ModelResponse::Decline,
        ModelChangeCause::ProviderDeclined,
    )
    .await;
    let stale = agent
        .set_model(target(&prior), close_action())
        .await
        .unwrap_err();
    assert_eq!(stale.stage(), ProviderOperationStage::EffectUncertain);
    assert_eq!(
        stale.model_change_cause(),
        Some(ModelChangeCause::Interrupted)
    );
    assert_eq!(
        stale.session_state(),
        &ProviderSessionState::CleanupRequired
    );
    assert_eq!(
        records(&prior).last().unwrap().stage(),
        ConfigurationControlStage::Failed
    );
    agent.close(close_action()).await.unwrap();
}

#[tokio::test]
async fn losing_the_control_task_or_native_poll_is_an_interruption() {
    for native in [false, true] {
        let (agent, prior, _) = prepared(None).await;
        let mut chosen = (*target(&prior)).clone();
        if native {
            *prior.backend.response.lock().unwrap() = Some(ModelResponse::Panic);
        } else {
            chosen.normalization = Normalization::PanicIdentity;
        }
        let failure = agent
            .set_model(Arc::new(chosen), close_action())
            .await
            .unwrap_err();
        assert_eq!(
            failure.model_change_cause(),
            Some(ModelChangeCause::Interrupted)
        );
        assert_eq!(failure.stage(), ProviderOperationStage::EffectUncertain);
        assert_eq!(
            failure.session_state(),
            &ProviderSessionState::CleanupRequired
        );
        assert_eq!(
            prior.backend.model_calls.load(Ordering::SeqCst),
            usize::from(native)
        );
        assert_eq!(agent.provider_identity(), prior.identity());
        assert!(matches!(
            agent
                .enqueue(input("fenced", 1), Submitter::owner(close_action()))
                .await,
            Err(AgentError::Closed)
        ));
        agent.close(close_action()).await.unwrap();
    }
}

#[tokio::test]
async fn a_mismatched_model_receipt_keeps_the_provider_answer_cause() {
    let (agent, prior, _) = prepared(None).await;
    *prior.backend.response.lock().unwrap() = Some(ModelResponse::WrongIdentity);
    let failure = agent
        .set_model(target(&prior), close_action())
        .await
        .unwrap_err();
    assert_eq!(
        failure.model_change_cause(),
        Some(ModelChangeCause::ProviderAnswer)
    );
    assert_eq!(failure.stage(), ProviderOperationStage::EffectUncertain);
    assert_model_failed(&prior);
    agent.close(close_action()).await.unwrap();
}

#[tokio::test]
async fn configuration_audit_failures_keep_their_cause_and_effect_stage() {
    for stage in [
        ConfigurationControlStage::Requested,
        ConfigurationControlStage::Acknowledged,
        ConfigurationControlStage::Applied,
    ] {
        let (agent, prior, _) = prepared(None).await;
        *prior.backend.reject_audit.lock().unwrap() = Some(stage);
        let failure = agent
            .set_model(target(&prior), close_action())
            .await
            .unwrap_err();
        assert_eq!(failure.model_change_cause(), Some(ModelChangeCause::Audit));
        let sent = stage != ConfigurationControlStage::Requested;
        assert_eq!(
            failure.stage(),
            if sent {
                ProviderOperationStage::EffectUncertain
            } else {
                ProviderOperationStage::BeforeEffect
            }
        );
        assert_eq!(
            prior.backend.model_calls.load(Ordering::SeqCst),
            usize::from(sent)
        );
        assert_eq!(
            agent
                .session_manager()
                .snapshot()
                .await
                .unwrap()
                .model_change
                .is_some(),
            stage == ConfigurationControlStage::Applied
        );
        agent.close(close_action()).await.unwrap();
    }
}

async fn failing_control(
    agent: &Agent,
    prior: &Provider,
) -> (
    JoinHandle<ProviderOperationResult<ModelChangeEffect>>,
    oneshot::Sender<()>,
) {
    let (entered, started) = oneshot::channel();
    let (release, waiting) = oneshot::channel();
    *prior.backend.model_gate.lock().unwrap() = Some((entered, waiting));
    *prior.backend.replayed_failure.lock().unwrap() = Some(
        ProviderOperationFailure::new(
            AgentError::Transport("audit unavailable".into()),
            ProviderSessionState::Usable,
        )
        .with_model_change_cause(ModelChangeCause::Audit),
    );
    let agent = agent.clone();
    let chosen = target(prior);
    let caller = tokio::spawn(async move { agent.set_model(chosen, close_action()).await });
    timeout(Duration::from_secs(3), started)
        .await
        .unwrap()
        .unwrap();
    (caller, release)
}

#[tokio::test]
async fn a_dropped_model_waiter_does_not_cancel_failure_settlement() {
    let (agent, prior, _) = prepared(None).await;
    let (caller, release) = failing_control(&agent, &prior).await;
    caller.abort();
    assert!(caller.await.unwrap_err().is_cancelled());
    release.send(()).unwrap();
    let next = agent
        .set_model(target(&prior), close_action())
        .await
        .unwrap_err();
    assert_eq!(next.error(), &AgentError::Closed);
    assert_eq!(
        next.model_change_cause(),
        Some(ModelChangeCause::Interrupted)
    );
    assert_model_failed(&prior);
    assert_eq!(
        records(&prior)[1].model_change_cause(),
        Some(ModelChangeCause::Audit)
    );
    assert_eq!(agent.provider_identity(), prior.identity());
    agent.close(close_action()).await.unwrap();
    assert_eq!(prior.backend.closes.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn close_keeps_a_ready_model_failure() {
    let (agent, prior, _) = prepared(None).await;
    let (caller, release) = failing_control(&agent, &prior).await;
    let mut closing = agent.close(close_action());
    assert!(poll_fn(|cx| Poll::Ready(closing.as_mut().poll(cx)))
        .await
        .is_pending());
    release.send(()).unwrap();
    let failure = timeout(Duration::from_secs(3), caller)
        .await
        .unwrap()
        .unwrap()
        .unwrap_err();
    assert_eq!(
        failure.error(),
        &AgentError::Transport("audit unavailable".into())
    );
    assert_eq!(failure.model_change_cause(), Some(ModelChangeCause::Audit));
    assert_eq!(failure.stage(), ProviderOperationStage::EffectUncertain);
    assert_eq!(
        failure.session_state(),
        &ProviderSessionState::CleanupRequired
    );
    timeout(Duration::from_secs(3), closing)
        .await
        .unwrap()
        .unwrap();
    assert_model_failed(&prior);
    assert_eq!(prior.backend.closes.load(Ordering::SeqCst), 1);
}

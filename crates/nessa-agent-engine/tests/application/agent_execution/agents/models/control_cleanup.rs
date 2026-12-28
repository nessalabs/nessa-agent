use super::*;

struct PanicOnCleanup;

impl Drop for PanicOnCleanup {
    fn drop(&mut self) {
        panic!("control cleanup")
    }
}

#[tokio::test]
async fn cleanup_panic_fences_but_keeps_the_primary_failure_and_cause() {
    let cleanup = PanicOnCleanup;
    let operation = poll_fn(move |_| {
        let _held = &cleanup;
        Poll::Ready(Err::<(), _>(
            ProviderOperationFailure::new(AgentError::AuditFailure, ProviderSessionState::Usable)
                .with_model_change_cause(ModelChangeCause::Audit),
        ))
    });
    let failure = supervise_control(operation, || {
        ProviderOperationFailure::new(
            AgentError::SubmissionUnresolved,
            ProviderSessionState::CleanupRequired,
        )
        .with_model_change_cause(ModelChangeCause::Interrupted)
    })
    .await
    .unwrap_err();
    assert_eq!(failure.error(), &AgentError::AuditFailure);
    assert_eq!(failure.model_change_cause(), Some(ModelChangeCause::Audit));
    assert_eq!(failure.stage(), ProviderOperationStage::EffectUncertain);
    assert_eq!(
        failure.session_state(),
        &ProviderSessionState::CleanupRequired
    );
}

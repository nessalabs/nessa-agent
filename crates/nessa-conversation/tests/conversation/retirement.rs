//! Deterministic admission/retirement ordering without timing sleeps.
use super::*;
use crate::application::StopCause;
use crate::conversation_test_support::fixture;
use crate::desktop_runtime::{
    application::{retire, RetirementAudit, RetirementRecord},
    domain::{RetirementRequest, RunningRuntime},
};
use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_agent_ports::agent_execution::providers::SessionCloseRequest;
use std::{future::Future, pin::Pin};
use uuid::Uuid;

#[tokio::test]
async fn retirement_joins_admitted_commands_and_never_reopens_admission() {
    let (service, _, _, _) = fixture(ConversationLimits::default());
    let admitted = service.admit().await.unwrap();
    let retiring = service.clone();
    let task = tokio::spawn(async move { retiring.retire("gateway_upgrade", "upgrade-one").await });
    while service.inner.retirement.get().is_none() {
        tokio::task::yield_now().await;
    }
    assert!(!task.is_finished());
    drop(admitted);
    task.await.unwrap().unwrap();
    assert!(matches!(service.admit().await, Err(Halt::Retired)));
    service
        .retire("gateway_upgrade", "upgrade-one")
        .await
        .unwrap();
}

#[tokio::test(start_paused = true)]
async fn unsettled_admission_refuses_retirement_instead_of_claiming_cleanup() {
    let (service, _, _, _) = fixture(ConversationLimits::default());
    let admitted = service.admit().await.unwrap();
    assert!(matches!(
        service.retire("gateway_upgrade", "upgrade-one").await,
        Err(ConversationError::RetirementAdmission {
            cleanup_error: None
        })
    ));
    drop(admitted);
    service
        .retire("gateway_upgrade", "upgrade-one")
        .await
        .unwrap();
}

#[tokio::test]
async fn retirement_keeps_failed_owner_and_audit_errors_separate() {
    let (service, provider, _, _) = fixture(ConversationLimits::default());
    let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    service
        .create(
            id.clone(),
            ConversationCaller {
                organization_id: OrganizationId::new("org").unwrap(),
                principal_id: PrincipalId::new("person").unwrap(),
                surface_id: "panel".into(),
                action_id: "create".into(),
                person: None,
            },
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    *provider.close_failure.lock().unwrap() = Some(AgentError::CleanupUncertain);
    let error = service
        .retire("gateway_upgrade", "upgrade-one")
        .await
        .unwrap_err();
    assert!(
        matches!(error, ConversationError::Retirement(ref errors) if errors.len() == 1 && errors[0].0 == id.to_string())
    );
    assert_eq!(provider.close_calls.load(Ordering::SeqCst), 1);
    *provider.close_failure.lock().unwrap() = None;
    service
        .retire("gateway_upgrade", "upgrade-one")
        .await
        .unwrap();
    assert!(service.admit().await.is_err());
}

#[tokio::test]
async fn failed_audit_does_not_prevent_cleanup_and_both_failures_are_returned() {
    struct Refuse;
    impl RetirementAudit for Refuse {
        fn record(
            &self,
            record: RetirementRecord,
        ) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send + '_>> {
            assert!(record.cleanup_error.is_some());
            Box::pin(async { Err("audit unavailable".into()) })
        }
    }
    let (service, provider, _, _) = fixture(ConversationLimits::default());
    service
        .create(
            ConversationId::new(&Uuid::new_v4().to_string()).unwrap(),
            ConversationCaller {
                organization_id: OrganizationId::new("org").unwrap(),
                principal_id: PrincipalId::new("person").unwrap(),
                surface_id: "panel".into(),
                action_id: "create".into(),
                person: None,
            },
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    *provider.close_failure.lock().unwrap() = Some(AgentError::CleanupUncertain);
    let request = RetirementRequest::new(
        Uuid::new_v4().to_string(),
        "b".repeat(64),
        INSTANCE.into(),
        "c".repeat(64),
        "d".repeat(64),
    )
    .unwrap();
    let result = retire(
        request.clone(),
        RunningRuntime::new("a".repeat(64), INSTANCE.into(), 123, "c".repeat(64)).unwrap(),
        Some(&service),
        &PresentData,
        &NoBackgroundWork,
        &Refuse,
    )
    .await;
    assert!(!result.retired);
    assert!(result.cleanup_error.is_some());
    assert_eq!(result.audit_error.as_deref(), Some("audit unavailable"));
    assert_eq!(provider.close_calls.load(Ordering::SeqCst), 1);
    let expected = SessionCloseRequest::Explicit(
        ActionContext::new("gateway", "gateway_upgrade", request.id()).unwrap(),
    );
    assert_eq!(provider.close_requests.lock().unwrap()[0], expected);
    *provider.close_failure.lock().unwrap() = None;
    service
        .retire("gateway_upgrade", request.id())
        .await
        .unwrap();
    assert!(provider
        .close_requests
        .lock()
        .unwrap()
        .iter()
        .all(|actual| actual == &expected));
}

#[tokio::test(start_paused = true)]
async fn process_shutdown_still_attempts_cleanup_when_admission_cannot_drain() {
    let (service, provider, _, _) = fixture(ConversationLimits::default());
    service
        .create(
            ConversationId::new(&Uuid::new_v4().to_string()).unwrap(),
            ConversationCaller {
                organization_id: OrganizationId::new("org").unwrap(),
                principal_id: PrincipalId::new("person").unwrap(),
                surface_id: "panel".into(),
                action_id: "create".into(),
                person: None,
            },
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    let admitted = service.admit().await.unwrap();
    assert!(matches!(
        service.shutdown().await,
        Err(ConversationError::RetirementAdmission {
            cleanup_error: None
        })
    ));
    assert_eq!(provider.close_calls.load(Ordering::SeqCst), 1);
    drop(admitted);
}

#[tokio::test]
async fn retirement_joins_an_opening_owner_even_after_its_caller_disconnects() {
    let (service, provider, _, _) = fixture(ConversationLimits::default());
    let (release, held) = tokio::sync::oneshot::channel();
    *provider.open_gate.lock().unwrap() = Some(held);
    let creating = service.clone();
    let create = tokio::spawn(async move {
        creating
            .create(
                ConversationId::new(&Uuid::new_v4().to_string()).unwrap(),
                ConversationCaller {
                    organization_id: OrganizationId::new("org").unwrap(),
                    principal_id: PrincipalId::new("person").unwrap(),
                    surface_id: "panel".into(),
                    action_id: "create".into(),
                    person: None,
                },
                crate::application::RequestedConversation::default(),
            )
            .await
    });
    provider.opening.notified().await;
    create.abort();
    let retiring = service.clone();
    let retirement =
        tokio::spawn(async move { retiring.retire("gateway_upgrade", "upgrade-one").await });
    while service.inner.retirement.get().is_none() {
        tokio::task::yield_now().await;
    }
    assert!(!retirement.is_finished());
    assert_eq!(provider.close_calls.load(Ordering::SeqCst), 0);
    release.send(()).unwrap();
    retirement.await.unwrap().unwrap();
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), 1);
    assert_eq!(provider.close_calls.load(Ordering::SeqCst), 1);
    assert!(service.admit().await.is_err());
}

const INSTANCE: &str = "b4a38c5b-cf70-4d90-9059-7d9a3a51c658";

#[tokio::test(start_paused = true)]
async fn stalled_owner_cannot_starve_other_cleanup_and_retry_retains_original_cause() {
    let (service, provider, _, _) = fixture(ConversationLimits::default());
    let mut ids = Vec::new();
    for _ in 0..2 {
        let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
        ids.push(id.to_string());
        service
            .create(
                id,
                ConversationCaller {
                    organization_id: OrganizationId::new("org").unwrap(),
                    principal_id: PrincipalId::new("person").unwrap(),
                    surface_id: "panel".into(),
                    action_id: "create".into(),
                    person: None,
                },
                crate::application::RequestedConversation::default(),
            )
            .await
            .unwrap();
    }
    let (release, stalled) = tokio::sync::oneshot::channel();
    *provider.close_gate.lock().unwrap() = Some(stalled);
    let error = service
        .retire("gateway_upgrade", "original-upgrade")
        .await
        .unwrap_err();
    assert!(matches!(error, ConversationError::Retirement(ref errors)
        if errors.len() == 1 && ids.contains(&errors[0].0) && errors[0].1.first() == &StopCause::OutOfTime));
    assert_eq!(provider.close_calls.load(Ordering::SeqCst), 2);
    release.send(()).unwrap();
    service
        .retire("gateway_upgrade", "retry-upgrade")
        .await
        .unwrap();
    assert_eq!(
        service.retirement_cause().unwrap().request_id(),
        "original-upgrade"
    );
    assert!(provider
        .close_requests
        .lock()
        .unwrap()
        .iter()
        .all(|request| request
            == &SessionCloseRequest::Explicit(
                ActionContext::new("gateway", "gateway_upgrade", "original-upgrade").unwrap()
            )));
}

#[tokio::test(start_paused = true)]
async fn stalled_opening_owner_cannot_prevent_another_owner_cleanup_or_later_retry() {
    let (service, provider, _, _) = fixture(ConversationLimits::default());
    let actor = ConversationCaller {
        organization_id: OrganizationId::new("org").unwrap(),
        principal_id: PrincipalId::new("person").unwrap(),
        surface_id: "panel".into(),
        action_id: "create".into(),
        person: None,
    };
    service
        .create(
            ConversationId::new(&Uuid::new_v4().to_string()).unwrap(),
            actor.clone(),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    provider.opening.notified().await;
    let blocked_id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    let (release, stalled) = tokio::sync::oneshot::channel();
    *provider.open_gate.lock().unwrap() = Some(stalled);
    let creating = service.clone();
    let creating_id = blocked_id.clone();
    let create = tokio::spawn(async move {
        creating
            .create(
                creating_id,
                actor,
                crate::application::RequestedConversation::default(),
            )
            .await
    });
    provider.opening.notified().await;
    let error = service
        .retire("gateway_upgrade", "opening-upgrade")
        .await
        .unwrap_err();
    assert!(matches!(error, ConversationError::Retirement(ref errors)
        if errors.len() == 1 && errors[0].0 == blocked_id.to_string() && errors[0].1.first() == &StopCause::OutOfTime));
    assert_eq!(provider.close_calls.load(Ordering::SeqCst), 1);
    release.send(()).unwrap();
    create.await.unwrap().unwrap();
    service
        .retire("gateway_upgrade", "later-request")
        .await
        .unwrap();
    assert_eq!(provider.close_calls.load(Ordering::SeqCst), 2);
    assert_eq!(
        service.retirement_cause().unwrap().request_id(),
        "opening-upgrade"
    );
}

/// The conversation store is where it was opened.
struct PresentData;
impl crate::desktop_runtime::application::ConversationData for PresentData {
    fn missing(&self) -> bool {
        false
    }
}

/// ADR 221: a gateway says its data is missing only when nothing it started
/// still holds resources, by the SDK's own cleanup fact, and its data is gone.
/// Which error a failed stop returned decides nothing: a provider may call an
/// unconfirmed cleanup an `AuditFailure`, and a released one may still fail.
#[tokio::test]
async fn data_missing_needs_released_resources_as_well_as_missing_data() {
    use crate::desktop_runtime::domain::RetirementRefusal;
    use nessa_agent_ports::agent_execution::providers::{
        CleanupReport, CloseOutcome, ResourceCleanup,
    };
    struct Accept;
    impl RetirementAudit for Accept {
        fn record(
            &self,
            _: RetirementRecord,
        ) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send + '_>> {
            Box::pin(async { Ok(()) })
        }
    }
    struct Data(bool);
    impl crate::desktop_runtime::application::ConversationData for Data {
        fn missing(&self) -> bool {
            self.0
        }
    }
    let released = |error: AgentError| {
        CleanupReport::new(
            ResourceCleanup::Confirmed(CloseOutcome { forced: false }),
            Err(error),
        )
    };
    let held = |error: AgentError| CleanupReport::unconfirmed(error);

    struct Background(bool);
    impl crate::desktop_runtime::application::BackgroundWork for Background {
        fn may_hold_resources(&self) -> bool {
            self.0
        }
    }

    for (report, missing, warm_up_holds, expected) in [
        (
            released(AgentError::AuditFailure),
            true,
            false,
            RetirementRefusal::DataMissing,
        ),
        (
            released(AgentError::AuditFailure),
            false,
            false,
            RetirementRefusal::NotConfirmed,
        ),
        (
            held(AgentError::CleanupUncertain),
            true,
            false,
            RetirementRefusal::NotConfirmed,
        ),
        // The same variant as the released case, with resources still held.
        (
            held(AgentError::AuditFailure),
            true,
            false,
            RetirementRefusal::NotConfirmed,
        ),
        // Every conversation released, but a warm-up may still hold its agent.
        (
            released(AgentError::AuditFailure),
            true,
            true,
            RetirementRefusal::NotConfirmed,
        ),
    ] {
        let (service, provider, _, _) = fixture(ConversationLimits::default());
        service
            .create(
                ConversationId::new(&Uuid::new_v4().to_string()).unwrap(),
                ConversationCaller {
                    organization_id: OrganizationId::new("org").unwrap(),
                    principal_id: PrincipalId::new("person").unwrap(),
                    surface_id: "panel".into(),
                    action_id: "create".into(),
                    person: None,
                },
                crate::application::RequestedConversation::default(),
            )
            .await
            .unwrap();
        let described = format!("{report:?} missing={missing} warm_up={warm_up_holds}");
        provider.close_reports.lock().unwrap().push_back(report);
        let result = retire(
            RetirementRequest::new(
                Uuid::new_v4().to_string(),
                "b".repeat(64),
                INSTANCE.into(),
                "c".repeat(64),
                "d".repeat(64),
            )
            .unwrap(),
            RunningRuntime::new("a".repeat(64), INSTANCE.into(), 123, "c".repeat(64)).unwrap(),
            Some(&service),
            &Data(missing),
            &Background(warm_up_holds),
            &Accept,
        )
        .await;
        assert!(!result.retired, "{described}");
        assert_eq!(result.refusal, Some(expected), "{described}");
    }
}

/// ADR 221: an agent whose provider is still starting may have a process
/// running before the SDK's cleanup fact is armed, so a retirement that stops
/// it mid-launch is never `data_missing`, even with the data gone.
#[tokio::test(start_paused = true)]
async fn an_agent_still_starting_is_never_data_missing() {
    use crate::desktop_runtime::domain::RetirementRefusal;
    struct Accept;
    impl RetirementAudit for Accept {
        fn record(
            &self,
            _: RetirementRecord,
        ) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send + '_>> {
            Box::pin(async { Ok(()) })
        }
    }
    struct MissingData;
    impl crate::desktop_runtime::application::ConversationData for MissingData {
        fn missing(&self) -> bool {
            true
        }
    }
    let (service, provider, _, _) = fixture(ConversationLimits::default());
    let (release, stalled) = tokio::sync::oneshot::channel();
    *provider.open_gate.lock().unwrap() = Some(stalled);
    service
        .create(
            ConversationId::new(&Uuid::new_v4().to_string()).unwrap(),
            ConversationCaller {
                organization_id: OrganizationId::new("org").unwrap(),
                principal_id: PrincipalId::new("person").unwrap(),
                surface_id: "panel".into(),
                action_id: "create".into(),
                person: None,
            },
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    provider.opening.notified().await;

    let result = retire(
        RetirementRequest::new(
            Uuid::new_v4().to_string(),
            "b".repeat(64),
            INSTANCE.into(),
            "c".repeat(64),
            "d".repeat(64),
        )
        .unwrap(),
        RunningRuntime::new("a".repeat(64), INSTANCE.into(), 123, "c".repeat(64)).unwrap(),
        Some(&service),
        &MissingData,
        &NoBackgroundWork,
        &Accept,
    )
    .await;
    assert!(!result.retired);
    assert_eq!(result.refusal, Some(RetirementRefusal::NotConfirmed));
    let _ = release.send(());
}

/// ADR 221: an opening that has not settled may already hold what it launched,
/// so it counts as holding resources.
#[tokio::test]
async fn an_unsettled_opening_counts_as_holding_resources() {
    let (service, _, _, _) = fixture(ConversationLimits::default());
    assert!(!service.owns_unreleased_resources().await);
    service.inner.conversations.lock().await.insert(
        ConversationId::new(&Uuid::new_v4().to_string()).unwrap(),
        Arc::new(Slot {
            acquisition: Arc::new(crate::application::service::OpeningResources::default()),
            value: OnceCell::new(),
            ready: Notify::new(),
            started: AtomicBool::new(true),
            stopping: AtomicBool::new(false),
            touched: std::sync::atomic::AtomicU64::new(0),
            closing: std::sync::atomic::AtomicBool::new(false),
            closing_changes: tokio::sync::Mutex::new(()),
            asking_again: AtomicBool::new(false),
            offered: std::sync::Mutex::new(None),
        }),
    );
    assert!(service.owns_unreleased_resources().await);
}

/// ADR 221: a retirement whose admission could not drain may still be running
/// admitted work, so it is never `data_missing`, even with nothing opened and
/// the data gone.
#[tokio::test(start_paused = true)]
async fn an_admission_that_could_not_drain_is_never_data_missing() {
    use crate::desktop_runtime::domain::RetirementRefusal;
    struct Accept;
    impl RetirementAudit for Accept {
        fn record(
            &self,
            _: RetirementRecord,
        ) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send + '_>> {
            Box::pin(async { Ok(()) })
        }
    }
    struct MissingData;
    impl crate::desktop_runtime::application::ConversationData for MissingData {
        fn missing(&self) -> bool {
            true
        }
    }
    let (service, _, _, _) = fixture(ConversationLimits::default());
    let admitted = service.admit().await.unwrap();
    let result = retire(
        RetirementRequest::new(
            Uuid::new_v4().to_string(),
            "b".repeat(64),
            INSTANCE.into(),
            "c".repeat(64),
            "d".repeat(64),
        )
        .unwrap(),
        RunningRuntime::new("a".repeat(64), INSTANCE.into(), 123, "c".repeat(64)).unwrap(),
        Some(&service),
        &MissingData,
        &NoBackgroundWork,
        &Accept,
    )
    .await;
    drop(admitted);
    assert!(!result.retired);
    assert_eq!(result.refusal, Some(RetirementRefusal::NotConfirmed));
}

/// Nothing runs outside the conversations.
struct NoBackgroundWork;
impl crate::desktop_runtime::application::BackgroundWork for NoBackgroundWork {
    fn may_hold_resources(&self) -> bool {
        false
    }
}

/// Every stop saves its end through the one record store, so stopping
/// thousands at once leaves each waiting behind all the others and every one
/// runs out of its budget. Retirement stops a bounded number at once, and
/// still stops every owner.
#[tokio::test]
async fn retirement_stops_a_bounded_number_of_owners_at_once() {
    let owners = super::RETIRING_AT_ONCE * 2 + 3;
    let (service, provider, _, _) = fixture(ConversationLimits {
        max_conversations: owners,
        ..ConversationLimits::default()
    });
    provider.slow_close.store(true, Ordering::SeqCst);
    for n in 0..owners {
        service
            .create(
                ConversationId::new(&Uuid::new_v4().to_string()).unwrap(),
                ConversationCaller {
                    organization_id: OrganizationId::new("org").unwrap(),
                    principal_id: PrincipalId::new("person").unwrap(),
                    surface_id: "panel".into(),
                    action_id: format!("create-{n}"),
                    person: None,
                },
                crate::application::RequestedConversation::default(),
            )
            .await
            .unwrap();
    }
    service
        .retire("gateway_upgrade", "many-owners")
        .await
        .unwrap();
    assert_eq!(provider.close_calls.load(Ordering::SeqCst), owners);
    let most = provider.most_closing.load(Ordering::SeqCst);
    assert!(
        most <= super::RETIRING_AT_ONCE,
        "{most} closes ran at once, more than {}",
        super::RETIRING_AT_ONCE
    );
    assert!(most > 1, "closes still run beside each other");
}

#[tokio::test]
async fn agents_that_will_not_stop_do_not_hold_back_the_other_stops() {
    // Every place is taken by an agent that will not answer its close; the
    // owners after them still start stopping long before those run out of
    // their budgets.
    let owners = super::RETIRING_AT_ONCE + 3;
    let (service, provider, _, _) = fixture(ConversationLimits {
        max_conversations: owners,
        ..ConversationLimits::default()
    });
    *provider.stalled_closes.lock().unwrap() = super::RETIRING_AT_ONCE;
    for n in 0..owners {
        service
            .create(
                ConversationId::new(&Uuid::new_v4().to_string()).unwrap(),
                ConversationCaller {
                    organization_id: OrganizationId::new("org").unwrap(),
                    principal_id: PrincipalId::new("person").unwrap(),
                    surface_id: "panel".into(),
                    action_id: format!("create-{n}"),
                    person: None,
                },
                crate::application::RequestedConversation::default(),
            )
            .await
            .unwrap();
    }
    let retiring = {
        let service = service.clone();
        tokio::spawn(async move { service.retire("gateway_upgrade", "stalled-owners").await })
    };
    tokio::time::timeout(Duration::from_secs(5), async {
        while provider.close_calls.load(Ordering::SeqCst) < owners {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("every owner starts stopping while the stalled ones still wait");
    provider.closes_released.store(true, Ordering::SeqCst);
    provider.close_release.notify_waiters();
    retiring.await.unwrap().unwrap();
    assert_eq!(provider.close_calls.load(Ordering::SeqCst), owners);
}

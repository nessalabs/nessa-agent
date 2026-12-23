//! Confirmed physical release remains authoritative through stop, late cleanup, and drop.
use super::*;
use crate::agent_execution::sessions::RuntimeMessageCommitClock;
use crate::agent_execution::{
    providers::ResourceCleanup,
    sessions::{
        SessionLoad, SessionSaveGeneration, SessionSaveReceipt, SessionSaveUnit, SessionStorage,
        SessionStorageLease, StorageFuture,
    },
};
use nessa_agent_domain::agent_execution::sessions::SessionId;
use std::{
    future::{poll_fn, Future},
    sync::Arc,
    task::Poll,
};

struct TrackedStorage {
    backing: InMemoryStorage,
    dropped: StateMutex<Option<oneshot::Sender<()>>>,
}
struct TrackedLease {
    backing: Box<dyn SessionStorageLease>,
    dropped: Option<oneshot::Sender<()>>,
}
impl Drop for TrackedLease {
    fn drop(&mut self) {
        if let Some(dropped) = self.dropped.take() {
            let _ = dropped.send(());
        }
    }
}
impl SessionStorage for TrackedStorage {
    fn open(&self, id: SessionId) -> StorageFuture<'_, Box<dyn SessionStorageLease>> {
        Box::pin(async {
            Ok(Box::new(TrackedLease {
                backing: self.backing.open(id).await?,
                dropped: self.dropped.lock().unwrap().take(),
            }) as Box<dyn SessionStorageLease>)
        })
    }
}
impl SessionStorageLease for TrackedLease {
    fn load(&self) -> StorageFuture<'_, SessionLoad> {
        self.backing.load()
    }
    fn save_changes(
        &self,
        binding: SessionSaveGeneration,
        units: Vec<SessionSaveUnit>,
    ) -> StorageFuture<'_, SessionSaveReceipt> {
        self.backing.save_changes(binding, units)
    }
    fn erase(&self) -> StorageFuture<'_, ()> {
        self.backing.erase()
    }
}
fn confirmed(audit_failed: bool) -> CleanupReport {
    CleanupReport::new(
        ResourceCleanup::Confirmed(CloseOutcome { forced: false }),
        if audit_failed {
            Err(AgentError::AuditFailure)
        } else {
            Ok(())
        },
    )
}

#[tokio::test]
async fn confirmed_control_then_last_agent_drop_releases_lease_without_closing_again() {
    for audit_failed in [false, true] {
        let (dropped, released) = oneshot::channel();
        let storage = Arc::new(TrackedStorage {
            backing: InMemoryStorage::new(),
            dropped: StateMutex::new(Some(dropped)),
        });
        let id = SessionId::new("confirmed-drop").unwrap();
        let manager = SessionManager::open(
            Some(id.clone()),
            storage.clone(),
            Arc::new(RuntimeMessageCommitClock::new()),
        )
        .await
        .unwrap();
        let backend = Arc::new(Backend::default());
        let agent = attached_agent(Arc::new(Provider(backend.clone())), manager)
            .await
            .unwrap();
        let control = agent.accept_control().unwrap();
        assert_eq!(
            agent
                .run_control(control, async {
                    Err::<(), _>(ProviderOperationFailure::new(
                        AgentError::StalePermission,
                        ProviderSessionState::CleanupReported(confirmed(audit_failed)),
                    ))
                })
                .await,
            Err(AgentError::StalePermission)
        );
        drop(agent);
        timeout(Duration::from_secs(2), released)
            .await
            .unwrap()
            .unwrap();
        assert!(
            backend.closes.lock().unwrap().is_empty(),
            "operation already confirmed release; drop must not call provider again"
        );
        let lease = storage.open(id).await.unwrap();
        drop(lease);
    }
}

#[tokio::test]
async fn late_confirmation_updates_only_the_current_physical_attempt() {
    for (audit_failed, prior_audit_failed) in
        [(false, false), (true, false), (false, true), (true, true)]
    {
        for cleanup_in_flight in [false, true] {
            for explicit in [false, true] {
                let backend = Arc::new(Backend::default());
                let audit = Arc::new(CountingAudit::default());
                let manager = SessionManager::open(
                    None,
                    Arc::new(InMemoryStorage::new()),
                    Arc::new(RuntimeMessageCommitClock::new()),
                )
                .await
                .unwrap();
                let agent = attached_agent_with_audit(
                    Arc::new(Provider(backend.clone())),
                    manager,
                    audit.clone(),
                )
                .await
                .unwrap();
                let initial_audits = audit.0.load(Ordering::SeqCst);
                backend.fail_cleanup_once.store(true, Ordering::SeqCst);
                if prior_audit_failed {
                    *backend.cleanup_report.lock().unwrap() = Some(CleanupReport::new(
                        ResourceCleanup::Unconfirmed(AgentError::CleanupUncertain),
                        Err(AgentError::AuditFailure),
                    ));
                }
                let admission = agent.accept_control().unwrap();
                let (release_control, waiting) = oneshot::channel();
                let reported = confirmed(audit_failed);
                let expected = confirmed(audit_failed || prior_audit_failed)
                    .with_operation_failure(Some(AgentError::CleanupUncertain));
                let control = agent.run_control(admission.clone(), async {
                    waiting.await.unwrap();
                    Err::<(), _>(ProviderOperationFailure::new(
                        AgentError::StalePermission,
                        ProviderSessionState::CleanupReported(reported),
                    ))
                });
                tokio::pin!(control);
                assert!(poll_fn(|cx| Poll::Ready(control.as_mut().poll(cx)))
                    .await
                    .is_pending());
                let (finished, cleanup_finished) = oneshot::channel();
                *backend.cleanup_finished.lock().unwrap() = Some(finished);
                let (entered, started) = oneshot::channel();
                *backend.cleanup_started.lock().unwrap() = Some(entered);
                let release_cleanup = if cleanup_in_flight {
                    let (release, waiting) = oneshot::channel();
                    *backend.cleanup_gate.lock().unwrap() = Some(waiting);
                    Some(release)
                } else {
                    None
                };
                let close_actor = ActionContext::new("owner", "phone", "concurrent-close").unwrap();
                let request = if explicit {
                    SessionCloseRequest::Explicit(close_actor)
                } else {
                    SessionCloseRequest::ExecutionFailed
                };
                let attempt = agent.start_shutdown(request.clone());
                started.await.unwrap();
                let historical = if cleanup_in_flight {
                    None
                } else {
                    let failed = attempt.clone().wait_physical().await;
                    assert!(!failed.is_confirmed());
                    assert_eq!(agent.inner.lifecycle.complete_stop(&attempt).await, failed);
                    Some(failed)
                };
                release_control.send(()).unwrap();
                assert_eq!(control.await, Err(AgentError::StalePermission));
                if let Some(release) = release_cleanup {
                    release.send(()).unwrap();
                }
                timeout(Duration::from_secs(2), cleanup_finished)
                    .await
                    .unwrap()
                    .unwrap();
                let current = if let Some(historical) = historical {
                    assert_eq!(
                        attempt.clone().wait_physical().await,
                        historical,
                        "a finalized physical attempt keeps its immutable result"
                    );
                    let retry = agent.start_shutdown(SessionCloseRequest::Explicit(actor()));
                    let waiter = agent.start_shutdown(SessionCloseRequest::ExecutionFailed);
                    let (retry_result, waiter_result) = tokio::join!(
                        agent.inner.lifecycle.complete_stop(&retry),
                        agent.inner.lifecycle.complete_stop(&waiter)
                    );
                    assert_eq!(retry_result, waiter_result);
                    assert_eq!(
                        retry.request, request,
                        "a physical retry keeps the first cause"
                    );
                    retry
                } else {
                    attempt.clone()
                };
                let result = timeout(Duration::from_secs(2), current.clone().wait_physical())
                    .await
                    .unwrap();
                assert_eq!(
                    result, expected,
                    "same attachment confirmation must update the shared close result"
                );
                assert_eq!(agent.inner.lifecycle.complete_stop(&current).await, result);
                assert_eq!(
                    audit.0.load(Ordering::SeqCst),
                    initial_audits,
                    "physical retry must not redeliver attachment evidence"
                );
                drop(admission);
                assert!(!agent.inner.lifecycle.attachment_needs_cleanup());
                assert_eq!(
                    agent.inner.lifecycle.is_closed(),
                    audit_failed || prior_audit_failed
                );
                assert_eq!(*backend.closes.lock().unwrap(), vec![request]);
            }
        }
    }
}

#[tokio::test]
async fn delayed_old_finalizer_cannot_publish_over_a_physical_retry() {
    let backend = Arc::new(Backend::default());
    backend.fail_cleanup_once.store(true, Ordering::SeqCst);
    let audit = Arc::new(CountingAudit::default());
    let manager = SessionManager::open(
        None,
        Arc::new(InMemoryStorage::new()),
        Arc::new(RuntimeMessageCommitClock::new()),
    )
    .await
    .unwrap();
    let agent =
        attached_agent_with_audit(Arc::new(Provider(backend.clone())), manager, audit.clone())
            .await
            .unwrap();
    let initial_audits = audit.0.load(Ordering::SeqCst);
    let first_actor = ActionContext::new("owner", "phone", "first-stop").unwrap();
    let first_request = SessionCloseRequest::Explicit(first_actor);
    let first = agent.start_shutdown(first_request.clone());
    let first_physical = first.clone().wait_physical().await;
    assert!(!first_physical.is_confirmed());

    let (entered, paused) = oneshot::channel();
    let (release, waiting) = oneshot::channel();
    agent
        .inner
        .lifecycle
        .pause_next_stop_finalization(entered, waiting);
    let lifecycle = agent.inner.lifecycle.clone();
    let old = first.clone();
    let old_finalizer = tokio::spawn(async move { lifecycle.complete_stop(&old).await });
    paused.await.unwrap();

    let (release_cleanup, cleanup_waiting) = oneshot::channel();
    *backend.cleanup_gate.lock().unwrap() = Some(cleanup_waiting);
    let retry = agent.start_shutdown(SessionCloseRequest::Explicit(actor()));
    let retry_waiter = agent.start_shutdown(SessionCloseRequest::ExecutionFailed);
    assert_eq!(retry.attempt_id, retry_waiter.attempt_id);
    assert_ne!(retry.attempt_id, first.attempt_id);
    assert_eq!(retry.request, first_request);
    assert!(agent
        .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
        .is_err());
    release_cleanup.send(()).unwrap();
    let retry_result = agent.inner.lifecycle.complete_stop(&retry).await;
    assert!(retry_result.is_confirmed());
    assert_eq!(
        agent.inner.lifecycle.complete_stop(&retry_waiter).await,
        retry_result
    );

    release.send(()).unwrap();
    assert_eq!(old_finalizer.await.unwrap(), first_physical);
    assert_eq!(first.clone().wait_physical().await, first_physical);
    assert_eq!(audit.0.load(Ordering::SeqCst), initial_audits);
    assert_eq!(
        *backend.closes.lock().unwrap(),
        vec![first_request.clone(), first_request]
    );
}

#[tokio::test]
async fn repeated_confirmation_keeps_distinct_failures_without_growing_history() {
    for audit in [false, true] {
        let agent = agent().await;
        let admission = agent.accept_control().unwrap();
        let first_error = AgentError::Provider {
            code: -32041,
            diagnostic: None,
        };
        let second_error = AgentError::Provider {
            code: -32042,
            diagnostic: None,
        };
        let first = if audit {
            CleanupReport::new(
                ResourceCleanup::Confirmed(CloseOutcome { forced: false }),
                Err(first_error),
            )
        } else {
            confirmed(false).with_operation_failure(Some(first_error))
        };
        let second = if audit {
            CleanupReport::new(
                ResourceCleanup::Confirmed(CloseOutcome { forced: false }),
                Err(second_error),
            )
        } else {
            confirmed(false).with_operation_failure(Some(second_error))
        };
        agent
            .inner
            .lifecycle
            .record_control_state(&admission, &ProviderSessionState::CleanupReported(first));
        agent.inner.lifecycle.record_control_state(
            &admission,
            &ProviderSessionState::CleanupReported(second.clone()),
        );
        let attempt = agent.start_shutdown(SessionCloseRequest::Explicit(actor()));
        let combined = attempt.clone().wait_physical().await;
        for _ in 0..3 {
            agent.inner.lifecycle.record_control_state(
                &admission,
                &ProviderSessionState::CleanupReported(second.clone()),
            );
            assert_eq!(
                attempt.clone().wait_physical().await,
                combined,
                "reobserving known cleanup evidence must not append the same failure again"
            );
            assert_eq!(
                agent.inner.lifecycle.complete_stop(&attempt).await,
                combined,
                "finalizing the same report must preserve identical evidence"
            );
        }
        drop(admission);
        let close = agent.close(actor()).await;
        assert_eq!(close.is_err(), audit);
    }
}

#[tokio::test]
async fn cycle9_old_cleanup_ticket_cannot_publish_after_replacement_start() {
    let backend = Arc::new(Backend::default());
    let manager = SessionManager::open(
        None,
        Arc::new(InMemoryStorage::new()),
        Arc::new(RuntimeMessageCommitClock::new()),
    )
    .await
    .unwrap();
    let agent = attached_agent(Arc::new(Provider(backend)), manager)
        .await
        .unwrap();
    let old = agent.start_shutdown(SessionCloseRequest::Explicit(actor()));
    assert!(timeout(
        Duration::from_secs(2),
        agent.inner.lifecycle.complete_stop(&old)
    )
    .await
    .unwrap()
    .is_confirmed());
    let auth = agent
        .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
        .unwrap();
    timeout(
        Duration::from_secs(2),
        agent.start_attachment(auth).unwrap().wait(),
    )
    .await
    .unwrap()
    .unwrap();
    let called = std::sync::atomic::AtomicBool::new(false);
    let result = agent
        .inner
        .lifecycle
        .record_cleanup_proof(&old, async {
            called.store(true, std::sync::atomic::Ordering::SeqCst);
            Ok(())
        })
        .await;
    assert!(matches!(
        result,
        Err(AgentError::AttachmentAuthorizationStale)
    ));
    assert!(
        !called.load(std::sync::atomic::Ordering::SeqCst),
        "stale close cannot execute proof publication"
    );
    timeout(Duration::from_secs(2), agent.close(actor()))
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn cycle9_cleanup_proof_writer_precedes_replacement_retirement() {
    let backend = Arc::new(Backend::default());
    let manager = SessionManager::open(
        None,
        Arc::new(InMemoryStorage::new()),
        Arc::new(RuntimeMessageCommitClock::new()),
    )
    .await
    .unwrap();
    let agent = attached_agent(Arc::new(Provider(backend)), manager)
        .await
        .unwrap();
    let old = agent.start_shutdown(SessionCloseRequest::Explicit(actor()));
    assert!(timeout(
        Duration::from_secs(2),
        agent.inner.lifecycle.complete_stop(&old)
    )
    .await
    .unwrap()
    .is_confirmed());
    let (entered, writing) = oneshot::channel();
    let (release, held) = oneshot::channel();
    let lifecycle = agent.inner.lifecycle.clone();
    let proof = tokio::spawn(async move {
        lifecycle
            .record_cleanup_proof(&old, async {
                entered.send(()).unwrap();
                held.await.unwrap();
                Ok(())
            })
            .await
    });
    timeout(Duration::from_secs(2), writing)
        .await
        .unwrap()
        .unwrap();
    let auth = agent
        .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
        .unwrap();
    let wait = agent.start_attachment(auth).unwrap();
    let called = std::sync::atomic::AtomicBool::new(false);
    let blocked = {
        let transition = agent
            .inner
            .lifecycle
            .run_attachment_transition(wait.generation, async {
                called.store(true, std::sync::atomic::Ordering::SeqCst);
                Ok::<_, AgentError>(())
            });
        tokio::pin!(transition);
        poll_fn(|cx| Poll::Ready(transition.as_mut().poll(cx)))
            .await
            .is_pending()
    };
    // Settle both actual owners before asserting the captured ordering.
    release.send(()).unwrap();
    timeout(Duration::from_secs(2), proof)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    timeout(Duration::from_secs(2), wait.wait())
        .await
        .unwrap()
        .unwrap();
    timeout(Duration::from_secs(2), agent.close(actor()))
        .await
        .unwrap()
        .unwrap();
    assert!(
        blocked,
        "replacement retirement cannot overtake an in-flight proof writer"
    );
    assert!(!called.load(std::sync::atomic::Ordering::SeqCst));
}

#[tokio::test]
async fn cycle10_old_cleanup_ticket_cannot_publish_after_no_acquisition_evidence() {
    for abandon in [false, true] {
        let backend = Arc::new(Backend::default());
        let manager = SessionManager::open(
            None,
            Arc::new(InMemoryStorage::new()),
            Arc::new(RuntimeMessageCommitClock::new()),
        )
        .await
        .unwrap();
        let agent = attached_agent(Arc::new(Provider(backend)), manager)
            .await
            .unwrap();
        let old = agent.start_shutdown(SessionCloseRequest::Explicit(actor()));
        assert!(timeout(
            Duration::from_secs(2),
            agent.inner.lifecycle.complete_stop(&old)
        )
        .await
        .unwrap()
        .is_confirmed());
        let mut authorization = Some(
            agent
                .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
                .unwrap(),
        );
        if abandon {
            drop(authorization.take());
            timeout(Duration::from_secs(2), async {
                while agent.attachment_status().phase() == AttachmentPhase::Waiting {
                    tokio::task::yield_now().await;
                }
            })
            .await
            .unwrap();
        }
        let current = agent.start_shutdown(SessionCloseRequest::Explicit(actor()));
        assert_eq!(
            old.provider_generation, current.provider_generation,
            "neither authorization path acquires another provider generation"
        );
        assert!(timeout(
            Duration::from_secs(2),
            agent.inner.lifecycle.complete_stop(&current)
        )
        .await
        .unwrap()
        .is_confirmed());
        let called = std::sync::atomic::AtomicBool::new(false);
        let stale = agent
            .inner
            .lifecycle
            .record_cleanup_proof(&old, async {
                called.store(true, std::sync::atomic::Ordering::SeqCst);
                Ok(())
            })
            .await;
        assert!(matches!(
            stale,
            Err(AgentError::AttachmentAuthorizationStale)
        ));
        assert!(
            !called.load(std::sync::atomic::Ordering::SeqCst),
            "old proof writer cannot bypass a newer mandatory evidence obligation"
        );
        agent
            .inner
            .lifecycle
            .record_cleanup_proof(&current, async {
                called.store(true, std::sync::atomic::Ordering::SeqCst);
                Ok(())
            })
            .await
            .unwrap();
        assert!(called.load(std::sync::atomic::Ordering::SeqCst));
        drop(authorization);
    }
}

#[tokio::test]
async fn a_close_joining_a_self_stop_records_its_own_cleanup_proof() {
    let backend = Arc::new(Backend::default());
    let manager = SessionManager::open(
        None,
        Arc::new(InMemoryStorage::new()),
        Arc::new(RuntimeMessageCommitClock::new()),
    )
    .await
    .unwrap();
    let agent = attached_agent(Arc::new(Provider(backend)), manager)
        .await
        .unwrap();
    let control = agent.accept_control().unwrap();
    assert_eq!(
        agent
            .run_control(control, async {
                Err::<(), _>(ProviderOperationFailure::new(
                    AgentError::StalePermission,
                    ProviderSessionState::CleanupRequired,
                ))
            })
            .await,
        Err(AgentError::StalePermission)
    );
    assert!(agent.inner.lifecycle.awaits_close());
    let (closer, attempt) = agent.inner.lifecycle.start_close(actor(), true);
    assert!(timeout(
        Duration::from_secs(2),
        agent.inner.lifecycle.complete_stop(&attempt)
    )
    .await
    .unwrap()
    .is_confirmed());
    let called = std::sync::atomic::AtomicBool::new(false);
    agent
        .inner
        .lifecycle
        .record_cleanup_proof(&attempt, async {
            called.store(true, std::sync::atomic::Ordering::SeqCst);
            Ok(())
        })
        .await
        .expect("the close's own retirement is not a newer owner");
    closer.leave().await;
    assert!(called.load(std::sync::atomic::Ordering::SeqCst));
    let auth = agent
        .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
        .expect("the chat opens again at once");
    timeout(
        Duration::from_secs(2),
        agent.start_attachment(auth).unwrap().wait(),
    )
    .await
    .unwrap()
    .unwrap();
    let replaced = agent
        .inner
        .lifecycle
        .record_cleanup_proof(&attempt, async { Ok(()) })
        .await;
    assert!(matches!(
        replaced,
        Err(AgentError::AttachmentAuthorizationStale)
    ));
    timeout(Duration::from_secs(2), agent.close(actor()))
        .await
        .unwrap()
        .unwrap();
}

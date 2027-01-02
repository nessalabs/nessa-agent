use super::*;
use crate::core::{Outcome, ShutdownFailure, ShutdownStage};
use crate::env::{MockEnv, Stage, STAGE};
use axum::{serve::Listener, Router};
use nessa_auth_pairing::application::pairing::PairingWorkerFault;
use std::future::Ready;
use std::io::Result as IoResult;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::Poll;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot::Sender;
use tokio::sync::{oneshot, Notify};

pub(super) fn failure(result: Result<(), RunError>) -> ShutdownFailure {
    match result {
        Err(RunError::Shutdown(Some(failure))) => failure,
        other => panic!("expected an unconfirmed shutdown report: {other:?}"),
    }
}

fn only_conversations_failed(result: Result<(), RunError>) -> ConversationError {
    let failure = failure(result);
    let report = failure.report();
    assert_eq!(report.stage(), ShutdownStage::Complete);
    assert!(report.readers().confirmed());
    assert!(report.webhooks().is_ok());
    assert!(report.servers().is_ok() && report.native().is_ok());
    report
        .conversations()
        .failed()
        .cloned()
        .expect("conversation cleanup failed")
}

fn report_with(conversations: Result<(), ConversationError>) -> ShutdownReport {
    let mut report = ShutdownReport::default();
    report.observe_record(Ok(()));
    report.observe_catalogue(Ok(()));
    report.observe_webhooks(Ok(()));
    report.observe_review_audit(Ok(()));
    report.observe_conversations(conversations);
    report.observe_servers(Ok(()));
    report.observe_native(Ok(()));
    report
}

fn confirmed_slot() -> ReportSlot {
    Mutex::new(Some(report_with(Ok(()))))
}

async fn mcp_cleanup_stage(conversation_failure: bool) {
    let report = Arc::new(Mutex::new(None));
    let entered = Arc::new(Notify::new());
    let (release, gate) = oneshot::channel();
    let task_report = report.clone();
    let task_entered = entered.clone();
    let task = tokio::spawn(async move {
        let conversations = if conversation_failure {
            Some(std::future::ready(Err(ConversationError::Audit)))
        } else {
            None::<Ready<Result<(), ConversationError>>>
        };
        passive_cleanup(
            None,
            &task_report,
            None,
            async { Ok(()) },
            async { Ok(()) },
            conversations,
            async {
                task_entered.notify_one();
                gate.await.unwrap();
                Ok(())
            },
            std::future::ready(Ok(())),
            Duration::from_secs(30),
        )
        .await;
    });
    let entered = tokio::time::timeout(Duration::from_secs(1), entered.notified())
        .await
        .is_ok();
    let pending = report.lock().unwrap().as_ref().is_some_and(|report| {
        report.stage() == ShutdownStage::Servers
            && report.readers().confirmed()
            && if conversation_failure {
                matches!(
                    report.conversations(),
                    Outcome::Failed(ConversationError::Audit)
                )
            } else {
                report.conversations().is_ok()
            }
    });
    let unfinished = !task.is_finished();
    let released = release.send(()).is_ok();
    task.await.unwrap();
    assert!(
        entered,
        "MCP stop must run even without conversations or after conversation failure"
    );
    assert!(
        released,
        "MCP stage must remain held until explicitly released"
    );
    assert!(
        pending,
        "MCP stage publishes and retains the known conversation outcome"
    );
    assert!(unfinished, "MCP drain remains joined");
    if conversation_failure {
        assert!(matches!(
            only_conversations_failed(shutdown_result(&report)),
            ConversationError::Audit
        ));
    } else {
        assert!(shutdown_result(&report).is_ok());
    }
}

#[tokio::test]
async fn mcp_drain_is_joined_without_conversations() {
    mcp_cleanup_stage(false).await;
}

#[tokio::test]
async fn conversation_failure_waits_for_mcp_drain_before_publication() {
    mcp_cleanup_stage(true).await;
}

fn assert_unreported_servers(
    report: &ReportSlot,
    reader_failure: bool,
    conversation_failure: bool,
) {
    let failure = failure(shutdown_result(report));
    let report = failure.report();
    assert_eq!(report.stage(), ShutdownStage::Servers);
    assert!(!report.servers().is_known());
    assert!(!report.native().is_known());
    assert_eq!(
        report.readers().record(),
        &if reader_failure {
            Outcome::Failed(RecordReadError::WorkerPanicked)
        } else {
            Outcome::Ok
        }
    );
    assert_eq!(report.readers().catalogue(), &Outcome::Ok);
    assert!(!report.readers().deadline_exceeded());
    if conversation_failure {
        assert!(matches!(
            report.conversations(),
            Outcome::Failed(ConversationError::Audit)
        ));
    } else {
        assert!(report.conversations().is_ok());
    }
}

#[tokio::test]
async fn mcp_drain_panic_retains_known_cleanup_outcomes() {
    for reader_failure in [false, true] {
        for conversation_failure in [true, false] {
            let report = Arc::new(Mutex::new(None));
            let task_report = report.clone();
            let task = tokio::spawn(async move {
                passive_cleanup(
                    None,
                    &task_report,
                    None,
                    async {
                        if reader_failure {
                            Err(RecordReadError::WorkerPanicked)
                        } else {
                            Ok(())
                        }
                    },
                    async { Ok(()) },
                    Some(async {
                        if conversation_failure {
                            Err(ConversationError::Audit)
                        } else {
                            Ok(())
                        }
                    }),
                    async { panic!("MCP drain fault") },
                    std::future::ready(Ok(())),
                    Duration::from_secs(30),
                )
                .await;
            });
            assert!(task.await.unwrap_err().is_panic());
            assert_unreported_servers(&report, reader_failure, conversation_failure);
        }
    }
}

#[tokio::test]
async fn cancelled_mcp_drain_retains_known_cleanup_outcomes() {
    for reader_failure in [false, true] {
        for conversation_failure in [true, false] {
            let report = Mutex::new(None);
            {
                let stop = passive_cleanup(
                    None,
                    &report,
                    None,
                    async {
                        if reader_failure {
                            Err(RecordReadError::WorkerPanicked)
                        } else {
                            Ok(())
                        }
                    },
                    async { Ok(()) },
                    Some(async {
                        if conversation_failure {
                            Err(ConversationError::Audit)
                        } else {
                            Ok(())
                        }
                    }),
                    std::future::pending(),
                    std::future::ready(Ok(())),
                    Duration::from_secs(30),
                );
                tokio::pin!(stop);
                assert!(
                    std::future::poll_fn(|cx| Poll::Ready(stop.as_mut().poll(cx).is_pending()))
                        .await
                );
            }
            assert_unreported_servers(&report, reader_failure, conversation_failure);
        }
    }
}

#[tokio::test]
async fn shutdown_stops_connection_admission_before_a_blocked_reader_drains() {
    struct ObservedListener {
        inner: Option<TcpListener>,
        closed: Option<Sender<()>>,
    }
    impl Listener for ObservedListener {
        type Io = TcpStream;
        type Addr = SocketAddr;
        async fn accept(&mut self) -> (Self::Io, Self::Addr) {
            Listener::accept(self.inner.as_mut().unwrap()).await
        }
        fn local_addr(&self) -> IoResult<Self::Addr> {
            self.inner.as_ref().unwrap().local_addr()
        }
    }
    impl Drop for ObservedListener {
        fn drop(&mut self) {
            drop(self.inner.take());
            let _ = self.closed.take().unwrap().send(());
        }
    }
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let (closed, stop) = oneshot::channel();
    let listener = ObservedListener {
        inner: Some(listener),
        closed: Some(closed),
    };
    let router = Router::new().route("/health", axum::routing::get(|| async { "ready" }));
    let report = Arc::new(confirmed_slot());
    let slot = report.clone();
    let (signal, shutdown) = oneshot::channel();
    let (release, reader) = oneshot::channel();
    let entered = Arc::new(Notify::new());
    let started = entered.clone();
    let conversations = Arc::new(AtomicBool::new(false));
    let cleaned = conversations.clone();
    let task = tokio::spawn(serve_with_cleanup(
        listener,
        None,
        router,
        async move {
            shutdown.await.unwrap();
        },
        async move {
            passive_cleanup(
                None,
                &slot,
                None,
                async {
                    started.notify_one();
                    reader.await.unwrap();
                    Ok(())
                },
                async { Ok(()) },
                Some(async {
                    cleaned.store(true, Ordering::SeqCst);
                    Ok(())
                }),
                async { Ok(()) },
                std::future::ready(Ok(())),
                Duration::from_secs(30),
            )
            .await;
        },
    ));
    drop(TcpStream::connect(address).await.unwrap());
    signal.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(2), entered.notified())
        .await
        .unwrap();
    let admission_stopped = tokio::time::timeout(Duration::from_secs(2), stop)
        .await
        .is_ok();
    let prematurely_finished = task.is_finished();
    let conversations_started = conversations.load(Ordering::SeqCst);
    release.send(()).unwrap();
    let (served, cleanup) = tokio::time::timeout(Duration::from_secs(2), task)
        .await
        .unwrap()
        .unwrap();
    served.unwrap();
    cleanup.unwrap();
    assert!(
        admission_stopped,
        "listener remained open while reader cleanup was blocked"
    );
    assert!(!prematurely_finished);
    assert!(!conversations_started);
    assert!(conversations.load(Ordering::SeqCst));
    assert!(shutdown_result(&report).is_ok());
}

#[tokio::test]
async fn cleanup_owner_panic_is_returned_to_process_composition() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let report = Arc::new(Mutex::new(None));
    let slot = report.clone();
    let (served, cleanup) = tokio::time::timeout(
        Duration::from_secs(2),
        serve_with_cleanup(listener, None, Router::new(), async {}, async move {
            passive_cleanup(
                None,
                &slot,
                None,
                async { Ok(()) },
                async { Ok(()) },
                Some(async { Ok(()) }),
                async { Ok(()) },
                std::future::ready(Ok(())),
                Duration::from_secs(30),
            )
            .await;
            panic!("unexpected cleanup fault after publication");
        }),
    )
    .await
    .unwrap();
    served.unwrap();
    assert!(shutdown_result(&report).is_ok());
    let cleanup = cleanup.expect_err("the cleanup task panicked");
    assert!(cleanup.is_panic());
    let error = compose_run_result(Ok(()), None, &report, Err(cleanup)).unwrap_err();
    assert!(matches!(error, RunError::Shutdown(None)));
    assert!(shutdown_result(&report).is_ok());

    let unconfirmed = Mutex::new(Some(report_with(Err(ConversationError::Audit))));
    let join = tokio::spawn(async { panic!("cleanup fault") })
        .await
        .expect_err("panic");
    assert!(matches!(
        only_conversations_failed(compose_run_result(Ok(()), None, &unconfirmed, Err(join))),
        ConversationError::Audit
    ));

    let both = Mutex::new(Some(report_with(Err(ConversationError::Audit))));
    let join = tokio::spawn(async { panic!("cleanup fault") })
        .await
        .expect_err("panic");
    let error = compose_run_result(
        Err(std::io::Error::other("listener died")),
        None,
        &both,
        Err(join),
    )
    .unwrap_err();
    let RunError::ServeAndShutdown(failure) = &error else {
        panic!("expected the browser error beside the published failure: {error:?}");
    };
    assert_eq!(failure.serve().to_string(), "listener died");
    let Some(shutdown) = failure.shutdown() else {
        panic!("the published failure must stay beside the browser error");
    };
    assert!(matches!(
        shutdown.report().conversations().failed(),
        Some(ConversationError::Audit)
    ));

    for (report, confirmed) in [
        (confirmed_slot(), true),
        (
            Mutex::new(Some(report_with(Err(ConversationError::Audit)))),
            false,
        ),
    ] {
        let join = tokio::spawn(async { panic!("cleanup fault") })
            .await
            .expect_err("panic");
        let error = compose_run_result(
            Ok(()),
            Some(std::io::ErrorKind::InvalidInput),
            &report,
            Err(join),
        )
        .unwrap_err();
        assert!(matches!(
            error,
            RunError::Native(NativeFailure::Listener(std::io::ErrorKind::InvalidInput))
        ));
        if confirmed {
            assert!(shutdown_result(&report).is_ok());
        } else {
            assert!(matches!(
                shutdown_result(&report),
                Err(RunError::Shutdown(None))
            ));
        }
    }
}

#[tokio::test]
async fn shutdown_owner_outcomes_preserve_each_independent_failure() {
    for record_fails in [false, true] {
        for catalogue_fails in [false, true] {
            for conversation_fails in [false, true] {
                let report = confirmed_slot();
                let record = if record_fails {
                    Err(RecordReadError::WorkerPanicked)
                } else {
                    Ok(())
                };
                let catalogue = if catalogue_fails {
                    Err(CatalogueReadError::WorkerPanicked)
                } else {
                    Ok(())
                };
                let cleaned = AtomicBool::new(false);
                passive_cleanup(
                    None,
                    &report,
                    None,
                    std::future::ready(record),
                    std::future::ready(catalogue.clone()),
                    Some(async {
                        cleaned.store(true, Ordering::SeqCst);
                        if conversation_fails {
                            Err(ConversationError::Audit)
                        } else {
                            Ok(())
                        }
                    }),
                    async { Ok(()) },
                    std::future::ready(Ok(())),
                    Duration::from_secs(30),
                )
                .await;
                assert!(cleaned.load(Ordering::SeqCst));
                let outcome = shutdown_result(&report);
                if !record_fails && !catalogue_fails && !conversation_fails {
                    assert!(outcome.is_ok());
                    continue;
                }
                let failure = failure(outcome);
                let report = failure.report();
                assert_eq!(report.stage(), ShutdownStage::Complete);
                assert_eq!(
                    report.readers().record(),
                    &record.map_or_else(Outcome::Failed, |()| Outcome::Ok)
                );
                assert_eq!(
                    report.readers().catalogue(),
                    &catalogue.map_or_else(Outcome::Failed, |()| Outcome::Ok)
                );
                assert!(!report.readers().deadline_exceeded());
                assert_eq!(
                    matches!(
                        report.conversations(),
                        Outcome::Failed(ConversationError::Audit)
                    ),
                    conversation_fails
                );
                assert_eq!(report.conversations().is_ok(), !conversation_fails);
                assert!(report.servers().is_ok() && report.native().is_ok());
            }
        }
    }
}

#[tokio::test(start_paused = true)]
async fn gated_second_reader_retains_first_fault_deadline_and_eventual_both_causes() {
    let (release, waiting) = oneshot::channel();
    let report = Arc::new(confirmed_slot());
    let output = report.clone();
    let cleaned = Arc::new(AtomicBool::new(false));
    let cleanup = cleaned.clone();
    let task = tokio::spawn(async move {
        passive_cleanup(
            None,
            &output,
            None,
            std::future::ready(Err(RecordReadError::WorkerPanicked)),
            async {
                waiting.await.unwrap();
                Err(CatalogueReadError::WorkerPanicked)
            },
            Some(async {
                cleanup.store(true, Ordering::SeqCst);
                Err(ConversationError::Audit)
            }),
            async { Ok(()) },
            std::future::ready(Ok(())),
            Duration::from_secs(30),
        )
        .await
    });
    tokio::task::yield_now().await;
    tokio::time::advance(Duration::from_secs(31)).await;
    tokio::task::yield_now().await;
    assert!(!cleaned.load(Ordering::SeqCst));
    assert!(!task.is_finished());
    release.send(()).unwrap();
    task.await.unwrap();
    let failure = failure(shutdown_result(&report));
    let report = failure.report();
    assert_eq!(report.stage(), ShutdownStage::Complete);
    assert!(matches!(
        report.conversations(),
        Outcome::Failed(ConversationError::Audit)
    ));
    assert_eq!(
        report.readers().record(),
        &Outcome::Failed(RecordReadError::WorkerPanicked)
    );
    assert_eq!(
        report.readers().catalogue(),
        &Outcome::Failed(CatalogueReadError::WorkerPanicked)
    );
    assert!(report.readers().deadline_exceeded());
}

#[tokio::test(start_paused = true)]
async fn cancelled_second_reader_preserves_known_fault_or_success_before_and_after_deadline() {
    for result in [Ok(()), Err(RecordReadError::WorkerPanicked)] {
        for after_deadline in [false, true] {
            let report = confirmed_slot();
            let cleaned = AtomicBool::new(false);
            {
                let stop = passive_cleanup(
                    None,
                    &report,
                    None,
                    std::future::ready(result),
                    std::future::pending(),
                    Some(async {
                        cleaned.store(true, Ordering::SeqCst);
                        Ok(())
                    }),
                    async { Ok(()) },
                    std::future::ready(Ok(())),
                    Duration::from_secs(30),
                );
                tokio::pin!(stop);
                assert!(
                    std::future::poll_fn(|cx| Poll::Ready(stop.as_mut().poll(cx).is_pending()))
                        .await
                );
                if after_deadline {
                    tokio::time::advance(Duration::from_secs(31)).await;
                    assert!(
                        std::future::poll_fn(|cx| Poll::Ready(stop.as_mut().poll(cx).is_pending()))
                            .await
                    );
                }
            }
            let failure = failure(shutdown_result(&report));
            let report = failure.report();
            assert_eq!(report.stage(), ShutdownStage::Drains);
            assert_eq!(
                report.readers().record(),
                &result.map_or_else(Outcome::Failed, |()| Outcome::Ok)
            );
            assert_eq!(report.readers().catalogue(), &Outcome::Unknown);
            assert_eq!(report.readers().deadline_exceeded(), after_deadline);
            assert!(!report.conversations().is_known());
            assert!(!cleaned.load(Ordering::SeqCst));
        }
    }
}

#[tokio::test(start_paused = true)]
async fn cancelled_before_either_reader_outcome_retains_unknown_drain_and_deadline() {
    for after_deadline in [false, true] {
        let report = confirmed_slot();
        {
            let stop = passive_cleanup(
                None,
                &report,
                None,
                std::future::pending(),
                std::future::pending(),
                Some(std::future::ready(Ok(()))),
                async { Ok(()) },
                std::future::ready(Ok(())),
                Duration::from_secs(30),
            );
            tokio::pin!(stop);
            assert!(
                std::future::poll_fn(|cx| Poll::Ready(stop.as_mut().poll(cx).is_pending())).await
            );
            if after_deadline {
                tokio::time::advance(Duration::from_secs(31)).await;
                assert!(
                    std::future::poll_fn(|cx| Poll::Ready(stop.as_mut().poll(cx).is_pending()))
                        .await
                );
            }
        }
        let failure = failure(shutdown_result(&report));
        let report = failure.report();
        assert_eq!(report.stage(), ShutdownStage::Drains);
        assert_eq!(report.readers().record(), &Outcome::Unknown);
        assert_eq!(report.readers().catalogue(), &Outcome::Unknown);
        assert_eq!(report.readers().deadline_exceeded(), after_deadline);
        assert!(!report.conversations().is_known());
        assert!(!report.servers().is_known());
        assert!(!report.native().is_known());
    }
}

#[tokio::test]
async fn cancelled_conversation_cleanup_retains_complete_reader_evidence() {
    for result in [Ok(()), Err(RecordReadError::WorkerPanicked)] {
        let report = confirmed_slot();
        {
            let stop = passive_cleanup(
                None,
                &report,
                None,
                std::future::ready(result),
                std::future::ready(Ok(())),
                Some(std::future::pending()),
                async { Ok(()) },
                std::future::ready(Ok(())),
                Duration::from_secs(30),
            );
            tokio::pin!(stop);
            assert!(
                std::future::poll_fn(|cx| Poll::Ready(stop.as_mut().poll(cx).is_pending())).await
            );
        }
        let failure = failure(shutdown_result(&report));
        let report = failure.report();
        assert_eq!(report.stage(), ShutdownStage::Conversations);
        assert_eq!(
            report.readers().record(),
            &result.map_or_else(Outcome::Failed, |()| Outcome::Ok)
        );
        assert_eq!(report.readers().catalogue(), &Outcome::Ok);
        assert!(!report.readers().deadline_exceeded());
        assert!(!report.conversations().is_known());
    }
}

#[tokio::test(start_paused = true)]
async fn reader_deadline_retains_eventual_successful_drain() {
    let report = confirmed_slot();
    passive_cleanup(
        None,
        &report,
        None,
        async {
            tokio::time::sleep(Duration::from_secs(31)).await;
            Ok(())
        },
        std::future::ready(Ok(())),
        Some(std::future::ready(Ok(()))),
        async { Ok(()) },
        std::future::ready(Ok(())),
        Duration::from_secs(30),
    )
    .await;
    let failure = failure(shutdown_result(&report));
    let report = failure.report();
    assert_eq!(report.stage(), ShutdownStage::Complete);
    assert!(report.readers().deadline_exceeded());
    assert_eq!(report.readers().record(), &Outcome::Ok);
    assert_eq!(report.readers().catalogue(), &Outcome::Ok);
    assert!(report.conversations().is_ok());
}

#[tokio::test(start_paused = true)]
async fn cancelled_conversation_after_deadline_retains_both_reader_results() {
    let report = confirmed_slot();
    let (release, waiting) = oneshot::channel();
    {
        let stop = passive_cleanup(
            None,
            &report,
            None,
            std::future::ready(Ok(())),
            async {
                waiting.await.unwrap();
                Err(CatalogueReadError::OperationAndWorkerPanicked(Box::new(
                    CatalogueReadError::IdentityChanged,
                )))
            },
            Some(std::future::pending()),
            async { Ok(()) },
            std::future::ready(Ok(())),
            Duration::from_secs(30),
        );
        tokio::pin!(stop);
        assert!(std::future::poll_fn(|cx| Poll::Ready(stop.as_mut().poll(cx).is_pending())).await);
        tokio::time::advance(Duration::from_secs(31)).await;
        assert!(std::future::poll_fn(|cx| Poll::Ready(stop.as_mut().poll(cx).is_pending())).await);
        release.send(()).unwrap();
        assert!(std::future::poll_fn(|cx| Poll::Ready(stop.as_mut().poll(cx).is_pending())).await);
    }
    let failure = failure(shutdown_result(&report));
    let report = failure.report();
    assert_eq!(report.stage(), ShutdownStage::Conversations);
    assert!(report.readers().deadline_exceeded());
    assert_eq!(report.readers().record(), &Outcome::Ok);
    assert_eq!(
        report.readers().catalogue(),
        &Outcome::Failed(CatalogueReadError::OperationAndWorkerPanicked(Box::new(
            CatalogueReadError::IdentityChanged
        )))
    );
    assert!(!report.conversations().is_known());
}

#[tokio::test(start_paused = true)]
async fn ready_readers_at_zero_deadline_are_not_labeled_timeout() {
    let report = confirmed_slot();
    passive_cleanup(
        None,
        &report,
        None,
        std::future::ready(Ok(())),
        std::future::ready(Ok(())),
        Some(std::future::ready(Ok(()))),
        async { Ok(()) },
        std::future::ready(Ok(())),
        Duration::ZERO,
    )
    .await;
    assert!(shutdown_result(&report).is_ok());
}

#[test]
fn fixed_clock_flows_from_config_to_runtime() {
    for stage in ["dev", "ci"] {
        let config = Environment::load(
            &MockEnv::new()
                .set("NESSA_STAGE", stage)
                .set("NESSA_UPTIME_BACKEND", "fixed")
                .set("NESSA_UPTIME_FIXED_MS", "123"),
        )
        .unwrap();
        assert_eq!(runtime_dependencies(&config).clock.elapsed_ms(), 123);
    }
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[tokio::test]
async fn desktop_runtime_signals_are_caught_by_the_server_process() {
    let mut stop_agents = signal(SignalKind::user_defined1()).unwrap();
    let mut retire = signal(SignalKind::user_defined2()).unwrap();

    assert_eq!(unsafe { libc::kill(libc::getpid(), libc::SIGUSR1) }, 0);
    tokio::time::timeout(std::time::Duration::from_secs(1), stop_agents.recv())
        .await
        .expect("USR1 handler did not receive the process signal")
        .expect("USR1 signal stream closed");

    assert_eq!(unsafe { libc::kill(libc::getpid(), libc::SIGUSR2) }, 0);
    tokio::time::timeout(std::time::Duration::from_secs(1), retire.recv())
        .await
        .expect("USR2 handler did not receive the process signal")
        .expect("USR2 signal stream closed");
}
#[test]
fn a_completed_serve_still_fails_when_shutdown_did_not_confirm_cleanup() {
    let confirmed = confirmed_slot();
    assert!(shutdown_result(&confirmed).is_ok());

    let undrained = Mutex::new(Some(report_with(Err(
        ConversationError::RetirementAdmission {
            cleanup_error: Some(Box::new(ConversationError::Audit)),
        },
    ))));
    let ConversationError::RetirementAdmission { cleanup_error } =
        only_conversations_failed(shutdown_result(&undrained))
    else {
        panic!("undrained admission must fail the process result")
    };
    assert!(matches!(
        cleanup_error.as_deref(),
        Some(ConversationError::Audit)
    ));
    assert!(matches!(
        shutdown_result(&undrained),
        Err(RunError::Shutdown(None))
    ));
    let confirmed_twice = confirmed_slot();
    assert!(shutdown_result(&confirmed_twice).is_ok());
    assert!(shutdown_result(&confirmed_twice).is_ok());

    let audit = Mutex::new(Some(report_with(Err(ConversationError::Audit))));
    assert!(matches!(
        only_conversations_failed(shutdown_result(&audit)),
        ConversationError::Audit
    ));
}

#[test]
fn the_process_result_carries_both_serving_and_what_shutdown_reported() {
    let unconfirmed = Mutex::new(Some(report_with(Err(ConversationError::Audit))));
    assert!(matches!(
        only_conversations_failed(serve_outcome(Ok(()), None, &unconfirmed)),
        ConversationError::Audit
    ));

    let confirmed = confirmed_slot();
    assert!(serve_outcome(Ok(()), None, &confirmed).is_ok());

    let confirmed_serve = confirmed_slot();
    let served = Err(std::io::Error::other("listener died"));
    assert!(matches!(
        serve_outcome(served, None, &confirmed_serve),
        Err(RunError::Serve(error)) if error.to_string() == "listener died"
    ));
    assert!(confirmed_serve.lock().unwrap().is_some());

    let both = Mutex::new(Some(report_with(Err(ConversationError::Audit))));
    let served = Err(std::io::Error::other("listener died"));
    let error = serve_outcome(served, None, &both).unwrap_err();
    let RunError::ServeAndShutdown(failure) = &error else {
        panic!("expected the browser error beside the conversation failure: {error:?}");
    };
    assert_eq!(failure.serve().to_string(), "listener died");
    let Some(shutdown) = failure.shutdown() else {
        panic!("the conversation failure must be the shutdown evidence");
    };
    assert!(matches!(
        shutdown.report().conversations().failed(),
        Some(ConversationError::Audit)
    ));
    assert!(both.lock().unwrap().is_none());
    assert!(matches!(
        shutdown_result(&both),
        Err(RunError::Shutdown(None))
    ));

    let native = NativeShutdownFailure::ListenerFault(PairingWorkerFault::Panic);
    let mut native_report = ShutdownReport::default();
    native_report.observe_record(Ok(()));
    native_report.observe_catalogue(Ok(()));
    native_report.observe_webhooks(Ok(()));
    native_report.observe_review_audit(Ok(()));
    native_report.observe_conversations(Ok(()));
    native_report.observe_servers(Ok(()));
    native_report.observe_native(Err(native));
    let native_slot = Mutex::new(Some(native_report));
    let served = Err(std::io::Error::other("listener died"));
    let error = serve_outcome(served, None, &native_slot).unwrap_err();
    let RunError::ServeAndShutdown(failure) = &error else {
        panic!("expected the browser error beside the native stop failure: {error:?}");
    };
    assert_eq!(failure.serve().to_string(), "listener died");
    let Some(shutdown) = failure.shutdown() else {
        panic!("the native stop failure must be the shutdown evidence");
    };
    assert_eq!(shutdown.report().native(), &Outcome::Failed(native));
    assert!(shutdown.report().conversations().is_ok());
}

#[test]
fn serving_failure_preserves_unreported_shutdown() {
    let unreported = Mutex::new(None);
    let served = Err(std::io::Error::new(
        std::io::ErrorKind::ConnectionReset,
        "listener died",
    ));
    let error = serve_outcome(served, None, &unreported).unwrap_err();
    let RunError::ServeAndShutdown(failure) = &error else {
        panic!("expected the browser error and an unreported shutdown: {error:?}");
    };
    assert_eq!(failure.serve().kind(), std::io::ErrorKind::ConnectionReset);
    assert_eq!(failure.serve().to_string(), "listener died");
    assert!(failure.shutdown().is_none());
    let text = error.to_string();
    assert!(text.contains("server stopped: listener died"));
    assert!(text.contains("shutdown never reported whether cleanup completed"));
    assert!(matches!(
        shutdown_result(&unreported),
        Err(RunError::Shutdown(None))
    ));
}

#[tokio::test]
async fn a_shutdown_that_finishes_records_which_way_it_went() {
    let confirmed = Mutex::new(None);
    passive_cleanup(
        None,
        &confirmed,
        None,
        std::future::ready(Ok(())),
        std::future::ready(Ok(())),
        Some(std::future::ready(Ok(()))),
        async { Ok(()) },
        std::future::ready(Ok(())),
        Duration::from_secs(30),
    )
    .await;
    assert!(shutdown_result(&confirmed).is_ok());

    let failed = confirmed_slot();
    passive_cleanup(
        None,
        &failed,
        None,
        std::future::ready(Ok(())),
        std::future::ready(Ok(())),
        Some(std::future::ready(Err(ConversationError::Audit))),
        async { Ok(()) },
        std::future::ready(Ok(())),
        Duration::from_secs(30),
    )
    .await;
    assert!(matches!(
        only_conversations_failed(shutdown_result(&failed)),
        ConversationError::Audit
    ));
}

#[test]
fn a_shutdown_that_never_reported_is_not_treated_as_confirmed() {
    let unreported = Mutex::new(None);
    let error = shutdown_result(&unreported).unwrap_err();
    assert!(matches!(error, RunError::Shutdown(None)));
    assert!(error.to_string().contains("never reported"));

    let poisoned = Mutex::new(Some(report_with(Err(ConversationError::Audit))));
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _guard = poisoned.lock().unwrap();
        panic!("panicked while the report was held")
    }));
    assert!(matches!(
        only_conversations_failed(shutdown_result(&poisoned)),
        ConversationError::Audit
    ));
}

#[tokio::test]
async fn native_shutdown_failure_is_retained_beside_other_cleanup() {
    let fault = NativeShutdownFailure::ListenerFault(PairingWorkerFault::Panic);
    for conversation_fails in [false, true] {
        let report = Mutex::new(None);
        let servers_stopped = AtomicBool::new(false);
        passive_cleanup(
            None,
            &report,
            None,
            std::future::ready(Ok(())),
            std::future::ready(Ok(())),
            Some(std::future::ready(if conversation_fails {
                Err(ConversationError::Audit)
            } else {
                Ok(())
            })),
            async {
                servers_stopped.store(true, Ordering::SeqCst);
                Ok(())
            },
            async {
                assert!(servers_stopped.load(Ordering::SeqCst));
                Err(fault)
            },
            Duration::from_secs(30),
        )
        .await;
        let failure = failure(shutdown_result(&report));
        let report = failure.report();
        assert_eq!(report.stage(), ShutdownStage::Complete);
        assert_eq!(report.native(), &Outcome::Failed(fault));
        assert!(report.readers().confirmed());
        assert!(report.servers().is_ok());
        assert_eq!(
            report.conversations().failed().is_some(),
            conversation_fails
        );
    }
    let report = Mutex::new(None);
    passive_cleanup(
        None,
        &report,
        None,
        std::future::ready(Ok(())),
        std::future::ready(Ok(())),
        None::<Ready<Result<(), ConversationError>>>,
        async { Ok(()) },
        std::future::ready(Ok(())),
        Duration::from_secs(30),
    )
    .await;
    assert!(shutdown_result(&report).is_ok());
}

#[tokio::test]
async fn unreported_native_drain_is_not_confirmed() {
    let report = Mutex::new(None);
    {
        let stop = passive_cleanup(
            None,
            &report,
            None,
            std::future::ready(Ok(())),
            std::future::ready(Ok(())),
            Some(std::future::ready(Err(ConversationError::Audit))),
            async { Ok(()) },
            std::future::pending(),
            Duration::from_secs(30),
        );
        tokio::pin!(stop);
        assert!(std::future::poll_fn(|cx| Poll::Ready(stop.as_mut().poll(cx).is_pending())).await);
    }
    let failure = failure(shutdown_result(&report));
    let report = failure.report();
    assert_eq!(report.stage(), ShutdownStage::Native);
    assert!(!report.native().is_known());
    assert!(report.readers().confirmed());
    assert!(report.servers().is_ok());
    assert!(matches!(
        report.conversations(),
        Outcome::Failed(ConversationError::Audit)
    ));
}

#[tokio::test]
async fn reader_and_native_shutdown_failures_are_both_retained() {
    let fault = NativeShutdownFailure::ListenerFault(PairingWorkerFault::Panic);
    let report = Mutex::new(None);
    passive_cleanup(
        None,
        &report,
        None,
        std::future::ready(Err(RecordReadError::WorkerPanicked)),
        std::future::ready(Ok(())),
        None::<Ready<Result<(), ConversationError>>>,
        async { Ok(()) },
        std::future::ready(Err(fault)),
        Duration::from_secs(30),
    )
    .await;
    let failure = failure(shutdown_result(&report));
    let report = failure.report();
    assert_eq!(report.stage(), ShutdownStage::Complete);
    assert_eq!(report.native(), &Outcome::Failed(fault));
    assert_eq!(
        report.readers().record(),
        &Outcome::Failed(RecordReadError::WorkerPanicked)
    );
    assert!(!report.readers().deadline_exceeded());
    assert!(report.conversations().is_ok() && report.servers().is_ok());
}

#[tokio::test]
async fn native_listener_failure_stops_the_gateway_and_is_the_process_result() {
    let (failure, failed) = tokio::sync::watch::channel(None);
    let stop = tokio::spawn(stop_signal(std::future::pending(), Some(failed.clone())));
    tokio::task::yield_now().await;
    assert!(!stop.is_finished(), "nothing has failed yet");
    failure.send_replace(Some(std::io::ErrorKind::InvalidInput));
    tokio::time::timeout(Duration::from_secs(2), stop)
        .await
        .expect("the failure resolves the stop signal")
        .unwrap();
    let report = Mutex::new(Some(report_with(Err(ConversationError::Audit))));
    assert!(matches!(
        serve_outcome(Ok(()), *failed.borrow(), &report),
        Err(RunError::Native(NativeFailure::Listener(
            std::io::ErrorKind::InvalidInput
        )))
    ));
    assert!(
        report.lock().unwrap().is_none(),
        "the report was read before the listener failure was returned"
    );
    let (signal, signalled) = oneshot::channel::<()>();
    let stop = tokio::spawn(stop_signal(
        async {
            let _ = signalled.await;
        },
        None,
    ));
    tokio::task::yield_now().await;
    assert!(!stop.is_finished(), "nothing native can stop it");
    signal.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(2), stop)
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn a_vanished_native_listener_stops_the_gateway() {
    let (failure, failed) = tokio::sync::watch::channel(None);
    let listener = tokio::spawn(async move {
        let _failure = failure;
        panic!("native listener fault");
    });
    assert!(listener.await.unwrap_err().is_panic());
    tokio::time::timeout(
        Duration::from_secs(2),
        stop_signal(std::future::pending(), Some(failed.clone())),
    )
    .await
    .expect("a vanished listener resolves the stop signal");
    let report = confirmed_slot();
    assert!(serve_outcome(Ok(()), *failed.borrow(), &report).is_ok());
}

#[test]
fn environment_loads_for_ci_stage() {
    let config = Environment::load(&MockEnv::new().set(STAGE, "ci")).expect("ci config");
    assert_eq!(config.stage, Stage::Ci);
}

#[test]
fn provision_local_is_refused_with_a_hosted_identity_provider() {
    let hosted = Environment::load(
        &MockEnv::new()
            .set("NESSA_IDENTITY_PROVIDER", "oidc")
            .set("NESSA_IDENTITY_ISSUER", "https://id.example")
            .set("NESSA_IDENTITY_CLIENT_ID", "client")
            .set("NESSA_IDENTITY_MEMBERS", "roster")
            .set("NESSA_IDENTITY_FIRST_ADMIN", "ada@example.com"),
    )
    .expect("hosted config");
    let local = Environment::load(&MockEnv::new()).expect("local config");

    let refused = check_server_options(&ServerOptions::new(LocalProvisioning::Automatic), &hosted);
    assert!(matches!(refused, Err(RunError::Authentication(_))));
    assert!(check_server_options(&ServerOptions::new(LocalProvisioning::Manual), &hosted).is_ok());
    assert!(
        check_server_options(&ServerOptions::new(LocalProvisioning::Automatic), &local).is_ok()
    );
}

#[test]
fn hosted_loopback_window_does_not_announce_local_web_sign_in() {
    let hosted = Environment::load(
        &MockEnv::new()
            .set("NESSA_IDENTITY_PROVIDER", "oidc")
            .set("NESSA_IDENTITY_ISSUER", "https://id.example")
            .set("NESSA_IDENTITY_CLIENT_ID", "client")
            .set("NESSA_IDENTITY_MEMBERS", "roster")
            .set("NESSA_IDENTITY_FIRST_ADMIN", "ada@example.com"),
    )
    .expect("hosted config");
    let local = Environment::load(&MockEnv::new()).expect("local config");

    assert!(!should_announce_web_sign_in(true, true, &hosted));
    assert!(should_announce_web_sign_in(true, true, &local));
    assert!(!should_announce_web_sign_in(false, true, &local));
    assert!(!should_announce_web_sign_in(true, false, &local));
}

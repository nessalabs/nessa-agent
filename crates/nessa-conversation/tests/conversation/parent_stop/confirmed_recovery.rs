use super::*;
use crate::application::service::faulty_storage::{Fault, FaultyStorage};
use crate::application::{FailureBackoff, UnfinishedTurns};
use nessa_agent_domain::agent_execution::executions::{ExecutionOutcome, SchedulingCause};
use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_agent_ports::agent_execution::providers::{
    ExecutionReport, ProviderExecutionReply, ProviderSessionState,
};
use nessa_agent_ports::agent_execution::sessions::{
    CommittedSession, HostTurnOutcome, SessionChange, SessionLoad, SessionSaveGeneration,
    SessionSaveReceipt, SessionSaveUnit, SessionStorageLease, StorageFuture,
};

struct DeclineFault {
    remaining: Mutex<usize>,
    commit: bool,
}
struct DeclineStorage {
    storage: Arc<RecordStorage>,
    fault: Arc<DeclineFault>,
}
struct DeclineLease {
    lease: Box<dyn SessionStorageLease>,
    fault: Arc<DeclineFault>,
}
impl SessionStorage for DeclineStorage {
    fn open(&self, id: SessionId) -> StorageFuture<'_, Box<dyn SessionStorageLease>> {
        Box::pin(async move {
            Ok(Box::new(DeclineLease {
                lease: self.storage.open(id).await?,
                fault: self.fault.clone(),
            }) as Box<dyn SessionStorageLease>)
        })
    }
    fn read_committed(&self, id: SessionId) -> StorageFuture<'_, Option<CommittedSession>> {
        self.storage.read_committed(id)
    }
}
impl SessionStorageLease for DeclineLease {
    fn load(&self) -> StorageFuture<'_, SessionLoad> {
        self.lease.load()
    }
    fn erase(&self) -> StorageFuture<'_, ()> {
        self.lease.erase()
    }
    fn save_changes(
        &self,
        binding: SessionSaveGeneration,
        units: Vec<SessionSaveUnit>,
    ) -> StorageFuture<'_, SessionSaveReceipt> {
        Box::pin(async move {
            let final_decline = units.iter().flat_map(SessionSaveUnit::changes).any(|change| {
                matches!(change, SessionChange::SchedulingTransition { execution_id, event }
                    if execution_id.as_str() == "parent" && event.cause == SchedulingCause::NotResumed)
            });
            let fail = {
                let mut left = self.fault.remaining.lock().unwrap();
                if final_decline && *left > 0 {
                    *left -= 1;
                    true
                } else {
                    false
                }
            };
            if fail && !self.fault.commit {
                return Err(StorageError::Busy);
            }
            let receipt = self.lease.save_changes(binding, units).await?;
            if fail {
                Err(StorageError::Busy)
            } else {
                Ok(receipt)
            }
        })
    }
}

#[test]
#[ignore = "invoked only by the confirmed Stop crash parent"]
fn confirmed_stop_crash_child() {
    let root = PathBuf::from(std::env::var_os("NESSA_MUTATION_ROOT").unwrap());
    let target = ConversationId::new(&std::env::var("NESSA_MUTATION_TARGET").unwrap()).unwrap();
    let cascade = std::env::var("NESSA_STOP_CASCADE").unwrap() == "true";
    let stage = std::env::var("NESSA_STOP_STAGE").unwrap_or_else(|_| "settled".into());
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            let provider = Arc::new(ProviderFactory::default());
            provider.turn_cancel.store(true, Ordering::SeqCst);
            let died = Arc::new(AtomicBool::new(false));
            let (ownership, _) = ownership_wiring(&root, cascade, 32, None);
            let is_finished = stage == "finished";
            let died_for_storage = died.clone();
            let (service, storage, _metadata) = fixture_saving_through_wired(
                &root,
                provider.clone(),
                crate::infrastructure::in_process_environment().into(),
                crate::conversation_test_support::access_policy(),
                ProviderSessionErasers::default(),
                move |storage| {
                    if is_finished {
                        Arc::new(FaultyStorage {
                            fault: Fault::DiesAfterTheReport {
                                died: died_for_storage,
                            },
                            inner: storage,
                        })
                    } else {
                        storage
                    }
                },
                |_, _| crate::application::ConversationWiring {
                    ownership: Some(ownership),
                    ..Default::default()
                },
            );
            recover_owned(&service, &root).await;
            opened(&service, &provider, &target).await;
            let parent_turn = hold_turn(&service, &provider, &target, "parent").await;
            let root_only = stage == "owed-root-close";
            let child_id = if root_only {
                target.clone()
            } else {
                child(&service, &target, "parent", "create-child").await
            };
            let _child = if root_only {
                None
            } else {
                Some(hold_turn(&service, &provider, &child_id, "child").await)
            };
            let _held_cancel;
            match stage.as_str() {
                "owed-root-close" => {
                    _held_cancel = None;
                }
                "accepted" => {
                    _held_cancel = None;
                    let faulty = Arc::new(FaultyCommands {
                        storage: storage.clone(),
                        target: target.clone(),
                        commit: true,
                        stage: MutationStage::Accepted,
                        once: Arc::new(AtomicBool::new(true)),
                    });
                    assert!(service
                        .stop_command(
                            faulty,
                            target.clone(),
                            caller("confirmed-stop"),
                            "parent".into()
                        )
                        .await
                        .is_err());
                    assert_eq!(provider.cancel_calls.load(Ordering::SeqCst), 0);
                }
                "attempted" | "finished" => {
                    let (release, gate) = oneshot::channel();
                    _held_cancel = Some(release);
                    *provider.cancel_gate.lock().unwrap() = Some(gate);
                    let entered = provider.cancel_started.notified();
                    tokio::spawn({
                        let service = service.clone();
                        let storage = storage.clone();
                        let target = target.clone();
                        async move {
                            service
                                .stop_command(
                                    storage,
                                    target,
                                    caller("confirmed-stop"),
                                    "parent".into(),
                                )
                                .await
                        }
                    });
                    tokio::time::timeout(TURN_HOLD_HANG, entered).await.unwrap();
                    if stage == "finished" {
                        *provider.execution_reply.lock().unwrap() =
                            Some(ProviderExecutionReply::Finished(ExecutionReport::new(
                                Some(Ok(ExecutionOutcome::Completed)),
                                None,
                                ProviderSessionState::Usable,
                            )));
                        parent_turn.send(()).unwrap();
                        let gone = async {
                            while !died.load(Ordering::SeqCst) {
                                tokio::task::yield_now().await;
                            }
                        };
                        tokio::time::timeout(TURN_HOLD_HANG, gone).await.unwrap();
                        std::fs::write(root.join("confirmed-child"), child_id.to_string()).unwrap();
                        let marker = root.join("confirmed-stop.pending");
                        std::fs::write(&marker, b"1").unwrap();
                        std::fs::rename(marker, root.join("confirmed-stop")).unwrap();
                        std::future::pending::<()>().await;
                    }
                }
                "settled" => {
                    _held_cancel = None;
                    let receipt = service
                        .stop_command(
                            storage.clone(),
                            target.clone(),
                            caller("confirmed-stop"),
                            "parent".into(),
                        )
                        .await
                        .unwrap();
                    assert_eq!(receipt.stage(), MutationStage::Settled);
                    assert_eq!(receipt.outcome(), Some(MutationOutcome::Cancelled));
                    assert_eq!(
                        provider.cancel_calls.load(Ordering::SeqCst),
                        if cascade { 2 } else { 1 }
                    );
                }
                other => panic!("unknown Stop stage {other}"),
            }
            let live = service.resolve(&target, &caller("inspect")).await.unwrap();
            let history = live.agent.session().snapshot().await.unwrap();
            let parent = history
                .invocations
                .iter()
                .find(|r| r.request.execution_id.as_str() == "parent")
                .unwrap();
            assert!(parent.result.is_none());
            assert_eq!(
                parent.scheduling.last().unwrap().stage,
                InvocationStage::Running
            );
            std::fs::write(root.join("confirmed-child"), child_id.to_string()).unwrap();
            let marker = root.join("confirmed-stop.pending");
            std::fs::write(&marker, b"1").unwrap();
            std::fs::rename(marker, root.join("confirmed-stop")).unwrap();
            std::future::pending::<()>().await;
        });
}

async fn crash_after_stop(
    root: &Path,
    target: &ConversationId,
    cascade: bool,
    stage: &str,
) -> ConversationId {
    let log = root.with_extension("crash.log");
    let output = std::fs::File::create(&log).unwrap();
    let mut process = ChildOwner(Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "application::service::sending::mutation::tests::parent_stop::confirmed_recovery::confirmed_stop_crash_child", "--ignored", "--nocapture"])
        .env("NESSA_MUTATION_ROOT", root).env("NESSA_MUTATION_TARGET", target.to_string())
        .env("NESSA_STOP_CASCADE", cascade.to_string()).env("NESSA_STOP_STAGE",stage)
        .stdout(Stdio::from(output.try_clone().unwrap())).stderr(Stdio::from(output)).spawn().unwrap());
    wait_marker(root, "confirmed-stop", &mut process, &log).await;
    process.0.kill().unwrap();
    assert!(!process.0.wait().unwrap().success());
    drop(process);
    ConversationId::new(&std::fs::read_to_string(root.join("confirmed-child")).unwrap()).unwrap()
}

#[tokio::test]
async fn a_confirmed_stop_survives_process_loss_before_turn_settlement() {
    for cascade in [false, true] {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("data");
        let target = id();
        let child_id = crash_after_stop(&root, &target, cascade, "settled").await;
        let provider = Arc::new(ProviderFactory::default());
        provider.turn_cancel.store(true, Ordering::SeqCst);
        let (ownership, _built_coord) = ownership_wiring(&root, !cascade, 32, None);
        let (service, storage, metadata) = fixture_wired(&root, provider.clone(), |_, metadata| {
            crate::application::ConversationWiring {
                unfinished_turns: Some(crate::application::UnfinishedTurnsWiring {
                    marks: metadata.clone(),
                    backoff: FailureBackoff::default(),
                }),
                ownership: Some(ownership),
                ..Default::default()
            }
        });
        recover_owned(&service, &root).await;
        service.mark_unfinished(&target).await.unwrap();
        let live = service
            .resolve(&target, &caller("inspect-reopened"))
            .await
            .unwrap();
        assert!(
            live.agent.recovery().list().await.is_empty(),
            "a confirmed Stop must not remain owed after a crash"
        );
        let history = live.agent.session().snapshot().await.unwrap();
        let parent = history
            .invocations
            .iter()
            .find(|r| r.request.execution_id.as_str() == "parent")
            .unwrap();
        assert_eq!(
            parent.scheduling.last().unwrap().cause,
            SchedulingCause::TurnStopped
        );
        assert_eq!(
            parent.scheduling.last().unwrap().actor.as_ref(),
            Some(&caller("confirmed-stop").actor().unwrap())
        );
        assert!(resumed_turn_id(&history.invocations, &parent.request.execution_id).is_none());
        assert!(service.resume_owed(&target, live.clone()).await);
        assert!(
            !service.resume_owed(&target, live.clone()).await,
            "reconciled idle work clears its mark"
        );
        assert!(UnfinishedTurns::marked(metadata.as_ref())
            .await
            .unwrap()
            .is_empty());
        let child_live = service
            .resolve(&child_id, &caller("inspect-child"))
            .await
            .unwrap();
        let child_owed = child_live.agent.recovery().list().await.len();
        assert_eq!(child_owed, usize::from(!cascade));
        service.mark_unfinished(&child_id).await.unwrap();
        if cascade {
            let receipts = storage.mutations("person".into()).await.unwrap();
            let child_receipt = receipts
                .iter()
                .position(|receipt| {
                    receipt.binding().operation() == MutationOperation::Stop
                        && receipt.binding().target() == &conversation_session(&child_id)
                        && receipt.binding().turn_id().as_str() == "child"
                })
                .unwrap();
            let root_receipt = receipts
                .iter()
                .position(|receipt| receipt.binding().actor().request_id() == "confirmed-stop")
                .unwrap();
            assert!(
                child_receipt < root_receipt,
                "child Acceptances precede the root"
            );
            assert!(service.resume_owed(&child_id, child_live.clone()).await);
            assert!(child_live.agent.recovery().list().await.is_empty());
            let committed = storage
                .read_committed(conversation_session(&child_id))
                .await
                .unwrap()
                .unwrap();
            let child = committed
                .snapshot()
                .unwrap()
                .invocations
                .iter()
                .find(|record| record.request.execution_id.as_str() == "child")
                .unwrap();
            assert_eq!(
                child.scheduling.last().unwrap().cause,
                SchedulingCause::TurnStopped
            );
            let stopped_by = child.scheduling.last().unwrap().actor.as_ref().unwrap();
            assert_eq!(stopped_by, receipts[child_receipt].binding().actor());
            assert_eq!(stopped_by.principal_id(), "person");
            assert_eq!(
                service
                    .captured_stop_actor(&child_id, "child", &caller("inspect-child"))
                    .await
                    .unwrap(),
                Some(caller("confirmed-stop").actor().unwrap())
            );
        } else {
            assert!(service
                .captured_stop_actor(&child_id, "child", &caller("inspect-child"))
                .await
                .unwrap()
                .is_none());
        }
        assert_eq!(
            provider.cancel_calls.load(Ordering::SeqCst),
            0,
            "historical reconciliation sends no native cancel"
        );
        assert!(
            provider.executions.lock().unwrap().is_empty(),
            "confirmed stopped work never gets a successor"
        );
        finish_turn(&service, &provider, &target, "person-next").await;
        assert!(provider
            .executions
            .lock()
            .unwrap()
            .iter()
            .any(|id| id == "person-next"));
        drop((live, child_live));
        retire(service, storage, metadata).await;
    }
}

#[tokio::test]
async fn a_prefixed_standalone_stop_keeps_its_own_actor() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    provider.turn_cancel.store(true, Ordering::SeqCst);
    let (service, storage, metadata, _) = bound_fixture(&root, provider.clone(), true).await;
    let parent = id();
    opened(&service, &provider, &parent).await;
    let held_parent = hold_turn(&service, &provider, &parent, "parent").await;
    let target = child(&service, &parent, "parent", "create-child").await;
    let held = hold_turn(&service, &provider, &target, "child").await;
    let origin = caller(&format!("parent-stop-{}-0000", "a".repeat(64)));
    let receipt = service
        .stop_command(
            storage.clone(),
            target.clone(),
            origin.clone(),
            "child".into(),
        )
        .await
        .unwrap();
    assert_eq!(receipt.outcome(), Some(MutationOutcome::Cancelled));
    assert_eq!(
        service
            .captured_stop_actor(&target, "child", &caller("inspect-standalone"))
            .await
            .unwrap(),
        Some(origin.actor().unwrap())
    );
    service
        .stop_command(
            storage.clone(),
            parent,
            caller("later-cascade"),
            "parent".into(),
        )
        .await
        .unwrap();
    assert!(service
        .captured_stops(&caller("inspect-cascade"))
        .await
        .unwrap()
        .iter()
        .any(
            |(root, selected)| root.actor().request_id() == "later-cascade"
                && selected.target() == &conversation_session(&target)
                && selected.turn_id().as_str() == "child"
        ));
    assert_eq!(
        service
            .captured_stop_actor(&target, "child", &caller("inspect-later-cascade"))
            .await
            .unwrap(),
        Some(origin.actor().unwrap()),
        "a later aggregate does not replace the earlier independent Stop actor"
    );
    drop((held, held_parent));
    retire(service, storage, metadata).await;
}

#[tokio::test]
async fn an_unconfirmed_stop_remains_uncertain_after_process_loss() {
    for stage in ["accepted", "attempted"] {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("data");
        let target = id();
        crash_after_stop(&root, &target, false, stage).await;
        let provider = Arc::new(ProviderFactory::default());
        provider.turn_cancel.store(true, Ordering::SeqCst);
        let (ownership, _built_coord) = ownership_wiring(&root, true, 32, None);
        let (service, storage, metadata) = fixture_wired(&root, provider.clone(), |_, metadata| {
            crate::application::ConversationWiring {
                unfinished_turns: Some(crate::application::UnfinishedTurnsWiring {
                    marks: metadata.clone(),
                    backoff: FailureBackoff::default(),
                }),
                ownership: Some(ownership),
                ..Default::default()
            }
        });
        recover_owned(&service, &root).await;
        service.mark_unfinished(&target).await.unwrap();
        let live = service
            .resolve(&target, &caller("read-pending"))
            .await
            .unwrap();
        assert!(!service.resume_owed(&target, live.clone()).await);
        assert_eq!(live.agent.recovery().list().await.len(), 1);
        assert_eq!(provider.cancel_calls.load(Ordering::SeqCst), 0);
        assert!(provider.executions.lock().unwrap().is_empty());
        assert_eq!(
            UnfinishedTurns::marked(metadata.as_ref())
                .await
                .unwrap()
                .len(),
            1
        );
        drop(live);
        retire(service, storage, metadata).await;
    }
}

#[tokio::test]
async fn a_declined_turn_keeps_its_mark_until_retained_history_is_acknowledged() {
    for commit in [false, true] {
        for after_settle in [false, true] {
            let directory = tempfile::tempdir().unwrap();
            let root = directory.path().join("data");
            let target = id();
            crash_after_stop(&root, &target, false, "owed-root-close").await;
            let provider = Arc::new(ProviderFactory::default());
            let fault = Arc::new(DeclineFault {
                remaining: Mutex::new(0),
                commit,
            });
            let (ownership, _) = ownership_wiring(&root, false, 32, None);
            let fault_for_storage = fault.clone();
            let (service, storage, metadata) = fixture_saving_through_wired(
                &root,
                provider.clone(),
                crate::infrastructure::in_process_environment().into(),
                crate::conversation_test_support::access_policy(),
                ProviderSessionErasers::default(),
                move |storage| {
                    Arc::new(DeclineStorage {
                        storage,
                        fault: fault_for_storage,
                    })
                },
                |_, metadata| crate::application::ConversationWiring {
                    unfinished_turns: Some(crate::application::UnfinishedTurnsWiring {
                        marks: metadata.clone(),
                        backoff: FailureBackoff::default(),
                    }),
                    ownership: Some(ownership),
                    ..Default::default()
                },
            );
            recover_owned(&service, &root).await;
            let live = service
                .resolve(&target, &caller("recovery-save"))
                .await
                .unwrap();
            assert_eq!(live.agent.recovery().list().await.len(), 1);
            let history = live.agent.session();
            let outcome = HostTurnOutcome::new(b"refused".to_vec()).unwrap();
            history
                .record_turn_outcome(ExecutionId::new("parent").unwrap(), outcome)
                .await
                .unwrap();
            service.mark_unfinished(&target).await.unwrap();
            *fault.remaining.lock().unwrap() = if after_settle { 2 } else { 3 };
            assert!(!service.resume_owed(&target, live.clone()).await);
            assert!(
                live.agent.recovery().list().await.is_empty(),
                "the final decision is observed"
            );
            let saved = live.agent.session().snapshot().await.unwrap();
            let parent = saved
                .invocations
                .iter()
                .find(|r| r.request.execution_id.as_str() == "parent")
                .unwrap();
            assert_eq!(
                parent.scheduling.last().unwrap().cause,
                SchedulingCause::Interrupted,
                "the session owner has not acknowledged its final write"
            );
            let committed = storage
                .read_committed(conversation_session(&target))
                .await
                .unwrap()
                .unwrap();
            let parent = committed
                .snapshot()
                .unwrap()
                .invocations
                .iter()
                .find(|r| r.request.execution_id.as_str() == "parent")
                .unwrap();
            assert_eq!(
                parent.scheduling.last().unwrap().cause,
                if commit {
                    SchedulingCause::NotResumed
                } else {
                    SchedulingCause::Interrupted
                }
            );
            if after_settle {
                service.after_settle(&target, live.clone()).await;
            } else {
                assert!(
                    !service.resume_owed(&target, live.clone()).await,
                    "an empty observed owed list does not acknowledge a pending save"
                );
            }
            assert_eq!(
                UnfinishedTurns::marked(metadata.as_ref())
                    .await
                    .unwrap()
                    .len(),
                1,
                "neither recovery nor settlement may clear an unacknowledged write"
            );
            assert_eq!(*fault.remaining.lock().unwrap(), 0);
            assert!(service.resume_owed(&target, live.clone()).await);
            assert!(UnfinishedTurns::marked(metadata.as_ref())
                .await
                .unwrap()
                .is_empty());
            let saved = live.agent.session().snapshot().await.unwrap();
            let parent = saved
                .invocations
                .iter()
                .find(|r| r.request.execution_id.as_str() == "parent")
                .unwrap();
            assert_eq!(
                parent.scheduling.last().unwrap().cause,
                SchedulingCause::NotResumed
            );
            let decliner = parent.scheduling.last().unwrap().actor.as_ref().unwrap();
            assert_eq!(decliner.surface_id(), "resume_owed");
            assert!(resumed_turn_id(&saved.invocations, &parent.request.execution_id).is_none());
            assert_eq!(provider.cancel_calls.load(Ordering::SeqCst), 0);
            assert!(provider.executions.lock().unwrap().is_empty());
            drop(live);
            retire(service, storage, metadata).await;
            let provider = Arc::new(ProviderFactory::default());
            let (service, storage, metadata, _) =
                bound_fixture(&root, provider.clone(), false).await;
            let live = service
                .resolve(&target, &caller("verify-reopened"))
                .await
                .unwrap();
            assert!(live.agent.recovery().list().await.is_empty());
            assert!(provider.executions.lock().unwrap().is_empty());
            assert_eq!(provider.cancel_calls.load(Ordering::SeqCst), 0);
            assert!(UnfinishedTurns::marked(metadata.as_ref())
                .await
                .unwrap()
                .is_empty());
            drop(live);
            retire(service, storage, metadata).await;
        }
    }
}

#[tokio::test]
async fn direct_root_close_declines_preexisting_owed_history_and_its_unfinished_mark() {
    use nessa_agent_domain::agent_execution::subagents::{HostActor, Initiator, LifetimeCause};
    use nessa_agent_engine::agent_execution::subagents::CloseCommand;
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let target = id();
    crash_after_stop(&root, &target, false, "owed-root-close").await;
    let provider = Arc::new(ProviderFactory::default());
    let (ownership, built_coord) = ownership_wiring(&root, true, 32, None);
    let (service, storage, metadata) = fixture_wired(&root, provider.clone(), |_, metadata| {
        crate::application::ConversationWiring {
            unfinished_turns: Some(crate::application::UnfinishedTurnsWiring {
                marks: metadata.clone(),
                backoff: FailureBackoff::default(),
            }),
            ownership: Some(ownership),
            ..Default::default()
        }
    });
    recover_owned(&service, &root).await;
    let coordinator = built_coord.lock().unwrap().take().unwrap();
    service.mark_unfinished(&target).await.unwrap();
    let submissions = service.inner.records.mode_changes().lock(&target).await;
    let live = service
        .resolve(&target, &caller("read-before-close"))
        .await
        .unwrap();
    assert_eq!(live.agent.recovery().list().await.len(), 1);
    let lifetime = coordinator
        .active_lifetime_for_session(&conversation_session(&target))
        .unwrap();
    tokio::time::timeout(
        TURN_HOLD_HANG,
        coordinator.end_lifetime(CloseCommand {
            lifetime,
            cause: LifetimeCause::HostClose,
            initiator: Initiator::Host(
                HostActor::new("person", "panel", "direct-root-close").unwrap(),
            ),
            external_attachment: false,
            timeout: None,
        }),
    )
    .await
    .unwrap()
    .unwrap();
    assert!(
        live.agent.recovery().list().await.is_empty(),
        "a closed root cannot leave historical work owed"
    );
    drop(submissions);
    let history = live.agent.session().snapshot().await.unwrap();
    let turn = history
        .invocations
        .iter()
        .find(|r| r.request.execution_id.as_str() == "parent")
        .unwrap();
    assert_eq!(
        turn.scheduling.last().unwrap().cause,
        SchedulingCause::NotResumed
    );
    assert_eq!(
        turn.scheduling
            .last()
            .unwrap()
            .actor
            .as_ref()
            .unwrap()
            .request_id(),
        "direct-root-close"
    );
    assert!(resumed_turn_id(&history.invocations, &turn.request.execution_id).is_none());
    assert!(UnfinishedTurns::marked(metadata.as_ref())
        .await
        .unwrap()
        .is_empty());
    drop(live);
    retire(service, storage, metadata).await;
    drop(coordinator);
    let (ownership, _built_coord) = ownership_wiring(&root, true, 32, None);
    let (service, storage, metadata) = fixture_wired(&root, provider, |_, metadata| {
        crate::application::ConversationWiring {
            unfinished_turns: Some(crate::application::UnfinishedTurnsWiring {
                marks: metadata.clone(),
                backoff: FailureBackoff::default(),
            }),
            ownership: Some(ownership),
            ..Default::default()
        }
    });
    recover_owned(&service, &root).await;
    service.mark_unfinished(&target).await.unwrap();
    service.resume_unfinished().await.unwrap();
    let history = storage
        .read_committed(conversation_session(&target))
        .await
        .unwrap()
        .unwrap();
    assert!(resumed_turn_id(
        &history.snapshot().unwrap().invocations,
        &ExecutionId::new("parent").unwrap()
    )
    .is_none());
    retire(service, storage, metadata).await;
}

#[tokio::test]
async fn spec_embed_018_a_turn_that_finished_as_a_stop_reached_it_is_settled_by_the_next_start() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let target = id();
    crash_after_stop(&root, &target, false, "finished").await;
    let provider = Arc::new(ProviderFactory::default());
    let (ownership, _built_coord) = ownership_wiring(&root, true, 32, None);
    let (service, storage, metadata) = fixture_wired(&root, provider.clone(), |_, metadata| {
        crate::application::ConversationWiring {
            unfinished_turns: Some(crate::application::UnfinishedTurnsWiring {
                marks: metadata.clone(),
                backoff: FailureBackoff::default(),
            }),
            ownership: Some(ownership),
            ..Default::default()
        }
    });
    recover_owned(&service, &root).await;
    service.mark_unfinished(&target).await.unwrap();
    let live = service
        .resolve(&target, &caller("read-finished"))
        .await
        .unwrap();
    service.resume_owed(&target, live.clone()).await;
    assert!(live.agent.recovery().list().await.is_empty());
    let history = live.agent.session().snapshot().await.unwrap();
    let parent = history
        .invocations
        .iter()
        .find(|record| record.request.execution_id.as_str() == "parent")
        .unwrap();
    assert_eq!(parent.result, Some(Ok(ExecutionOutcome::Completed)));
    let ending = parent.scheduling.last().unwrap();
    assert_eq!(ending.cause, SchedulingCause::ExecutionSettled);
    assert!(provider.executions.lock().unwrap().is_empty());
    assert!(UnfinishedTurns::marked(metadata.as_ref())
        .await
        .unwrap()
        .is_empty());
    drop(live);
    retire(service, storage, metadata).await;
}

struct DeclineAuditFault {
    durable: Arc<crate::infrastructure::DurableExecutionAudit>,
    commit_lost_ack: bool,
    reject: AtomicBool,
    attempts: Mutex<Vec<nessa_agent_ports::agent_execution::executions::TurnResumptionRecord>>,
}
impl nessa_agent_ports::agent_execution::executions::ExecutionAudit for DeclineAuditFault {
    fn record(
        &self,
        record: nessa_agent_ports::agent_execution::executions::ExecutionAuditRecord,
    ) -> nessa_agent_ports::agent_execution::agents::AgentFuture<'_, ()> {
        use nessa_agent_ports::agent_execution::executions::{
            ExecutionAuditRecord, TurnResumption,
        };
        Box::pin(async move {
            if let ExecutionAuditRecord::TurnResumed(record) = record {
                if record.resumption() == &TurnResumption::Declined {
                    self.attempts.lock().unwrap().push(record.clone());
                    let reject = self.reject.load(Ordering::SeqCst);
                    if !reject || self.commit_lost_ack {
                        self.durable
                            .record(ExecutionAuditRecord::TurnResumed(record))
                            .await?;
                    }
                    if reject {
                        return Err(AgentError::AuditFailure);
                    }
                }
            }
            Ok(())
        })
    }
}

#[tokio::test]
async fn historical_decline_audit_failure_cannot_acknowledge_root_release() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let target = id();
    crash_after_stop(&root, &target, false, "owed-root-close").await;
    let provider = Arc::new(ProviderFactory::default());
    let audit = Arc::new(DeclineAuditFault {
        durable: Arc::new(
            crate::infrastructure::DurableExecutionAudit::new(
                root.join("decline-audit"),
                Arc::new(TestClock),
            )
            .unwrap(),
        ),
        commit_lost_ack: false,
        reject: AtomicBool::new(true),
        attempts: Mutex::new(Vec::new()),
    });
    let (ownership, built) = ownership_wiring(&root, true, 1, None);
    let (service, storage, metadata) = fixture_with_agents_and_wiring(
        &root,
        crate::conversation_test_support::mode_agents(provider, audit.clone()),
        crate::infrastructure::in_process_environment().into(),
        crate::conversation_test_support::access_policy(),
        ProviderSessionErasers::default(),
        Arc::new(AcceptingCreationAudit),
        |storage| storage,
        |_, metadata| crate::application::ConversationWiring {
            unfinished_turns: Some(crate::application::UnfinishedTurnsWiring {
                marks: metadata.clone(),
                backoff: FailureBackoff::default(),
            }),
            ownership: Some(ownership),
            ..Default::default()
        },
    );
    recover_owned(&service, &root).await;
    let coordinator = built.lock().unwrap().take().unwrap();
    service.mark_unfinished(&target).await.unwrap();
    let live = service
        .resolve(&target, &caller("read-before-close"))
        .await
        .unwrap();
    let opening = Arc::downgrade(
        service
            .inner
            .conversations
            .lock()
            .await
            .get(&target)
            .unwrap(),
    );
    let lifetime = coordinator
        .active_lifetime_for_session(&conversation_session(&target))
        .unwrap();
    let command = || CloseCommand {
        lifetime: lifetime.clone(),
        cause: LifetimeCause::HostClose,
        initiator: Initiator::Host(HostActor::new("person", "panel", "failed-decline").unwrap()),
        external_attachment: false,
        timeout: None,
    };
    let result = tokio::time::timeout(TURN_HOLD_HANG, coordinator.end_lifetime(command()))
        .await
        .unwrap();
    assert!(
        result.is_err(),
        "independent declined-decision audit failure must remain observable; got {result:?}"
    );
    assert!(
        live.agent.recovery().list().await.is_empty(),
        "the once-only decision happened despite audit failure"
    );
    assert!(
        opening.upgrade().is_some(),
        "the exact evidence owner must remain joinable"
    );
    assert_ne!(
        coordinator.lifetime_state(&lifetime),
        Some(LifetimeState::Closed)
    );
    let first = audit.attempts.lock().unwrap()[0].clone();
    assert_eq!(first.execution_id().as_str(), "parent");
    assert_eq!(first.resumed_by().request_id(), "failed-decline");
    audit.reject.store(false, Ordering::SeqCst);
    tokio::time::timeout(TURN_HOLD_HANG, coordinator.end_lifetime(command()))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        coordinator.lifetime_state(&lifetime),
        Some(LifetimeState::Closed)
    );
    assert!(opening.upgrade().is_none());
    assert!(audit
        .attempts
        .lock()
        .unwrap()
        .iter()
        .all(|record| record == &first));
    drop(live);
    retire(service, storage, metadata).await;
}

fn publish_decline_ready(root: &Path) {
    let pending = root.join("decline-ready.pending");
    std::fs::write(&pending, b"1").unwrap();
    std::fs::rename(pending, root.join("decline-ready")).unwrap();
}

struct PreparedDeclineStorage {
    storage: Arc<RecordStorage>,
    root: PathBuf,
}
struct PreparedDeclineLease {
    lease: Box<dyn SessionStorageLease>,
    root: PathBuf,
}
impl SessionStorage for PreparedDeclineStorage {
    fn open(&self, id: SessionId) -> StorageFuture<'_, Box<dyn SessionStorageLease>> {
        Box::pin(async move {
            Ok(Box::new(PreparedDeclineLease {
                lease: self.storage.open(id).await?,
                root: self.root.clone(),
            }) as Box<dyn SessionStorageLease>)
        })
    }
    fn read_committed(&self, id: SessionId) -> StorageFuture<'_, Option<CommittedSession>> {
        self.storage.read_committed(id)
    }
}
impl SessionStorageLease for PreparedDeclineLease {
    fn load(&self) -> StorageFuture<'_, SessionLoad> {
        self.lease.load()
    }
    fn erase(&self) -> StorageFuture<'_, ()> {
        self.lease.erase()
    }
    fn save_changes(
        &self,
        binding: SessionSaveGeneration,
        units: Vec<SessionSaveUnit>,
    ) -> StorageFuture<'_, SessionSaveReceipt> {
        Box::pin(async move {
            if units.iter().flat_map(SessionSaveUnit::changes).any(|change| matches!(change,SessionChange::SchedulingTransition { event,.. } if event.cause==SchedulingCause::NotResumed)) {
                publish_decline_ready(&self.root);
                return std::future::pending().await;
            }
            self.lease.save_changes(binding, units).await
        })
    }
}

struct LostEndAckEnvironment(Arc<dyn Environment>);
struct LostEndAckHold(Arc<dyn crate::application::LeaseHold>);
impl Environment for LostEndAckEnvironment {
    fn declaration(&self) -> EnvironmentDeclaration {
        self.0.declaration()
    }
    fn open<'a>(
        &'a self,
        lease: &'a LeaseId,
        terms: &'a LeaseTerms,
        provider: Arc<dyn AgentProvider>,
    ) -> EnvironmentFuture<'a, Result<EnvironmentLease, LeaseRefusal>> {
        Box::pin(async move {
            let mut opened = self.0.open(lease, terms, provider).await?;
            opened.hold = Arc::new(LostEndAckHold(opened.hold));
            Ok(opened)
        })
    }
    fn account<'a>(&'a self, lease: &'a LeaseId) -> EnvironmentFuture<'a, Option<LeaseCleanup>> {
        self.0.account(lease)
    }
}
impl crate::application::LeaseHold for LostEndAckHold {
    fn ends(
        &self,
    ) -> Option<
        EnvironmentFuture<'static, nessa_agent_domain::agent_execution::leases::LeaseEndCause>,
    > {
        self.0.ends()
    }
    fn model_provider(
        &self,
        binding: Arc<dyn AgentProvider>,
    ) -> Result<Arc<dyn AgentProvider>, AgentError> {
        self.0.model_provider(binding)
    }
    fn end(
        &self,
        cause: nessa_agent_domain::agent_execution::leases::LeaseEndCause,
    ) -> EnvironmentFuture<'_, crate::application::LeaseRelease> {
        Box::pin(async move {
            let _actual_reply = self.0.end(cause).await;
            crate::application::LeaseRelease::Unanswered
        })
    }
}

#[test]
#[ignore = "invoked only by the historical decline crash parent"]
fn historical_decline_crash_child() {
    let root = PathBuf::from(std::env::var_os("NESSA_MUTATION_ROOT").unwrap());
    let target = ConversationId::new(&std::env::var("NESSA_MUTATION_TARGET").unwrap()).unwrap();
    let stage = std::env::var("NESSA_DECLINE_STAGE").unwrap();
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            let provider = Arc::new(ProviderFactory::default());
            let audit = Arc::new(DeclineAuditFault {
                durable: Arc::new(
                    crate::infrastructure::DurableExecutionAudit::new(
                        root.join("decline-audit"),
                        Arc::new(TestClock),
                    )
                    .unwrap(),
                ),
                commit_lost_ack: stage == "audit-lost-ack",
                reject: AtomicBool::new(true),
                attempts: Mutex::new(Vec::new()),
            });
            let environment: crate::application::Environments =
                if std::env::var("NESSA_DECLINE_PHYSICAL").as_deref() == Ok("unknown") {
                    (Arc::new(LostEndAckEnvironment(
                        crate::infrastructure::in_process_environment(),
                    )) as Arc<dyn Environment>)
                        .into()
                } else {
                    crate::infrastructure::in_process_environment().into()
                };
            if stage == "sdk-and-decline" {
                provider.close_reports.lock().unwrap().push_back(
                    CleanupReport::confirmed(CloseOutcome { forced: false })
                        .with_audit(Err(AgentError::AuditFailure)),
                );
            }
            let (ownership, built) = ownership_wiring(&root, true, 1, None);
            let is_prepared = stage == "prepared";
            let storage_root = root.clone();
            let (service, _storage, _metadata) = fixture_with_agents_and_wiring(
                &root,
                crate::conversation_test_support::mode_agents(provider.clone(), audit),
                environment,
                crate::conversation_test_support::access_policy(),
                ProviderSessionErasers::default(),
                Arc::new(AcceptingCreationAudit),
                move |storage| {
                    if is_prepared {
                        Arc::new(PreparedDeclineStorage {
                            storage,
                            root: storage_root,
                        })
                    } else {
                        storage
                    }
                },
                |_, metadata| crate::application::ConversationWiring {
                    unfinished_turns: Some(crate::application::UnfinishedTurnsWiring {
                        marks: metadata.clone(),
                        backoff: FailureBackoff::default(),
                    }),
                    ownership: Some(ownership),
                    ..Default::default()
                },
            );
            recover_owned(&service, &root).await;
            let coordinator = built.lock().unwrap().take().unwrap();
            service.mark_unfinished(&target).await.unwrap();
            let live = service
                .resolve(&target, &caller("inspect-before-crash"))
                .await
                .unwrap();
            let lifetime = coordinator
                .active_lifetime_for_session(&conversation_session(&target))
                .unwrap();
            std::fs::write(root.join("decline-lifetime"), lifetime.as_str()).unwrap();
            tokio::time::timeout(Duration::from_secs(5), live.join_attachment_owner())
                .await
                .unwrap()
                .unwrap();
            assert_eq!(
                provider.open_calls.load(Ordering::SeqCst),
                1,
                "proof comes from the actual acquired SDK attachment"
            );
            let close = coordinator.end_lifetime(CloseCommand {
                lifetime,
                cause: LifetimeCause::HostClose,
                initiator: Initiator::Host(
                    HostActor::new("person", "panel", "original-crash-close").unwrap(),
                ),
                external_attachment: false,
                timeout: None,
            });
            if stage == "prepared" {
                let _ = close.await;
                unreachable!("the terminal save is held until process loss");
            }
            assert!(close.await.is_err());
            assert!(live.agent.recovery().list().await.is_empty());
            assert!(
                !live.agent.session().snapshot().await.unwrap().invocations[0]
                    .decline
                    .as_ref()
                    .unwrap()
                    .acknowledged()
            );
            publish_decline_ready(&root);
            std::future::pending::<()>().await;
        });
}

#[tokio::test]
async fn original_decline_preparation_and_audit_receipt_survive_actual_process_loss() {
    let _trace =
        tracing::subscriber::set_default(tracing_subscriber::fmt().with_test_writer().finish());
    use nessa_agent_domain::agent_execution::subagents::AgentLifetimeId;
    for (stage, physical) in [
        ("prepared", "confirmed"),
        ("audit-rejected", "confirmed"),
        ("audit-lost-ack", "confirmed"),
        ("prepared", "unknown"),
        ("sdk-and-decline", "confirmed"),
    ] {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("data");
        let target = id();
        crash_after_stop(&root, &target, false, "owed-root-close").await;
        let log = root.with_extension(format!("{stage}.log"));
        let output = std::fs::File::create(&log).unwrap();
        let mut process=ChildOwner(Command::new(std::env::current_exe().unwrap())
            .args(["--exact","application::service::sending::mutation::tests::parent_stop::confirmed_recovery::historical_decline_crash_child","--ignored","--nocapture"])
            .env("NESSA_MUTATION_ROOT",&root).env("NESSA_MUTATION_TARGET",target.to_string()).env("NESSA_DECLINE_STAGE",stage).env("NESSA_DECLINE_PHYSICAL",physical)
            .stdout(Stdio::from(output.try_clone().unwrap())).stderr(Stdio::from(output)).spawn().unwrap());
        wait_marker(&root, "decline-ready", &mut process, &log).await;
        process.0.kill().unwrap();
        assert!(!process.0.wait().unwrap().success());
        drop(process);
        let lifetime =
            AgentLifetimeId::new(std::fs::read_to_string(root.join("decline-lifetime")).unwrap())
                .unwrap();
        let original_audit = std::fs::read_dir(root.join("decline-audit"))
            .unwrap()
            .map(|entry| {
                let path = entry.unwrap().path();
                (path.clone(), std::fs::read(path).unwrap())
            })
            .collect::<Vec<_>>();
        assert_eq!(original_audit.len(), usize::from(stage == "audit-lost-ack"));
        let provider = Arc::new(ProviderFactory::default());
        let audit = Arc::new(DeclineAuditFault {
            durable: Arc::new(
                crate::infrastructure::DurableExecutionAudit::new(
                    root.join("decline-audit"),
                    Arc::new(TestClock),
                )
                .unwrap(),
            ),
            commit_lost_ack: false,
            reject: AtomicBool::new(true),
            attempts: Mutex::new(Vec::new()),
        });
        let (ownership, built) = ownership_wiring(&root, true, 1, None);
        let mut marks = None;
        let (service, storage, metadata) = fixture_with_agents_and_wiring(
            &root,
            crate::conversation_test_support::mode_agents(provider.clone(), audit.clone()),
            crate::infrastructure::in_process_environment().into(),
            crate::conversation_test_support::access_policy(),
            ProviderSessionErasers::default(),
            Arc::new(AcceptingCreationAudit),
            |storage| storage,
            |_, metadata| {
                let fault_marks = Arc::new(UnfinishedClearFault {
                    inner: metadata.clone(),
                    reject: AtomicBool::new(true),
                    commit: stage == "audit-lost-ack",
                });
                marks = Some(fault_marks.clone());
                crate::application::ConversationWiring {
                    unfinished_turns: Some(crate::application::UnfinishedTurnsWiring {
                        marks: fault_marks,
                        backoff: FailureBackoff::default(),
                    }),
                    ownership: Some(ownership),
                    ..Default::default()
                }
            },
        );
        let marks = marks.unwrap();
        recover_owned(&service, &root).await;
        let coordinator = built.lock().unwrap().take().unwrap();
        let retry = || CloseCommand {
            lifetime: lifetime.clone(),
            cause: LifetimeCause::HostClose,
            initiator: Initiator::Host(
                HostActor::new("different-person", "different-panel", "later-retry").unwrap(),
            ),
            external_attachment: false,
            timeout: None,
        };
        assert!(
            tokio::time::timeout(Duration::from_secs(5), coordinator.end_lifetime(retry()))
                .await
                .unwrap()
                .is_err(),
            "cold physical release cannot acknowledge a rejected original audit"
        );
        assert!(!storage
            .read_committed(conversation_session(&target))
            .await
            .unwrap()
            .unwrap()
            .snapshot()
            .unwrap()
            .invocations[0]
            .decline
            .as_ref()
            .unwrap()
            .acknowledged());
        audit.reject.store(false, Ordering::SeqCst);
        assert!(
            tokio::time::timeout(Duration::from_secs(5), coordinator.end_lifetime(retry()))
                .await
                .unwrap()
                .is_err(),
            "decline ACK cannot acknowledge an unanswered mark clear"
        );
        assert!(storage
            .read_committed(conversation_session(&target))
            .await
            .unwrap()
            .unwrap()
            .snapshot()
            .unwrap()
            .invocations[0]
            .decline
            .as_ref()
            .unwrap()
            .acknowledged());
        if stage == "sdk-and-decline" {
            assert!(UnfinishedTurns::marked(metadata.as_ref())
                .await
                .unwrap()
                .iter()
                .any(|mark| mark.conversation_id == target));
        }
        let attempts_after_ack = audit.attempts.lock().unwrap().len();
        marks.reject.store(false, Ordering::SeqCst);
        let recovered = tokio::time::timeout(
            Duration::from_secs(5),
            coordinator.end_lifetime(CloseCommand {
                lifetime: lifetime.clone(),
                cause: LifetimeCause::HostClose,
                initiator: Initiator::Host(
                    HostActor::new("different-person", "different-panel", "later-retry").unwrap(),
                ),
                external_attachment: false,
                timeout: None,
            }),
        )
        .await
        .unwrap();
        if physical == "confirmed" && stage != "sdk-and-decline" {
            assert!(
                recovered.is_ok(),
                "stage={stage} physical={physical}: {recovered:?}; audit={:?}; history={:?}",
                {
                    let attempts = audit.attempts.lock().unwrap();
                    attempts.clone()
                },
                storage
                    .read_committed(conversation_session(&target))
                    .await
                    .unwrap()
            );
            assert_eq!(
                coordinator.lifetime_state(&lifetime),
                Some(LifetimeState::Closed)
            );
        } else {
            assert!(
                recovered.is_err(),
                "neither an unknown physical result nor a separate SDK audit failure is acknowledged by successful decline evidence"
            );
            assert_eq!(
                coordinator.lifetime_state(&lifetime),
                Some(LifetimeState::Closing)
            );
        }
        assert_eq!(
            audit.attempts.lock().unwrap().len(),
            attempts_after_ack,
            "mark-clear retry rejoins the acknowledged original decision without redelivery"
        );
        let committed = storage
            .read_committed(conversation_session(&target))
            .await
            .unwrap()
            .unwrap()
            .snapshot()
            .unwrap()
            .clone();
        let record = committed
            .invocations
            .iter()
            .find(|record| record.request.execution_id.as_str() == "parent")
            .unwrap();
        assert!(record.decline.as_ref().unwrap().acknowledged());
        assert_eq!(
            record
                .decline
                .as_ref()
                .unwrap()
                .event()
                .actor
                .as_ref()
                .unwrap()
                .request_id(),
            "original-crash-close"
        );
        assert_eq!(
            record
                .scheduling
                .iter()
                .filter(|edge| edge.cause == SchedulingCause::NotResumed)
                .count(),
            1
        );
        assert_eq!(
            provider.open_calls.load(Ordering::SeqCst),
            0,
            "cleanup recovery must not dispatch another provider"
        );
        assert!(provider.executions.lock().unwrap().is_empty());
        assert_eq!(
            std::fs::read_dir(root.join("decline-audit"))
                .unwrap()
                .count(),
            1
        );
        for (path, bytes) in original_audit {
            assert_eq!(
                std::fs::read(path).unwrap(),
                bytes,
                "lost ACK reuses original durable metadata"
            );
        }
        for record in audit.attempts.lock().unwrap().iter() {
            assert_eq!(record.resumed_by().request_id(), "original-crash-close");
        }
        retire(service, storage, metadata).await;
    }
}

struct UnfinishedClearFault {
    inner: Arc<LocalConversationStore>,
    reject: AtomicBool,
    commit: bool,
}
impl UnfinishedTurns for UnfinishedClearFault {
    fn mark(&self, id: &ConversationId) -> ConversationFuture<'_, ()> {
        self.inner.mark(id)
    }
    fn clear(&self, id: &ConversationId) -> ConversationFuture<'_, ()> {
        let id = id.clone();
        Box::pin(async move {
            let reject = self.reject.load(Ordering::SeqCst);
            if !reject || self.commit {
                UnfinishedTurns::clear(self.inner.as_ref(), &id).await?;
            }
            if reject {
                Err(ConversationError::Metadata)
            } else {
                Ok(())
            }
        })
    }
    fn defer(
        &self,
        id: &ConversationId,
        failures: u32,
        retry_at_ms: u64,
    ) -> ConversationFuture<'_, ()> {
        self.inner.defer(id, failures, retry_at_ms)
    }
    fn marked(&self) -> ConversationFuture<'_, Vec<crate::application::UnfinishedMark>> {
        self.inner.marked()
    }
}

#[tokio::test]
async fn unfinished_clear_rejection_or_lost_ack_cannot_retire_the_root_evidence_owner() {
    for commit in [false, true] {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("data");
        let provider = Arc::new(ProviderFactory::default());
        let mut marks = None;
        let (ownership, built_coord) = ownership_wiring(&root, true, 1, None);
        let (service, storage, metadata) = fixture_wired(&root, provider.clone(), |_, metadata| {
            let fault_marks = Arc::new(UnfinishedClearFault {
                inner: metadata.clone(),
                reject: AtomicBool::new(true),
                commit,
            });
            marks = Some(fault_marks.clone());
            crate::application::ConversationWiring {
                unfinished_turns: Some(crate::application::UnfinishedTurnsWiring {
                    marks: fault_marks,
                    backoff: FailureBackoff::default(),
                }),
                ownership: Some(ownership),
                ..Default::default()
            }
        });
        let marks = marks.unwrap();
        recover_owned(&service, &root).await;
        let coordinator = built_coord.lock().unwrap().take().unwrap();
        let target = id();
        opened(&service, &provider, &target).await;
        service.mark_unfinished(&target).await.unwrap();
        let opening = Arc::downgrade(
            service
                .inner
                .conversations
                .lock()
                .await
                .get(&target)
                .unwrap(),
        );
        let lifetime = coordinator
            .active_lifetime_for_session(&conversation_session(&target))
            .unwrap();
        let command = || CloseCommand {
            lifetime: lifetime.clone(),
            cause: LifetimeCause::HostClose,
            initiator: Initiator::Host(HostActor::new("person", "panel", "clear-mark").unwrap()),
            external_attachment: false,
            timeout: None,
        };
        assert!(
            tokio::time::timeout(Duration::from_secs(5), coordinator.end_lifetime(command()))
                .await
                .unwrap()
                .is_err()
        );
        assert!(opening.upgrade().is_some());
        assert_ne!(
            coordinator.lifetime_state(&lifetime),
            Some(LifetimeState::Closed)
        );
        assert_eq!(
            UnfinishedTurns::marked(metadata.as_ref())
                .await
                .unwrap()
                .is_empty(),
            commit
        );
        marks.reject.store(false, Ordering::SeqCst);
        tokio::time::timeout(Duration::from_secs(5), coordinator.end_lifetime(command()))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            coordinator.lifetime_state(&lifetime),
            Some(LifetimeState::Closed)
        );
        assert!(opening.upgrade().is_none());
        assert!(UnfinishedTurns::marked(metadata.as_ref())
            .await
            .unwrap()
            .is_empty());
        retire(service, storage, metadata).await;
    }
}

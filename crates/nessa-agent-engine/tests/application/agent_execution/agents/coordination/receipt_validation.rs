//! Received permission evidence remains owned while a saved observation blocks validation.
use super::*;
use crate::agent_execution::{
    executions::{ExecutionEvent, ExecutionUpdate},
    permissions::{ApprovalAttribution, ApprovalBasis, CancellationOrigin},
    sessions::{
        SessionLoad, SessionSaveGeneration, SessionSaveReceipt, SessionSaveUnit, SessionStorage,
        SessionStorageLease, StorageFuture,
    },
    tools::ToolReviewInput,
};
use nessa_agent_domain::agent_execution::{
    executions::InvocationKind,
    permissions::{
        CustomPermissionCancellationReason, PermissionCancellationReason, PermissionDecision,
        PermissionEffect, PermissionId, PermissionOfferPolicy, PermissionOption,
        PermissionOptionId, PermissionOptions, PermissionRequest, PermissionScope,
    },
    sessions::SessionId,
    tools::{ToolCallId, ToolObservation},
};
use nessa_agent_ports::agent_execution::sessions::queued_turn;
use std::{
    future::{poll_fn, Future},
    task::Poll,
};

type SaveGate = Arc<StateMutex<Option<(oneshot::Sender<()>, oneshot::Receiver<()>)>>>;
struct Storage {
    backing: InMemoryStorage,
    gate: SaveGate,
}
struct Lease {
    backing: Box<dyn SessionStorageLease>,
    gate: SaveGate,
}
impl SessionStorage for Storage {
    fn open(&self, id: SessionId) -> StorageFuture<'_, Box<dyn SessionStorageLease>> {
        Box::pin(async {
            Ok(Box::new(Lease {
                backing: self.backing.open(id).await?,
                gate: self.gate.clone(),
            }) as Box<dyn SessionStorageLease>)
        })
    }
}
impl SessionStorageLease for Lease {
    fn load(&self) -> StorageFuture<'_, SessionLoad> {
        self.backing.load()
    }
    fn save_changes(
        &self,
        binding: SessionSaveGeneration,
        units: Vec<SessionSaveUnit>,
    ) -> StorageFuture<'_, SessionSaveReceipt> {
        Box::pin(async {
            let gate = self.gate.lock().unwrap().take();
            if let Some((entered, release)) = gate {
                entered.send(()).unwrap();
                release.await.unwrap();
            }
            self.backing.save_changes(binding, units).await
        })
    }
    fn erase(&self) -> StorageFuture<'_, ()> {
        self.backing.erase()
    }
}

#[tokio::test(start_paused = true)]
async fn received_permission_receipt_finishes_validation_after_close() {
    for cancel in [false, true] {
        for valid in [false, true] {
            let gate = SaveGate::default();
            let manager = SessionManager::open(
                None,
                Arc::new(Storage {
                    backing: InMemoryStorage::new(),
                    gate: gate.clone(),
                }),
                std::sync::Arc::new(
                    nessa_agent_engine::agent_execution::sessions::RuntimeMessageCommitClock::new(),
                ),
            )
            .await
            .unwrap();
            let backend = Arc::new(Backend::default());
            let agent = attached_agent(Arc::new(Provider(backend.clone())), manager)
                .await
                .unwrap();
            let request = input();
            let execution = request.execution_id.clone();
            let manager = &agent.inner.manager;
            let index = manager
                .begin(request, Submitter::owner(actor()))
                .await
                .unwrap();
            manager
                .record_queue_admission(execution.clone(), InvocationKind::Queued, actor())
                .await
                .unwrap();
            manager
                .record_queue_selection(execution.clone())
                .await
                .unwrap();
            let accepted = manager.submission(&execution).await.unwrap();
            let dispatch = queued_turn::dispatched(accepted).scheduling.pop().unwrap();
            manager.record_scheduling(index, dispatch).await.unwrap();
            manager.begin_dispatch(&execution);
            let decision =
                PermissionDecision::new(PermissionEffect::Allow, PermissionScope::request());
            let option = PermissionOptionId::new("allow").unwrap();
            let options = PermissionOptions::new(
                vec![PermissionOption::new(option.clone(), "Allow", decision.clone()).unwrap()],
                &PermissionOfferPolicy::new(vec![decision]).unwrap(),
            )
            .unwrap();
            let id = PermissionId::new("review").unwrap();
            let tool = ToolCallId::new("tool").unwrap();
            let original = ToolReviewInput {
                name: "read".into(),
                arguments_json: "{}".into(),
            };
            let permission = PermissionRequest::new(
                id.clone(),
                execution.clone(),
                tool.clone(),
                options.clone(),
            );
            let receipt_input = if valid {
                original.clone()
            } else {
                ToolReviewInput {
                    name: "different".into(),
                    arguments_json: "{}".into(),
                }
            };
            let attribution = ApprovalAttribution::new(actor(), ApprovalBasis::Explicit);
            let reason = PermissionCancellationReason::custom(
                CustomPermissionCancellationReason::new("withdraw", "caller withdrew review")
                    .unwrap(),
            );
            if cancel {
                let permission = permission.into_cancelled(reason.clone()).unwrap();
                *backend.cancellation.lock().unwrap() = Some(
                    PermissionCancellation::from_record(
                        ExecutionSessionId::new("handoff").unwrap(),
                        permission,
                        receipt_input,
                        CancellationOrigin::Client(actor()),
                    )
                    .unwrap(),
                );
            } else {
                let permission = permission.into_answered(&execution, &option).unwrap();
                *backend.answer.lock().unwrap() = Some(
                    nessa_agent_ports::runner::permission_resolution(
                        ExecutionSessionId::new("handoff").unwrap(),
                        permission,
                        receipt_input,
                        attribution.clone(),
                    )
                    .unwrap(),
                );
            }
            let (entered, saving) = oneshot::channel();
            let (release, waiting) = oneshot::channel();
            *gate.lock().unwrap() = Some((entered, waiting));
            let writer = tokio::spawn({
                let agent = agent.clone();
                let execution = execution.clone();
                async move {
                    agent
                        .inner
                        .manager
                        .event(ExecutionEvent::new(
                            execution,
                            ExecutionUpdate::PermissionRequested {
                                id: PermissionId::new("review").unwrap(),
                                tool_id: tool,
                                observation: ToolObservation::default(),
                                input: original,
                                options,
                                deadline: None,
                            },
                        ))
                        .await
                }
            });
            timeout(Duration::from_secs(2), saving)
                .await
                .unwrap()
                .unwrap();
            let mut control = tokio::spawn({
                let agent = agent.clone();
                async move {
                    if cancel {
                        agent
                            .cancel_permission(PermissionCancellationRequest {
                                key: None,
                                execution_id: execution,
                                id,
                                reason,
                                actor: actor(),
                            })
                            .await
                            .map(|_| ())
                    } else {
                        agent
                            .answer_permission(PermissionAnswer {
                                key: None,
                                execution_id: execution,
                                id,
                                option_id: option,
                                attribution,
                            })
                            .await
                            .map(|_| ())
                            .map_err(|failure| failure.into_parts().0)
                    }
                }
            });
            timeout(Duration::from_secs(2), backend.receipt_returned.notified())
                .await
                .unwrap();
            let closing = agent.close(actor());
            tokio::pin!(closing);
            assert!(poll_fn(|cx| Poll::Ready(closing.as_mut().poll(cx)))
                .await
                .is_pending());
            // Let every ready task observe stop while storage still owns the
            // evidence lock. A received receipt must remain pending validation.
            assert!(timeout(Duration::from_millis(1), &mut control)
                .await
                .is_err());
            release.send(()).unwrap();
            writer.await.unwrap().unwrap();
            let result = timeout(Duration::from_secs(2), control)
                .await
                .unwrap()
                .unwrap();
            if valid {
                assert_eq!(result, Ok(()));
            } else {
                assert!(matches!(result, Err(AgentError::Protocol(_))), "{result:?}");
            }
            timeout(Duration::from_secs(2), closing)
                .await
                .unwrap()
                .unwrap();
        }
    }
}

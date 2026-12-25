pub(super) use nessa_agent_domain::agent_execution::executions::*;
pub(super) use nessa_agent_domain::agent_execution::permissions::*;
pub(super) use nessa_agent_domain::agent_execution::prompts::*;
pub(super) use nessa_agent_domain::agent_execution::sessions::*;
pub(super) use nessa_agent_domain::agent_execution::tools::*;
pub(super) use nessa_agent_domain::common::value_objects::TokenLimits;
pub(super) use nessa_agent_domain::effective_capabilities::value_objects::{
    BindingRestrictions, EffectiveCapabilities,
};
pub(super) use nessa_agent_domain::model_metadata::value_objects::{Modalities, ModelFeatures};
pub(super) use nessa_agent_engine::agent_execution::agents::*;
pub(super) use nessa_agent_engine::agent_execution::executions::*;
pub(super) use nessa_agent_engine::agent_execution::permissions::*;
use nessa_agent_engine::agent_execution::providers::NativeExecutionHandoff;
pub(super) use nessa_agent_engine::agent_execution::providers::*;
pub(super) use nessa_agent_engine::agent_execution::sessions::*;
pub(super) use nessa_agent_engine::agent_execution::tools::*;
pub(super) use nessa_agent_engine::dto::{ModalitiesDto, ModelMetadataDto, ReasoningDto};
pub(super) use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc, Mutex,
};

pub(super) struct AcceptingAudit;
impl ExecutionAudit for AcceptingAudit {
    fn record(&self, _record: ExecutionAuditRecord) -> AgentFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }
}

pub(super) async fn attached_agent(
    provider: Arc<dyn AgentProvider>,
    manager: SessionManager,
) -> Result<Agent, AgentError> {
    let agent = Agent::prepare(provider, manager, Arc::new(AcceptingAudit))
        .await
        .map_err(|error| error.cause().clone())?;
    let authorization =
        agent.authorize_attachment(AttachmentRequest::CallerRequested(close_action()))?;
    agent.start_attachment(authorization)?.wait().await?;
    Ok(agent)
}

pub(super) struct RecordingSession {
    pub(super) prompts: AtomicUsize,
}
impl ProviderSessionBackend for RecordingSession {
    fn prepare_invocation(&self) -> ProviderOperationFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }
    fn execute(
        &self,
        input: ProviderInputFuture,
        handoff: NativeExecutionHandoff,
    ) -> ProviderExecutionFuture<'_> {
        Box::pin(async move {
            if let Err(error) = input.await {
                return ProviderExecutionReply::Rejected(error);
            }
            if let Err(error) = handoff() {
                return ProviderExecutionReply::Rejected(error);
            }

            let result: Result<ExecutionOutcome, AgentError> = {
                async move {
                    self.prompts.fetch_add(1, Ordering::SeqCst);
                    Ok(ExecutionOutcome::Completed)
                }
            }
            .await;
            ProviderExecutionReply::Finished(ExecutionReport::new(
                Some(result),
                None,
                ProviderSessionState::Usable,
            ))
        })
    }
    fn answer_question(&self, _: QuestionAnswer) -> ProviderOperationFuture<'_, ()> {
        Box::pin(async {
            Err(ProviderOperationFailure::new(
                AgentError::Unsupported("this fixture asks nothing".into()),
                ProviderSessionState::Usable,
            ))
        })
    }
    fn answer_permission(
        &self,
        _answer: PermissionAnswer,
    ) -> ProviderOperationFuture<'_, PermissionResolution> {
        Box::pin(async {
            Err(ProviderOperationFailure::permission_answer(
                AgentError::StalePermission,
                ProviderSessionState::Usable,
                PermissionSelectionState::Pending,
            ))
        })
    }
    fn cancel_permission(
        &self,
        _input: PermissionCancellationRequest,
    ) -> ProviderOperationFuture<'_, PermissionCancellation> {
        Box::pin(async {
            Err(ProviderOperationFailure::new(
                AgentError::StalePermission,
                ProviderSessionState::Usable,
            ))
        })
    }
    fn close(&self, _origin: SessionCloseRequest) -> CleanupFuture<'_> {
        Box::pin(async { CleanupReport::confirmed(CloseOutcome { forced: false }) })
    }
}
pub(super) struct OfflineSession;
impl ProviderSessionBackend for OfflineSession {
    fn prepare_invocation(&self) -> ProviderOperationFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }
    fn execute(
        &self,
        input: ProviderInputFuture,
        handoff: NativeExecutionHandoff,
    ) -> ProviderExecutionFuture<'_> {
        Box::pin(async move {
            if let Err(error) = input.await {
                return ProviderExecutionReply::Rejected(error);
            }
            if let Err(error) = handoff() {
                return ProviderExecutionReply::Rejected(error);
            }

            let result: Result<ExecutionOutcome, AgentError> =
                { async { Err(AgentError::Closed) } }.await;
            ProviderExecutionReply::Finished(ExecutionReport::new(
                Some(result),
                None,
                ProviderSessionState::Usable,
            ))
        })
    }
    fn answer_question(&self, _: QuestionAnswer) -> ProviderOperationFuture<'_, ()> {
        Box::pin(async {
            Err(ProviderOperationFailure::new(
                AgentError::Unsupported("this fixture asks nothing".into()),
                ProviderSessionState::Usable,
            ))
        })
    }
    fn answer_permission(
        &self,
        _answer: PermissionAnswer,
    ) -> ProviderOperationFuture<'_, PermissionResolution> {
        Box::pin(async {
            Err(ProviderOperationFailure::permission_answer(
                AgentError::Closed,
                ProviderSessionState::Usable,
                PermissionSelectionState::Pending,
            ))
        })
    }
    fn cancel_permission(
        &self,
        _input: PermissionCancellationRequest,
    ) -> ProviderOperationFuture<'_, PermissionCancellation> {
        Box::pin(async {
            Err(ProviderOperationFailure::new(
                AgentError::StalePermission,
                ProviderSessionState::Usable,
            ))
        })
    }
    fn close(&self, _origin: SessionCloseRequest) -> CleanupFuture<'_> {
        Box::pin(async move {
            let result: Result<CloseOutcome, AgentError> =
                { async { Err(AgentError::CleanupUncertain) } }.await;
            match result {
                Ok(outcome) => CleanupReport::confirmed(outcome),
                Err(error) => CleanupReport::unconfirmed(error),
            }
        })
    }
}
pub(super) fn capabilities() -> EffectiveCapabilities {
    capabilities_within(TokenLimits::new(1000, 100).unwrap())
}
pub(super) fn capabilities_within(limits: TokenLimits) -> EffectiveCapabilities {
    capabilities_of("fixture", limits, None)
}
/// A model that can think hard or not.
pub(super) fn capabilities_thinking(model: &str) -> EffectiveCapabilities {
    let efforts = ReasoningDto {
        effort_levels: vec!["low".into(), "high".into()],
    };
    capabilities_of(model, TokenLimits::new(1000, 100).unwrap(), Some(efforts))
}
fn capabilities_of(
    model: &str,
    limits: TokenLimits,
    reasoning: Option<ReasoningDto>,
) -> EffectiveCapabilities {
    let thinks = reasoning.is_some();
    let text = ModalitiesDto {
        text: true,
        image: false,
        audio: false,
    };
    let model = ModelMetadataDto::into_metadata(
        ModelMetadataDto {
            provider: "anthropic".into(),
            model_id: model.into(),
            display_name: model.into(),
            input: text,
            image_input: None,
            output: text,
            tool_use: true,
            reasoning,
            fast_mode: false,
            max_context_window_tokens: limits.max_context_window(),
            max_output_tokens: limits.max_output(),
            knowledge_cutoff: "2026-01".into(),
            documentation_url: "https://example.com".into(),
            provider_ids: Vec::new(),
        },
        &nessa_types::agents::AgentRegistry::compiled(),
    )
    .unwrap();
    let text = Modalities::new(true, false, false).unwrap();
    EffectiveCapabilities::new(
        &model,
        BindingRestrictions::new(
            ModelFeatures::new(text, text, true, thinks, false),
            model.limits(),
        ),
        model.limits(),
    )
    .unwrap()
}

pub(super) fn capabilities_ref() -> &'static EffectiveCapabilities {
    static CAPABILITIES: std::sync::OnceLock<EffectiveCapabilities> = std::sync::OnceLock::new();
    CAPABILITIES.get_or_init(capabilities)
}
pub(super) fn attribution() -> ApprovalAttribution {
    ApprovalAttribution::new(
        ActionContext::new("nessa.binding-fixture", "nessa.cli", "fixture-answer").unwrap(),
        ApprovalBasis::Mode(ApprovalModeSnapshot::new("fixture-file-policy", "1").unwrap()),
    )
}

pub(super) fn pending_permission() -> PermissionRequest {
    PermissionRequest::new(
        PermissionId::new("permission").unwrap(),
        ExecutionId::new("execution").unwrap(),
        ToolCallId::new("tool").unwrap(),
        PermissionOptions::new(
            vec![PermissionOption::new(
                PermissionOptionId::new("allow").unwrap(),
                "Allow this write",
                PermissionDecision::new(PermissionEffect::Allow, PermissionScope::request()),
            )
            .unwrap()],
            &PermissionOfferPolicy::once_only(),
        )
        .unwrap(),
    )
}

pub(super) fn pending_controller() -> ExecutionController {
    let request = pending_permission();
    let mut controller = ExecutionController::new(ExecutionSessionId::new("fixture").unwrap());
    controller
        .begin_execution(request.execution_id().clone())
        .unwrap();
    let tool = ToolCallUpdate::new(request.tool_id().clone(), None, None, None, None, None);
    controller
        .tool_event(request.execution_id(), tool.clone())
        .unwrap();
    controller
        .request_permission(
            request.execution_id(),
            request.id().clone(),
            tool,
            review_input(),
            request.options().clone(),
            None,
        )
        .unwrap();
    controller
}

pub(super) struct InMemoryPermissionBackend {
    pub(super) execution: Mutex<ExecutionController>,
    pub(super) cancellations: Mutex<Vec<PermissionCancellation>>,
    pub(super) closures: Mutex<Vec<SessionClosureRecord>>,
}
impl ProviderSessionBackend for InMemoryPermissionBackend {
    fn prepare_invocation(&self) -> ProviderOperationFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }
    fn execute(
        &self,
        _: ProviderInputFuture,
        _handoff: NativeExecutionHandoff,
    ) -> ProviderExecutionFuture<'_> {
        Box::pin(async move {
            let result: Result<ExecutionOutcome, AgentError> =
                { async { Err(AgentError::Unsupported("permission-only fixture".into())) } }.await;
            ProviderExecutionReply::Rejected(result.expect_err("fixture rejects execution"))
        })
    }
    fn answer_question(&self, _: QuestionAnswer) -> ProviderOperationFuture<'_, ()> {
        Box::pin(async {
            Err(ProviderOperationFailure::new(
                AgentError::Unsupported("this fixture asks nothing".into()),
                ProviderSessionState::Usable,
            ))
        })
    }
    fn answer_permission(
        &self,
        answer: PermissionAnswer,
    ) -> ProviderOperationFuture<'_, PermissionResolution> {
        Box::pin(async move {
            let result: Result<PermissionResolution, AgentError> =
                { async move { self.execution.lock().unwrap().answer_permission(answer) } }.await;
            result.map_err(|error| {
                ProviderOperationFailure::permission_answer(
                    error,
                    ProviderSessionState::Usable,
                    PermissionSelectionState::Pending,
                )
            })
        })
    }
    fn cancel_permission(
        &self,
        input: PermissionCancellationRequest,
    ) -> ProviderOperationFuture<'_, PermissionCancellation> {
        Box::pin(async move {
            let result: Result<PermissionCancellation, AgentError> = {
                async move {
                    let record = self.execution.lock().unwrap().cancel_review(input)?;
                    self.cancellations.lock().unwrap().push(record.clone());
                    Ok(record)
                }
            }
            .await;
            result
                .map_err(|error| ProviderOperationFailure::new(error, ProviderSessionState::Usable))
        })
    }
    fn close(&self, origin: SessionCloseRequest) -> CleanupFuture<'_> {
        Box::pin(async move {
            let result: Result<CloseOutcome, AgentError> = {
                async move {
                    let records = self
                        .execution
                        .lock()
                        .unwrap()
                        .close(origin.reason(), origin.origin())?;
                    for record in records {
                        match record {
                            ExecutionAuditRecord::Cancelled(record) => {
                                self.cancellations.lock().unwrap().push(record)
                            }
                            ExecutionAuditRecord::SessionClosed(record) => {
                                self.closures.lock().unwrap().push(record)
                            }
                            ExecutionAuditRecord::Finished(_) => {
                                panic!("close cannot finish an execution")
                            }
                            ExecutionAuditRecord::Answered(_) => {
                                panic!("close cannot answer permissions")
                            }
                            ExecutionAuditRecord::QueueReordered(_) => {
                                panic!("close cannot reorder pending work")
                            }
                            ExecutionAuditRecord::EffortLevelChanged(_) => {
                                panic!("close cannot change the effort level")
                            }
                            ExecutionAuditRecord::UntestedVersionLaunch(_) => {
                                panic!("close cannot start a process")
                            }
                            ExecutionAuditRecord::ConfigurationControlled(_) => {
                                panic!("close cannot issue a native configuration control")
                            }
                            ExecutionAuditRecord::Attachment(_)
                            | ExecutionAuditRecord::QueueAdmitted(_)
                            | ExecutionAuditRecord::QueueSettled(_)
                            | ExecutionAuditRecord::SteeringAcknowledged(_) => {}
                            ExecutionAuditRecord::ReviewDeclined(_) => {
                                panic!("close cannot decline a review")
                            }
                            ExecutionAuditRecord::QuestionAnswered(_) => {
                                panic!("close cannot answer a question")
                            }
                            ExecutionAuditRecord::QuestionRefused(_) => {
                                panic!("close cannot refuse a question")
                            }
                            ExecutionAuditRecord::LateProviderResult(_) => {
                                panic!("close cannot record a late provider result")
                            }
                            ExecutionAuditRecord::NativeHooksLaunch(_) => {
                                panic!("close cannot record a hooks launch")
                            }
                            ExecutionAuditRecord::TurnResumed(_) => {
                                panic!("close cannot resume a turn")
                            }
                        }
                    }
                    Ok(CloseOutcome { forced: false })
                }
            }
            .await;
            match result {
                Ok(outcome) => CleanupReport::confirmed(outcome),
                Err(error) => CleanupReport::unconfirmed(error),
            }
        })
    }
}

pub(super) fn review_input() -> ToolReviewInput {
    ToolReviewInput {
        name: "fixture-write".into(),
        arguments_json: r#"{"target":"file.txt","text":"exact content"}"#.into(),
    }
}

pub(super) fn close_action() -> ActionContext {
    ActionContext::new("test-user", "test", "close").unwrap()
}

/// A fixture that has physically cleaned up but failed its independent evidence effect.
pub(super) fn cleaned_with_error(error: AgentError) -> CleanupReport {
    CleanupReport::new(
        ResourceCleanup::Confirmed(CloseOutcome { forced: false }),
        Err(error),
    )
}

//! Adapter coordination for validated execution state and attributed evidence.
#![deny(missing_docs)]

use super::{
    limits::{validate_message_chunk, validate_observation_id},
    AdmittedQuestion, ExecutionAuditRecord, ExecutionEvent, ExecutionUpdate,
    PermissionAuthoritySource, SessionClosureRecord,
};
use crate::agent_execution::agents::AgentError;
use crate::agent_execution::permissions::{
    validate_hook_withdrawal, ApprovalAttribution, ApprovalBasis, ApprovalRuleReference,
    CancellationOrigin, PermissionAnswer, PermissionAnswerDelivery, PermissionCancellation,
    PermissionCancellationRequest, PermissionResolution, ReviewDeclineRecord,
};
use crate::agent_execution::tools::ToolReviewInput;
use nessa_agent_domain::agent_execution::questions::{AgentQuestion, QuestionId};
use nessa_agent_domain::agent_execution::{
    executions::*,
    permissions::*,
    sessions::{ExecutionSession, ExecutionSessionId, HistoricalToolUndo},
    tools::*,
    ExecutionError,
};
use std::collections::{HashMap, HashSet};

#[doc(hidden)]
pub const MAX_TOOLS: usize = 4096;
pub(crate) const MAX_EXECUTION_PERMISSIONS: usize = 4096;
const MAX_RETAINED_BYTES: usize = 32 * 1024 * 1024;

/// Controller-owned admission charge for a historical review request.
/// The retention witness consumes this charge without inventing pending state.
#[derive(Clone, Copy, Debug)]
pub(crate) struct HistoricalReviewCost {
    bytes: usize,
}
impl HistoricalReviewCost {
    pub(crate) fn bytes(self) -> usize {
        self.bytes
    }
}
pub(crate) enum SubagentToolUndo {
    Observed {
        tool: ToolCallId,
        previous: Option<ToolObservationUndo>,
        bytes: usize,
    },
    Promoted {
        tool: ToolCallId,
        previous: ToolObservation,
        bytes: usize,
    },
}
/// Moved touched-owner state; only a disposable historical witness consumes it.
pub(crate) struct RetentionControllerUndo {
    tool: Option<HistoricalToolUndo>,
    subagent_tool: Option<SubagentToolUndo>,
    permission: Option<(ExecutionId, PermissionId)>,
    tool_bytes: usize,
}

/// Ephemeral execution coordination shared by session adapters. The aggregate
/// owns lifecycle decisions; this controller pairs review input with permissions
/// and projects accepted observations. It owns no transport or durable history.
#[derive(Debug)]
pub struct ExecutionController {
    authority: PermissionAuthoritySource,
    session: ExecutionSession,
    review_inputs: HashMap<PermissionId, (ToolReviewInput, usize)>,
    /// The deadline each pending review published, by review.
    published_deadlines: HashMap<PermissionId, PermissionReviewDeadline>,
    /// Reviews their own deadline settled, with the deadline they published,
    /// waiting for the one notice that says so. Taking an entry is what makes
    /// the notice once-only.
    deadline_settled: HashMap<PermissionId, PermissionReviewDeadline>,
    admitted_question_ids: HashSet<QuestionId>,
    subagent_tools: HashMap<ToolCallId, ToolObservation>,
    retained_tool_bytes: usize,
    retained_subagent_tool_bytes: usize,
    retained_review_bytes: usize,
    native_hooks: Option<bool>,
}
impl ExecutionController {
    /// Maximum distinct question admissions in one execution, including answered
    /// and cancelled asks. Compact identities remain reserved until settlement.
    pub const MAX_QUESTIONS_PER_EXECUTION: usize = 4096;

    /// Creates an idle live aggregate for provider context `id`, with empty tool
    /// and permission observations. This does not open a provider or load history.
    pub fn new(id: ExecutionSessionId) -> Self {
        Self::with_authority_source(id, PermissionAuthoritySource::default())
    }
    #[doc(hidden)]
    pub fn with_authority_source(
        id: ExecutionSessionId,
        authority: PermissionAuthoritySource,
    ) -> Self {
        Self {
            authority,
            session: ExecutionSession::new(id),
            review_inputs: HashMap::new(),
            published_deadlines: HashMap::new(),
            deadline_settled: HashMap::new(),
            admitted_question_ids: HashSet::new(),
            subagent_tools: HashMap::new(),
            retained_tool_bytes: 0,
            retained_subagent_tool_bytes: 0,
            retained_review_bytes: 0,
            native_hooks: None,
        }
    }
    /// Stamp every tool event with the hooks choice of the process start this
    /// controller belongs to. One execution runs on one process start, so the
    /// stamp is the choice each call ran under. `None` leaves events unstamped.
    #[doc(hidden)]
    pub fn launched_with(mut self, native_hooks: Option<bool>) -> Self {
        self.native_hooks = native_hooks;
        self
    }
    /// Read-only carrier for the handles this controller issues on successful begin.
    pub fn permission_authority_source(&self) -> PermissionAuthoritySource {
        self.authority.clone()
    }
    /// Whether this live attachment has already recorded its permanent closure.
    /// Adapters may skip repeated teardown recording; this does not confirm resource cleanup.
    pub fn is_closed(&self) -> bool {
        self.session.is_closed()
    }

    /// Identity of the provider context owned by this live aggregate.
    pub fn id(&self) -> &ExecutionSessionId {
        self.session.id()
    }
    /// Execution still owned by the aggregate, absent after settlement or while idle.
    /// Adapters use this authoritative correlation when selecting lifecycle causes.
    pub fn active_execution_id(&self) -> Option<&ExecutionId> {
        self.session.active_execution()
    }
    /// Admits `id` as the sole active execution, retaining it until settlement.
    /// Returns Busy for an active run, Closed for a retired aggregate, or
    /// InvalidInput when the identity was already admitted by this live attachment. Identity history grows linearly until aggregate drop;
    /// normal settlement releases observations but never makes an ID reusable.
    pub fn begin_execution(&mut self, id: ExecutionId) -> Result<(), AgentError> {
        self.session.begin_execution(id).map_err(domain_error)?;
        self.authority.publish(
            self.session
                .permission_authority()
                .expect("successful execution admission"),
        );
        self.retained_tool_bytes = 0;
        self.subagent_tools.clear();
        self.retained_subagent_tool_bytes = 0;
        Ok(())
    }
    fn event(
        &self,
        execution: &ExecutionId,
        update: ExecutionUpdate,
    ) -> Result<ExecutionEvent, AgentError> {
        self.check_execution(execution)?;
        Ok(ExecutionEvent::new(execution.clone(), update))
    }
    /// Correlates the agent's published `plan` with the current execution.
    /// A stale or inactive target returns an error; no I/O is done.
    pub fn plan_event(
        &self,
        execution: &ExecutionId,
        plan: super::PlanProgress,
    ) -> Result<ExecutionEvent, AgentError> {
        if self.session.is_closed() {
            return Err(AgentError::Closed);
        }
        self.event(execution, ExecutionUpdate::Plan(plan))
    }
    /// Correlates observed `message` with the current execution without I/O.
    /// Supply the captured `execution` ID; a stale or inactive target returns an error.
    /// Returns Closed after session closure, or a protocol error without an active execution
    /// or when the chunk exceeds [`ExecutionEvent::MAX_MESSAGE_CHUNK_BYTES`].
    pub fn message_event(
        &self,
        execution: &ExecutionId,
        message: MessageChunk,
    ) -> Result<ExecutionEvent, AgentError> {
        validate_message_chunk(&message)?;
        if self.session.is_closed() {
            return Err(AgentError::Closed);
        }
        self.event(execution, ExecutionUpdate::Message(message))
    }
    /// Correlates the adapter-established `outcome` with the active execution.
    /// Supply the captured `execution` ID; a stale or inactive target returns an error.
    /// This constructs a projection without settling the aggregate or publishing
    /// evidence. Returns a protocol error when no execution is active.
    pub fn finished_event(
        &self,
        execution: &ExecutionId,
        outcome: ExecutionOutcome,
    ) -> Result<ExecutionEvent, AgentError> {
        self.event(execution, ExecutionUpdate::Finished(outcome))
    }
    /// Applies sparse `update` to the active execution's tool and creates its event.
    /// Supply the captured `execution` ID; a stale or inactive target returns an error.
    /// Returns a protocol error for an invalid domain transition or retention limit,
    /// and InvalidInput for an oversized tool identity. No event is published here.
    pub fn tool_event(
        &mut self,
        execution: &ExecutionId,
        update: ToolCallUpdate,
    ) -> Result<ExecutionEvent, AgentError> {
        self.validate_tool_retention(execution, &update)?;
        if self.subagent_tools.contains_key(update.id()) {
            return Err(AgentError::Protocol(
                "subagent tool cannot become a top-level tool".into(),
            ));
        }
        self.observe_tool(execution, update.clone())?;
        let event = self.event(execution, ExecutionUpdate::Tool(update))?;
        Ok(match self.native_hooks {
            Some(allowed) => event.with_native_hooks(allowed),
            None => event,
        })
    }
    /// Creates an observation for a subagent tool call attributed to `parent_id`
    /// in the active execution without adding it to the main turn's tool map or budget.
    ///
    /// # Errors
    /// Returns [`AgentError::Closed`] after session closure, [`AgentError::InvalidInput`]
    /// for an inactive/different execution or an oversized identity, and
    /// [`AgentError::Protocol`] when `parent_id` equals `update.id()`, the MCP identity
    /// conflicts with an earlier observation, or retention limits are exceeded.
    pub fn subagent_tool_event(
        &mut self,
        execution: &ExecutionId,
        parent_id: ToolCallId,
        update: ToolCallUpdate,
    ) -> Result<ExecutionEvent, AgentError> {
        if self.session.is_closed() {
            return Err(AgentError::Closed);
        }
        self.check_execution(execution)?;
        validate_observation_id(parent_id.as_str())?;
        validate_observation_id(update.id().as_str())?;
        if parent_id == *update.id() {
            return Err(AgentError::Protocol(
                "subagent tool cannot be its own parent".into(),
            ));
        }
        if self.session.tool(update.id()).is_some() {
            self.observe_tool(execution, update.clone())?;
        } else {
            self.observe_subagent_tool_reversible(execution, update.clone())?;
        }
        let event = self.event(
            execution,
            ExecutionUpdate::SubagentTool { parent_id, update },
        )?;
        Ok(match self.native_hooks {
            Some(allowed) => event.with_native_hooks(allowed),
            None => event,
        })
    }
    /// Bind an adapter-minted ask identity and question to this active execution.
    ///
    /// Returns an immutable admission from which the adapter derives events and
    /// audit records. The controller reserves `id` until successful execution
    /// settlement, including after answer/cancellation; the adapter owns open-ask
    /// limits and delivery ordering. This method publishes nothing.
    ///
    /// # Errors
    /// Returns Closed after session closure, InvalidInput for an inactive/different
    /// execution or an already admitted ID, and Protocol at
    /// [`Self::MAX_QUESTIONS_PER_EXECUTION`] or for invalid event payload size.
    /// Rejection leaves identity history and earlier admissions unchanged.
    pub fn ask_question(
        &mut self,
        execution: &ExecutionId,
        id: QuestionId,
        question: AgentQuestion,
    ) -> Result<AdmittedQuestion, AgentError> {
        if self.session.is_closed() {
            return Err(AgentError::Closed);
        }
        self.check_execution(execution)?;
        if self.admitted_question_ids.contains(&id) {
            return Err(AgentError::InvalidInput(
                "question ID was already admitted".into(),
            ));
        }
        if self.admitted_question_ids.len() >= Self::MAX_QUESTIONS_PER_EXECUTION {
            return Err(AgentError::Protocol(
                "execution question limit exceeded".into(),
            ));
        }
        let admitted = AdmittedQuestion::new(self.id().clone(), execution.clone(), id, question);
        admitted.event().validate_payload_size()?;
        self.admitted_question_ids.insert(admitted.id().clone());
        // Listed as one the agent waits on, under a key of its own, until
        // the adapter closes it or the execution ends.
        if let Some(listing) = self.session.question_listing() {
            listing.list(
                nessa_agent_domain::agent_execution::permissions::PendingQuestion::new(
                    admitted.execution_id().clone(),
                    admitted.id().clone(),
                    admitted.question().clone(),
                ),
            );
        }
        Ok(admitted)
    }
    /// The handle through which the adapter takes the questions it admitted
    /// out of the list once each ends. `None` when no execution is active.
    #[doc(hidden)]
    pub fn question_listing(
        &self,
    ) -> Option<nessa_agent_domain::agent_execution::permissions::QuestionListing> {
        self.session.question_listing()
    }
    /// The key the admitted question `id` is listed under, while it is: an
    /// answer naming another key is for a question that reused its ids, and
    /// the adapter holding the question refuses it as StalePermission.
    pub fn question_key(&self, id: &QuestionId) -> Option<String> {
        self.session.question_listing()?.key_of(id)
    }
    /// Stop listing the admitted question `id` as one the agent waits on:
    /// it was answered, withdrawn or ended. An adapter calls this as its
    /// question closes; the end of the execution takes out any left.
    pub fn close_question(&self, id: &QuestionId) {
        if let Some(listing) = self.session.question_listing() {
            listing.unlist(id);
        }
    }
    /// Capture a refusal for this controller's active execution before delivery
    /// or settlement. This records no audit, changes no lifecycle state and does
    /// not evaluate policy; the adapter supplies its already decided refusal.
    ///
    /// `execution` is the captured turn, `id` is the adapter-allocated decline
    /// identity, `decline` retains the tool/reason/outcome, and `rule` names the
    /// configured stopping rule. ID uniqueness remains the adapter's responsibility.
    ///
    /// # Errors
    /// Returns Closed for a closed session, InvalidInput for a foreign/inactive
    /// execution or a stopping outcome without its rule (or a continue outcome
    /// with one). The adapter owns decline ID allocation and audit ordering.
    /// Keep the returned record and use `with_delivery` for later write evidence,
    /// including after this execution finishes or another one begins.
    ///
    /// ```
    /// use nessa_agent_engine::agent_execution::executions::ExecutionController;
    /// use nessa_agent_engine::agent_execution::permissions::PermissionAnswerDelivery;
    /// use nessa_agent_domain::agent_execution::{
    ///     executions::ExecutionId, sessions::ExecutionSessionId,
    ///     permissions::{ReviewDecline, ReviewDeclineId, ReviewDeclineReason, RefusalOutcome},
    /// };
    /// let mut controller = ExecutionController::new(ExecutionSessionId::new("session")?);
    /// let turn = ExecutionId::new("turn")?;
    /// controller.begin_execution(turn.clone())?;
    /// let selected = controller.decline_review(
    ///     &turn, ReviewDeclineId::new("1")?,
    ///     ReviewDecline::new(Some("Bash"), ReviewDeclineReason::ToolNotReviewable,
    ///         RefusalOutcome::Continue), None,
    /// )?;
    /// let written = selected.with_delivery(PermissionAnswerDelivery::Written);
    /// assert_eq!(written.session_id(), controller.id());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn decline_review(
        &self,
        execution: &ExecutionId,
        id: ReviewDeclineId,
        decline: ReviewDecline,
        rule: Option<ApprovalRuleReference>,
    ) -> Result<ReviewDeclineRecord, AgentError> {
        if self.session.is_closed() {
            return Err(AgentError::Closed);
        }
        self.check_execution(execution)?;
        ReviewDeclineRecord::new(
            self.id().clone(),
            execution.clone(),
            id,
            decline,
            PermissionAnswerDelivery::Selected,
            rule,
        )
        .map_err(|error| AgentError::InvalidInput(error.to_string()))
    }
    /// Admits review `id` for the observed `tool`, retaining its exact `input` and
    /// offered `options` until resolution. Produces the correlated review event.
    /// Supply the captured `execution` ID; a stale or inactive target returns an error.
    /// Rejects stale/duplicate identity, missing execution, or retention limits
    /// before admitting the review. Performs no provider response or audit I/O.
    pub fn request_permission(
        &mut self,
        execution: &ExecutionId,
        id: PermissionId,
        tool: ToolCallUpdate,
        input: ToolReviewInput,
        options: PermissionOptions,
        deadline: Option<
            nessa_agent_domain::agent_execution::permissions::PermissionReviewDeadline,
        >,
    ) -> Result<ExecutionEvent, AgentError> {
        let (charged_bytes, review_bytes) =
            self.validate_review_retention(execution, &id, tool.id(), &input, &options)?;
        let tool_id = tool.id().clone();
        let request = PermissionRequest::new(
            id.clone(),
            execution.clone(),
            tool_id.clone(),
            options.clone(),
        );
        self.session
            .validate_permission_admission(&request)
            .map_err(domain_error)?;
        let tool = if self.session.tool(&tool_id).is_none() {
            if let Some(existing) = self.subagent_tools.get(&tool_id) {
                check_mcp_identity(Some(existing), &tool)?;
                existing
                    .clone()
                    .with_update(tool)
                    .as_update(tool_id.clone())
            } else {
                tool
            }
        } else {
            tool
        };
        self.observe_tool(execution, tool)?;
        let observation = self
            .session
            .tool(&tool_id)
            .expect("accepted observed tool")
            .observation()
            .clone();
        let request = request.with_content(ReviewContent::new(
            observation.title().clone(),
            input.name.clone(),
            input.arguments_json.clone(),
            deadline.clone(),
        ));
        self.session
            .request_permission(request)
            .map_err(domain_error)?;
        if let Some(promoted) = self.subagent_tools.remove(&tool_id) {
            self.retained_subagent_tool_bytes = self
                .retained_subagent_tool_bytes
                .saturating_sub(subagent_tool_bytes(execution, &tool_id, &promoted));
        }
        self.review_inputs
            .insert(id.clone(), (input.clone(), charged_bytes));
        self.retained_review_bytes = review_bytes;
        if let Some(deadline) = &deadline {
            self.published_deadlines
                .insert(id.clone(), deadline.clone());
        }
        self.event(
            execution,
            ExecutionUpdate::PermissionRequested {
                id,
                tool_id,
                observation,
                input,
                options,
                deadline,
            },
        )
    }

    /// What the session will know about `update`'s tool once it is applied:
    /// the observation already held for that tool, or none, with the update's
    /// fields over it. A permission frame may carry only the tool's id, the
    /// kind and paths having come in an earlier update, so a review is judged
    /// on this and not on the frame alone. Reads only; nothing is admitted.
    #[doc(hidden)]
    pub fn observation_after(&self, update: &ToolCallUpdate) -> ToolObservation {
        self.session
            .tool(update.id())
            .map(|tool| tool.observation().clone())
            .or_else(|| self.subagent_tools.get(update.id()).cloned())
            .unwrap_or_default()
            .with_update(update.clone())
    }

    /// The lasting observation that `id`'s own deadline settled it.
    ///
    /// Does not answer the review. The caller first settles it here, with an
    /// answer attributed to the deadline or a cancellation for
    /// `deadline_exceeded`, and then emits this so a surface that was not
    /// watching the audit still sees who decided. The effect and reason are
    /// the ones the review published, not the caller's. A review that was not
    /// settled by its deadline, or whose notice was already made, returns
    /// [`AgentError::StalePermission`]; a stale execution returns the same
    /// error as any other event. Only the ACP worker emits it: a permission id
    /// from that worker shares the decimal sequence with a review decline, so
    /// it is a valid notice id.
    #[doc(hidden)]
    pub fn deadline_answered(
        &mut self,
        execution: &ExecutionId,
        id: &PermissionId,
    ) -> Result<ExecutionEvent, AgentError> {
        self.check_execution(execution)?;
        let deadline = self
            .deadline_settled
            .remove(id)
            .ok_or(AgentError::StalePermission)?;
        self.event(
            execution,
            ExecutionUpdate::DeadlineAnswered {
                id: id.clone(),
                effect: deadline.effect(),
                reason: deadline.recorded_reason(),
            },
        )
    }

    /// Keep `id`'s published deadline as settlement evidence when `by_deadline`,
    /// and let it go otherwise. A review answered by anyone else has no notice.
    fn settle_published_deadline(&mut self, id: &PermissionId, by_deadline: bool) {
        if let Some(deadline) = self.published_deadlines.remove(id) {
            if by_deadline {
                self.deadline_settled.insert(id.clone(), deadline);
            }
        }
    }

    pub(crate) fn validate_review_retention(
        &self,
        execution: &ExecutionId,
        id: &PermissionId,
        tool: &ToolCallId,
        input: &ToolReviewInput,
        options: &PermissionOptions,
    ) -> Result<(usize, usize), AgentError> {
        self.check_execution(execution)?;
        validate_observation_id(id.as_str())?;
        if self.session.permission_count() >= MAX_EXECUTION_PERMISSIONS {
            return Err(AgentError::Protocol(
                "execution permission limit exceeded".into(),
            ));
        }
        let charged_bytes =
            Self::historical_review_cost(execution, id, tool, input, options)?.bytes();
        let review_bytes = self.retained_review_bytes.saturating_add(charged_bytes);
        Self::validate_review_totals(self.review_inputs.len().saturating_add(1), review_bytes)?;
        Ok((charged_bytes, review_bytes))
    }
    pub(crate) fn historical_review_cost(
        execution: &ExecutionId,
        id: &PermissionId,
        tool: &ToolCallId,
        input: &ToolReviewInput,
        options: &PermissionOptions,
    ) -> Result<HistoricalReviewCost, AgentError> {
        Self::validate_review_payload(execution, id, tool, input, options)
            .map(|bytes| HistoricalReviewCost { bytes })
    }
    pub(crate) fn validate_review_totals(count: usize, bytes: usize) -> Result<(), AgentError> {
        if count > MAX_OPEN_REVIEWS {
            return Err(AgentError::Protocol(
                "pending permission limit exceeded".into(),
            ));
        }
        Self::validate_review_bytes(bytes)
    }
    fn retain_historical_session_tool(
        &mut self,
        execution: &ExecutionId,
        update: ToolCallUpdate,
    ) -> Result<RetentionControllerUndo, AgentError> {
        let total = self.validate_tool_retention(execution, &update)?;
        let tool = self
            .session
            .observe_tool_reversible(execution, update)
            .map_err(domain_error)?;
        let tool_bytes = std::mem::replace(&mut self.retained_tool_bytes, total);
        Ok(RetentionControllerUndo {
            tool: Some(tool),
            subagent_tool: None,
            permission: None,
            tool_bytes,
        })
    }
    pub(crate) fn retain_historical_tool(
        &mut self,
        execution: &ExecutionId,
        update: ToolCallUpdate,
    ) -> Result<RetentionControllerUndo, AgentError> {
        if self.subagent_tools.contains_key(update.id()) {
            return Err(AgentError::Protocol(
                "subagent tool cannot become a top-level tool".into(),
            ));
        }
        self.retain_historical_session_tool(execution, update)
    }
    pub(crate) fn retain_historical_subagent_tool(
        &mut self,
        execution: &ExecutionId,
        parent_id: &ToolCallId,
        update: ToolCallUpdate,
    ) -> Result<RetentionControllerUndo, AgentError> {
        if self.session.is_closed() {
            return Err(AgentError::Closed);
        }
        self.check_execution(execution)?;
        validate_observation_id(parent_id.as_str())?;
        validate_observation_id(update.id().as_str())?;
        if parent_id == update.id() {
            return Err(AgentError::Protocol(
                "subagent tool cannot be its own parent".into(),
            ));
        }
        if self.session.tool(update.id()).is_some() {
            return self.retain_historical_session_tool(execution, update);
        }
        let subagent_tool = self.observe_subagent_tool_reversible(execution, update)?;
        Ok(RetentionControllerUndo {
            tool: None,
            subagent_tool: Some(subagent_tool),
            permission: None,
            tool_bytes: self.retained_tool_bytes,
        })
    }
    pub(crate) fn retain_historical_review(
        &mut self,
        execution: &ExecutionId,
        id: PermissionId,
        tool: ToolCallUpdate,
        input: &ToolReviewInput,
        options: &PermissionOptions,
    ) -> Result<(HistoricalReviewCost, RetentionControllerUndo), AgentError> {
        let (bytes, _) =
            self.validate_review_retention(execution, &id, tool.id(), input, options)?;
        let tool_id = tool.id().clone();
        let request = PermissionRequest::new(
            id.clone(),
            execution.clone(),
            tool_id.clone(),
            options.clone(),
        );
        self.session
            .validate_permission_admission(&request)
            .map_err(domain_error)?;
        let tool = if self.session.tool(&tool_id).is_none() {
            if let Some(existing) = self.subagent_tools.get(&tool_id) {
                check_mcp_identity(Some(existing), &tool)?;
                existing
                    .clone()
                    .with_update(tool)
                    .as_update(tool_id.clone())
            } else {
                tool
            }
        } else {
            tool
        };
        let mut undo = self.retain_historical_session_tool(execution, tool)?;
        if let Err(error) = self.session.request_permission(request) {
            self.restore_historical_retention(undo);
            return Err(domain_error(error));
        }
        // This is the same minimum-retention witness as the full snapshot
        // validator: possible immediate release, never persisted answer evidence.
        self.session
            .answer_permission(execution, &id, options.choices()[0].id())
            .map_err(domain_error)?;
        undo.permission = Some((execution.clone(), id));
        if let Some(previous) = self.subagent_tools.remove(&tool_id) {
            let old_bytes = self.retained_subagent_tool_bytes;
            self.retained_subagent_tool_bytes =
                old_bytes.saturating_sub(subagent_tool_bytes(execution, &tool_id, &previous));
            undo.subagent_tool = Some(SubagentToolUndo::Promoted {
                tool: tool_id,
                previous,
                bytes: old_bytes,
            });
        }
        Ok((HistoricalReviewCost { bytes }, undo))
    }
    pub(crate) fn restore_historical_retention(&mut self, undo: RetentionControllerUndo) {
        if let Some((execution, permission)) = undo.permission {
            self.session
                .restore_historical_permission_identity(&execution, &permission);
        }
        if let Some(tool) = undo.tool {
            self.session.restore_historical_tool(tool);
        }
        self.retained_tool_bytes = undo.tool_bytes;
        if let Some(subagent) = undo.subagent_tool {
            match subagent {
                SubagentToolUndo::Observed {
                    tool,
                    previous,
                    bytes,
                } => {
                    if let Some(previous) = previous {
                        if let Some(slot) = self.subagent_tools.get_mut(&tool) {
                            let current = std::mem::take(slot);
                            *slot = current.restored(previous);
                        }
                    } else {
                        self.subagent_tools.remove(&tool);
                    }
                    self.retained_subagent_tool_bytes = bytes;
                }
                SubagentToolUndo::Promoted {
                    tool,
                    previous,
                    bytes,
                } => {
                    self.subagent_tools.insert(tool, previous);
                    self.retained_subagent_tool_bytes = bytes;
                }
            }
        }
    }
    pub(crate) fn historical_retained_bytes(&self) -> usize {
        self.session
            .historical_retained_bytes()
            .saturating_add(self.authority.allocation_bytes())
            .saturating_add(self.retained_tool_bytes)
            .saturating_add(self.retained_subagent_tool_bytes)
            .saturating_add(self.subagent_tools.capacity().saturating_mul(
                std::mem::size_of::<(ToolCallId, ToolObservation)>() + std::mem::size_of::<usize>(),
            ))
            .saturating_add(self.review_inputs.capacity().saturating_mul(
                std::mem::size_of::<(PermissionId, (ToolReviewInput, usize))>()
                    + std::mem::size_of::<usize>(),
            ))
            .saturating_add(
                self.admitted_question_ids.capacity().saturating_mul(
                    std::mem::size_of::<QuestionId>() + std::mem::size_of::<usize>(),
                ),
            )
    }
    pub(crate) fn validate_review_payload(
        execution: &ExecutionId,
        id: &PermissionId,
        tool: &ToolCallId,
        input: &ToolReviewInput,
        options: &PermissionOptions,
    ) -> Result<usize, AgentError> {
        validate_observation_id(id.as_str())?;
        validate_observation_id(tool.as_str())?;
        let bytes = input_bytes(input)
            .saturating_add(options.payload_bytes())
            .saturating_add(review_identity_bytes(execution, id, tool));
        Self::validate_review_bytes(bytes)?;
        Ok(bytes)
    }
    fn validate_review_bytes(bytes: usize) -> Result<(), AgentError> {
        if bytes > MAX_RETAINED_BYTES {
            return Err(AgentError::Protocol(
                "permission review retention limit exceeded".into(),
            ));
        }
        Ok(())
    }
    pub(crate) fn validate_tool_payload(bytes: usize) -> Result<(), AgentError> {
        if bytes > MAX_RETAINED_BYTES {
            return Err(AgentError::Protocol("tool retention limit exceeded".into()));
        }
        Ok(())
    }
    /// Resolves `answer` once against its execution, review, and offered option.
    /// Returns StalePermission if it cannot match a pending review. A hook basis
    /// paired with anything other than the request-scoped deny option, with
    /// an actor other than [`ApprovalAttribution::hook`] for this review, or
    /// with an outcome other than continue, returns InvalidInput and leaves
    /// the review pending. The runner withdraws a review it refuses with
    /// end-turn or close-session, so no answer carries those outcomes. The resolution
    /// retains this controller’s session, original input and attribution; the adapter must audit selection
    /// before attempting delivery and audit that delivery independently of waiters.
    ///
    /// This is the caller's answer, so it cannot claim the deadline decided:
    /// that is InvalidInput, and the review stays pending. Only the worker that
    /// armed the deadline settles it, through `settle_deadline`.
    pub fn answer_permission(
        &mut self,
        answer: PermissionAnswer,
    ) -> Result<PermissionResolution, AgentError> {
        if matches!(answer.attribution.basis(), ApprovalBasis::Deadline(_)) {
            return Err(AgentError::InvalidInput(
                "only the review's own deadline can answer it as a deadline".into(),
            ));
        }
        if let ApprovalBasis::Hook(refusal) = answer.attribution.basis() {
            if answer.attribution != ApprovalAttribution::hook(&answer.id, refusal.clone())? {
                return Err(AgentError::InvalidInput(
                    "a hook refusal is attributed to the permission-review hook".into(),
                ));
            }
            if refusal.outcome() != &RefusalOutcome::Continue {
                return Err(AgentError::InvalidInput(
                    "a hook answer records only continue; a terminal refusal withdraws the review"
                        .into(),
                ));
            }
            let decision = self
                .session
                .pending_option_decision(&answer.execution_id, &answer.id, &answer.option_id)
                .map_err(|_| AgentError::StalePermission)?;
            if decision.effect() != PermissionEffect::Deny
                || decision.scope() != &PermissionScope::request()
            {
                return Err(AgentError::InvalidInput(
                    "a hook refusal selects the request-scoped deny option".into(),
                ));
            }
        }
        self.shown_under(&answer.execution_id, &answer.id, answer.key.as_deref())?;
        self.resolve(answer, false)
    }
    /// `Ok` when no key is named, or `key` is the one pending review `id` was
    /// opened under; StalePermission otherwise, as for a review that reused
    /// these ids. Checked under this controller's own borrow, so nothing can
    /// change the review between this and resolving it.
    #[doc(hidden)]
    pub fn shown_under(
        &self,
        execution: &ExecutionId,
        id: &PermissionId,
        key: Option<&str>,
    ) -> Result<(), AgentError> {
        match key {
            Some(key) if self.session.pending_review_key(execution, id).as_deref() != Some(key) => {
                Err(AgentError::StalePermission)
            }
            _ => Ok(()),
        }
    }
    /// The deadline the worker armed for review `id` selects `option`.
    ///
    /// `deadline` must be the one this review published, and its outcome the
    /// option's; anything else is InvalidInput and consumes nothing, so the
    /// review stays pending. Returns StalePermission when no pending review
    /// matches.
    #[doc(hidden)]
    pub fn settle_deadline(
        &mut self,
        execution: &ExecutionId,
        id: &PermissionId,
        option: &PermissionOptionId,
        deadline: PermissionReviewDeadline,
    ) -> Result<PermissionResolution, AgentError> {
        let decision = self
            .session
            .pending_option_decision(execution, id, option)
            .map_err(|_| AgentError::StalePermission)?;
        let published = self
            .published_deadlines
            .get(id)
            .is_some_and(|published| published.decides_as(&deadline));
        if !published || decision.effect() != deadline.effect() {
            return Err(AgentError::InvalidInput(
                "a deadline settlement must be the deadline this review published, \
                 selecting an option with its outcome"
                    .into(),
            ));
        }
        let answer = PermissionAnswer {
            key: None,
            attribution: ApprovalAttribution::deadline(id, deadline)?,
            execution_id: execution.clone(),
            id: id.clone(),
            option_id: option.clone(),
        };
        self.resolve(answer, true)
    }
    /// [`Self::settle_deadline`] for another crate's tests, which have no
    /// worker to arm a deadline. Production builds do not have it.
    #[cfg(feature = "test-support")]
    pub fn settle_deadline_for_test(
        &mut self,
        execution: &ExecutionId,
        id: &PermissionId,
        option: &PermissionOptionId,
        deadline: PermissionReviewDeadline,
    ) -> Result<PermissionResolution, AgentError> {
        self.settle_deadline(execution, id, option, deadline)
    }
    fn resolve(
        &mut self,
        answer: PermissionAnswer,
        by_deadline: bool,
    ) -> Result<PermissionResolution, AgentError> {
        let request = self
            .session
            .answer_permission(&answer.execution_id, &answer.id, &answer.option_id)
            .map_err(|_| AgentError::StalePermission)?;
        let (input, charged_bytes) = self
            .review_inputs
            .remove(&answer.id)
            .expect("controller retains the accepted review input");
        self.retained_review_bytes -= charged_bytes;
        self.settle_published_deadline(&answer.id, by_deadline);
        PermissionResolution::new(self.id().clone(), request, input, answer.attribution)
    }
    // Only the snapshot retention validator uses this on a disposable controller.
    // Answers are absent from observations: release the hypothetical pending
    // payload without manufacturing attribution or durable resolution evidence.
    /// Resolves explicit cancellation `input`, retaining its actor and exact reason.
    /// Returns InvalidInput for a non-Custom caller cause, or Closed/StalePermission
    /// when the live review cannot be matched. Rejection leaves pending state intact.
    /// The caller must deliver returned evidence to the mandatory audit port.
    pub fn cancel_review(
        &mut self,
        input: PermissionCancellationRequest,
    ) -> Result<PermissionCancellation, AgentError> {
        if !matches!(
            input.reason.view(),
            PermissionCancellationReasonView::Custom(_)
        ) {
            return Err(AgentError::InvalidInput(
                "explicit permission cancellation requires a custom caller reason".into(),
            ));
        }
        if self.session.is_closed() {
            return Err(AgentError::Closed);
        }
        if self.session.active_execution() != Some(&input.execution_id) {
            return Err(AgentError::StalePermission);
        }
        self.shown_under(&input.execution_id, &input.id, input.key.as_deref())?;
        self.cancel_permission(
            &input.execution_id,
            &input.id,
            input.reason,
            CancellationOrigin::Client(input.actor),
        )?
        .ok_or(AgentError::StalePermission)
    }
    /// Cancels pending review `id` in the active execution for `reason` and `origin`.
    /// Supply the captured `execution` ID; a stale or inactive target returns an error.
    /// Returns InvalidInput for a contradictory cause/origin without changing state.
    /// Returns None if the live review is absent; the returned evidence includes
    /// the original review input. The adapter owns audit and provider effects.
    #[must_use = "record cancellation evidence before discarding it"]
    pub fn cancel_permission(
        &mut self,
        execution: &ExecutionId,
        id: &PermissionId,
        reason: PermissionCancellationReason,
        origin: CancellationOrigin,
    ) -> Result<Option<PermissionCancellation>, AgentError> {
        not_a_deadline(&origin)?;
        self.cancel_one(execution, id, reason, origin, false)
    }
    /// The deadline the worker armed for review `id` cancels it, because the
    /// agent offered no refusal to select.
    ///
    /// `deadline` must be the one this review published; anything else is
    /// InvalidInput and changes nothing. Returns None if the review is absent.
    #[must_use = "record cancellation evidence before discarding it"]
    #[doc(hidden)]
    pub fn cancel_deadline(
        &mut self,
        execution: &ExecutionId,
        id: &PermissionId,
        deadline: PermissionReviewDeadline,
    ) -> Result<Option<PermissionCancellation>, AgentError> {
        if !self
            .published_deadlines
            .get(id)
            .is_some_and(|published| published.decides_as(&deadline))
        {
            return Err(AgentError::InvalidInput(
                "a deadline cancellation must be the deadline this review published".into(),
            ));
        }
        self.cancel_one(
            execution,
            id,
            PermissionCancellationReason::deadline_exceeded(),
            CancellationOrigin::Deadline(deadline),
            true,
        )
    }
    /// [`Self::cancel_deadline`] for another crate's tests, which have no
    /// worker to arm a deadline. Production builds do not have it.
    #[cfg(feature = "test-support")]
    pub fn cancel_deadline_for_test(
        &mut self,
        execution: &ExecutionId,
        id: &PermissionId,
        deadline: PermissionReviewDeadline,
    ) -> Result<Option<PermissionCancellation>, AgentError> {
        self.cancel_deadline(execution, id, deadline)
    }
    fn cancel_one(
        &mut self,
        execution: &ExecutionId,
        id: &PermissionId,
        reason: PermissionCancellationReason,
        origin: CancellationOrigin,
        by_deadline: bool,
    ) -> Result<Option<PermissionCancellation>, AgentError> {
        origin.validate_reason(&reason)?;
        validate_hook_withdrawal(id, &reason, &origin)?;
        let request = self
            .session
            .cancel_permission(execution, id, reason)
            .map_err(domain_error)?;
        Ok(request.map(|request| {
            // A cancellation that is this review's own deadline settles it.
            self.settle_published_deadline(id, by_deadline);
            self.cancellation(request, origin)
        }))
    }
    fn cancellation(
        &mut self,
        request: PermissionRequest,
        origin: CancellationOrigin,
    ) -> PermissionCancellation {
        let (input, charged_bytes) = self
            .review_inputs
            .remove(request.id())
            .expect("accepted review input");
        self.retained_review_bytes -= charged_bytes;
        self.settle_published_deadline(request.id(), false);
        PermissionCancellation::new(self.id().clone(), request, input, origin)
    }
    /// Cancels pending reviews in `execution` with the lifecycle `reason` and `origin`.
    /// A contradictory cause/origin returns InvalidInput. A different or inactive
    /// execution also returns an error. Rejection leaves retained state unchanged.
    /// Retains resolved identities until execution settlement to prevent replay.
    /// Returns all mandatory evidence; this performs no audit or provider I/O.
    #[must_use = "record every cancellation, including lifecycle cleanup"]
    pub fn cancel_permissions(
        &mut self,
        execution: &ExecutionId,
        reason: PermissionCancellationReason,
        origin: CancellationOrigin,
    ) -> Result<Vec<PermissionCancellation>, AgentError> {
        not_a_deadline(&origin)?;
        origin.validate_reason(&reason)?;
        Ok(self
            .session
            .cancel_permissions(execution, reason)
            .map_err(domain_error)?
            .into_iter()
            .map(|request| self.cancellation(request, origin.clone()))
            .collect())
    }
    /// Closes this live aggregate and returns mandatory lifecycle audit evidence.
    /// `reason` identifies the lifecycle cause; `origin` retains verified caller
    /// attribution or the automatic initiator. The first close returns a session
    /// record even when idle, followed by every pending permission cancellation.
    /// Execution-owned callbacks use `close_execution` with their captured ID;
    /// this session-wide method rejects `ExecutionFailed`.
    /// Repeated close returns no records. Invalid cause/origin pairs return InvalidInput
    /// without changing state. This performs no provider/process I/O.
    #[must_use = "record every closure and cancellation before reporting shutdown"]
    pub fn close(
        &mut self,
        reason: PermissionCancellationReason,
        origin: CancellationOrigin,
    ) -> Result<Vec<ExecutionAuditRecord>, AgentError> {
        self.close_target(None, reason, origin)
    }

    /// Close only the attachment still running the captured `execution`.
    /// `reason` describes why that execution requires closure; `origin` retains
    /// caller attribution or its automatic initiator. A stale target or invalid
    /// cause returns an error before mutation. Retain all returned audit records.
    #[must_use = "record every closure and cancellation before reporting shutdown"]
    pub fn close_execution(
        &mut self,
        execution: &ExecutionId,
        reason: PermissionCancellationReason,
        origin: CancellationOrigin,
    ) -> Result<Vec<ExecutionAuditRecord>, AgentError> {
        self.close_target(Some(execution), reason, origin)
    }

    fn close_target(
        &mut self,
        execution: Option<&ExecutionId>,
        reason: PermissionCancellationReason,
        origin: CancellationOrigin,
    ) -> Result<Vec<ExecutionAuditRecord>, AgentError> {
        not_a_deadline(&origin)?;
        origin.validate_reason(&reason)?;
        let result = match execution {
            Some(execution) => self.session.close_execution(execution, reason),
            None => self.session.close(reason),
        };
        let (closure, permissions) = result.map_err(domain_error)?.into_parts();
        let mut records = Vec::new();
        if let Some(closure) = closure {
            records.push(ExecutionAuditRecord::SessionClosed(
                SessionClosureRecord::new(closure, origin.clone())?,
            ));
        }
        records.extend(permissions.into_iter().map(|request| {
            ExecutionAuditRecord::Cancelled(self.cancellation(request, origin.clone()))
        }));
        self.subagent_tools.clear();
        self.retained_subagent_tool_bytes = 0;
        Ok(records)
    }
    /// Settles the matching `execution`, releasing retained tools, review identities,
    /// and admitted question identities. Returned question evidence remains valid.
    /// The terminal `result` is retained even without reviews. Any remaining permission
    /// is cancelled with its failure cause or ExecutionFinished and a runtime origin;
    /// every returned record must be audited. A stale or idle target returns an error
    /// before mutation. Supply the ID captured when the provider invocation began.
    /// This changes local state only; the adapter establishes external settlement.
    pub fn finish_execution(
        &mut self,
        execution: &ExecutionId,
        result: Result<ExecutionOutcome, PermissionCancellationReason>,
    ) -> Result<Vec<ExecutionAuditRecord>, AgentError> {
        let (finished, cancelled) = self
            .session
            .finish_execution(execution, result)
            .map_err(domain_error)?;
        let mut records = vec![ExecutionAuditRecord::Finished(finished)];
        records.extend(cancelled.into_iter().map(|request| {
            ExecutionAuditRecord::Cancelled(self.cancellation(request, CancellationOrigin::Runtime))
        }));
        self.retained_tool_bytes = 0;
        self.retained_subagent_tool_bytes = 0;
        self.admitted_question_ids.clear();
        self.subagent_tools.clear();
        // A notice is about the execution that is ending; none can follow it.
        self.deadline_settled.clear();
        Ok(records)
    }
    fn check_execution(&self, execution: &ExecutionId) -> Result<(), AgentError> {
        if self.session.active_execution() != Some(execution) {
            return Err(AgentError::InvalidInput(
                "event targets a different or inactive execution".into(),
            ));
        }
        Ok(())
    }
    pub(crate) fn validate_tool_retention(
        &self,
        execution: &ExecutionId,
        update: &ToolCallUpdate,
    ) -> Result<usize, AgentError> {
        validate_observation_id(update.id().as_str())?;
        self.check_execution(execution)?;
        let previous = self.session.tool(update.id());
        if previous.is_none() && self.session.tool_count() >= MAX_TOOLS {
            return Err(AgentError::Protocol("tool count limit exceeded".into()));
        }
        let old_bytes = self.session.tool_payload_bytes(update.id());
        let new_bytes = self
            .session
            .tool_payload_bytes_after(execution, update)
            .map_err(domain_error)?;
        let total = self
            .retained_tool_bytes
            .saturating_sub(old_bytes)
            .saturating_add(new_bytes);
        Self::validate_tool_payload(total)?;
        Ok(total)
    }
    fn validate_subagent_tool_retention(
        &self,
        execution: &ExecutionId,
        update: &ToolCallUpdate,
    ) -> Result<usize, AgentError> {
        validate_observation_id(update.id().as_str())?;
        self.check_execution(execution)?;
        let existing = self.subagent_tools.get(update.id());
        if existing.is_none() && self.subagent_tools.len() >= MAX_TOOLS {
            return Err(AgentError::Protocol("tool count limit exceeded".into()));
        }
        check_mcp_identity(existing, update)?;
        let old_bytes = existing.map_or(0, |obs| subagent_tool_bytes(execution, update.id(), obs));
        let new_bytes = subagent_tool_bytes_after(execution, existing, update);
        let total = self
            .retained_subagent_tool_bytes
            .saturating_sub(old_bytes)
            .saturating_add(new_bytes);
        Self::validate_tool_payload(total)?;
        Ok(total)
    }
    fn observe_subagent_tool_reversible(
        &mut self,
        execution: &ExecutionId,
        update: ToolCallUpdate,
    ) -> Result<SubagentToolUndo, AgentError> {
        let total = self.validate_subagent_tool_retention(execution, &update)?;
        let id = update.id().clone();
        let previous = if let Some(slot) = self.subagent_tools.get_mut(&id) {
            let (next, undo) = std::mem::take(slot).with_reversible_update(update);
            *slot = next;
            Some(undo)
        } else {
            self.subagent_tools
                .insert(id.clone(), ToolObservation::default().with_update(update));
            None
        };
        let bytes = std::mem::replace(&mut self.retained_subagent_tool_bytes, total);
        Ok(SubagentToolUndo::Observed {
            tool: id,
            previous,
            bytes,
        })
    }
    fn observe_tool(
        &mut self,
        execution: &ExecutionId,
        update: ToolCallUpdate,
    ) -> Result<(), AgentError> {
        let total = self.validate_tool_retention(execution, &update)?;
        self.session
            .observe_tool(execution, update)
            .map_err(domain_error)?;
        self.retained_tool_bytes = total;
        Ok(())
    }
}
fn subagent_tool_bytes(
    execution: &ExecutionId,
    id: &ToolCallId,
    observation: &ToolObservation,
) -> usize {
    execution
        .as_str()
        .len()
        .saturating_add(id.as_str().len())
        .saturating_add(observation.payload_bytes())
}
fn subagent_tool_bytes_after(
    execution: &ExecutionId,
    existing: Option<&ToolObservation>,
    update: &ToolCallUpdate,
) -> usize {
    match existing {
        Some(observation) => execution
            .as_str()
            .len()
            .saturating_add(update.id().as_str().len())
            .saturating_add(observation.payload_bytes_after(update)),
        None => ToolCall::initial_payload_bytes(execution, update),
    }
}
fn check_mcp_identity(
    existing: Option<&ToolObservation>,
    update: &ToolCallUpdate,
) -> Result<(), AgentError> {
    if let (Some(observed), Some(named)) = (
        existing.and_then(ToolObservation::mcp_tool),
        update.mcp_tool(),
    ) {
        if observed != named {
            return Err(domain_error(ExecutionError::DifferentMcpTool));
        }
    }
    Ok(())
}
// A pending request owns execution/permission/tool IDs. Both the aggregate's
// pending map and this controller's input map retain a separate permission key.
// The seen-ID history is retained after resolution and bounded separately.
fn review_identity_bytes(
    execution: &ExecutionId,
    permission: &PermissionId,
    tool: &ToolCallId,
) -> usize {
    execution
        .as_str()
        .len()
        .saturating_add(permission.as_str().len().saturating_mul(3))
        .saturating_add(tool.as_str().len())
}
fn input_bytes(input: &ToolReviewInput) -> usize {
    input
        .name
        .capacity()
        .saturating_add(input.arguments_json.capacity())
}
fn domain_error(error: ExecutionError) -> AgentError {
    match error {
        ExecutionError::SessionBusy => AgentError::Busy,
        ExecutionError::SessionClosed => AgentError::Closed,
        error @ (ExecutionError::InvalidExecutionFailureReason
        | ExecutionError::InvalidPermissionCancellationReason
        | ExecutionError::InvalidSessionClosureReason
        | ExecutionError::ReservedCancellationCode
        | ExecutionError::DuplicateExecution) => AgentError::InvalidInput(error.to_string()),
        error => AgentError::Protocol(error.to_string()),
    }
}

/// Only the worker that armed a review's deadline cancels as it, one review at
/// a time, through [`ExecutionController::cancel_deadline`].
fn not_a_deadline(origin: &CancellationOrigin) -> Result<(), AgentError> {
    if matches!(origin, CancellationOrigin::Deadline(_)) {
        return Err(AgentError::InvalidInput(
            "only the review's own deadline can cancel it as a deadline".into(),
        ));
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent_execution::permissions::{ActionContext, ApprovalAttribution, ApprovalBasis};

    use nessa_agent_domain::agent_execution::permissions::CustomPermissionCancellationReason;

    #[test]
    fn a_launched_controller_stamps_tool_events_and_nothing_else() {
        use nessa_agent_domain::agent_execution::tools::{ToolCallId, ToolCallUpdate};
        let execution = ExecutionId::new("turn").unwrap();
        let tool =
            || ToolCallUpdate::new(ToolCallId::new("t").unwrap(), None, None, None, None, None);
        for (launched, stamp) in [
            (Some(true), Some(true)),
            (Some(false), Some(false)),
            (None, None),
        ] {
            let mut controller =
                ExecutionController::new(ExecutionSessionId::new("session").unwrap())
                    .launched_with(launched);
            controller.begin_execution(execution.clone()).unwrap();
            assert_eq!(
                controller
                    .tool_event(&execution, tool())
                    .unwrap()
                    .native_hooks(),
                stamp
            );
            let message = controller
                .message_event(&execution, MessageChunk::text("hi"))
                .unwrap();
            assert_eq!(message.native_hooks(), None);
        }
    }

    #[test]
    fn cause_origin_validation_preserves_pending_state_and_retained_budgets() {
        let reasons = [
            (
                PermissionCancellationReason::provider_withdrawal(),
                [false, true, false],
            ),
            (
                PermissionCancellationReason::session_closed(),
                [true, false, true],
            ),
            (
                PermissionCancellationReason::session_failed(),
                [false, false, true],
            ),
            (
                PermissionCancellationReason::execution_finished(),
                [false, false, true],
            ),
            (
                PermissionCancellationReason::execution_failed(),
                [false, false, true],
            ),
            (
                PermissionCancellationReason::deadline_exceeded(),
                [false, false, true],
            ),
            (
                PermissionCancellationReason::event_consumer_dropped(),
                [false, false, true],
            ),
            (
                PermissionCancellationReason::session_handles_dropped(),
                [false, false, true],
            ),
            (
                PermissionCancellationReason::custom(
                    CustomPermissionCancellationReason::new("guard", "guard withdrew review")
                        .unwrap(),
                ),
                [true, false, false],
            ),
        ];
        let origins = [
            CancellationOrigin::Client(ActionContext::new("guard", "host", "withdraw").unwrap()),
            CancellationOrigin::Provider,
            CancellationOrigin::Runtime,
        ];
        for (reason, allowed) in reasons {
            for (origin, allowed) in origins.iter().zip(allowed) {
                for operation in 0..3 {
                    let mut controller = controller();
                    request(&mut controller, "permission", "original").unwrap();
                    let bytes = controller.retained_review_bytes;
                    let result = match operation {
                        0 => controller
                            .cancel_permission(
                                &ExecutionId::new("execution").unwrap(),
                                &PermissionId::new("permission").unwrap(),
                                reason.clone(),
                                origin.clone(),
                            )
                            .map(|record| assert!(record.is_some())),
                        1 => controller
                            .cancel_permissions(
                                &ExecutionId::new("execution").unwrap(),
                                reason.clone(),
                                origin.clone(),
                            )
                            .map(|records| assert_eq!(records.len(), 1)),
                        _ => controller
                            .close_execution(
                                &ExecutionId::new("execution").unwrap(),
                                reason.clone(),
                                origin.clone(),
                            )
                            .map(|records| assert_eq!(records.len(), 2)),
                    };
                    let closure_cause = !matches!(
                        reason.view(),
                        PermissionCancellationReasonView::ProviderWithdrawal
                            | PermissionCancellationReasonView::ExecutionFinished
                            | PermissionCancellationReasonView::Custom(_)
                    );
                    let terminal_cancellation = matches!(
                        reason.view(),
                        PermissionCancellationReasonView::ExecutionFinished
                            | PermissionCancellationReasonView::ExecutionFailed
                            | PermissionCancellationReasonView::SessionFailed
                            | PermissionCancellationReasonView::SessionClosed
                            | PermissionCancellationReasonView::EventConsumerDropped
                            | PermissionCancellationReasonView::SessionHandlesDropped
                    );
                    let valid_lifecycle = if operation == 2 {
                        closure_cause
                    } else {
                        !terminal_cancellation
                    };
                    if allowed && valid_lifecycle {
                        assert!(result.is_ok(), "{reason:?} {origin:?}");
                        assert_eq!(controller.retained_review_bytes, 0);
                    } else {
                        assert!(matches!(result, Err(AgentError::InvalidInput(_))));
                        assert!(!controller.session.is_closed());
                        assert_eq!(controller.retained_review_bytes, bytes);
                        let resolution =
                            controller.answer_permission(answer("permission")).unwrap();
                        assert_eq!(resolution.input(), &input());
                    }
                }
                let request = PermissionRequest::new(
                    PermissionId::new("permission").unwrap(),
                    ExecutionId::new("execution").unwrap(),
                    ToolCallId::new("tool").unwrap(),
                    options("Allow".into()),
                );
                let request = request.into_cancelled(reason.clone()).unwrap();
                assert_eq!(
                    PermissionCancellation::from_record(
                        ExecutionSessionId::new("session").unwrap(),
                        request,
                        input(),
                        origin.clone()
                    )
                    .is_ok(),
                    allowed
                );
                let mut controller = controller();
                if let Ok(result) = controller
                    .session
                    .close_execution(&ExecutionId::new("execution").unwrap(), reason.clone())
                {
                    let (closure, _) = result.into_parts();
                    assert_eq!(
                        SessionClosureRecord::new(closure.unwrap(), origin.clone()).is_ok(),
                        allowed
                    );
                }
            }
        }
    }

    fn controller() -> ExecutionController {
        let mut controller = ExecutionController::new(ExecutionSessionId::new("session").unwrap());
        controller
            .begin_execution(ExecutionId::new("execution").unwrap())
            .unwrap();
        controller
    }
    fn tool(title: Option<String>) -> ToolCallUpdate {
        ToolCallUpdate::new(
            ToolCallId::new("tool").unwrap(),
            title,
            None,
            None,
            None,
            None,
        )
    }
    fn options(label: String) -> PermissionOptions {
        PermissionOptions::new(
            vec![PermissionOption::new(
                PermissionOptionId::new("allow").unwrap(),
                label,
                PermissionDecision::new(PermissionEffect::Allow, PermissionScope::request()),
            )
            .unwrap()],
            &PermissionOfferPolicy::once_only(),
        )
        .unwrap()
    }
    fn input() -> ToolReviewInput {
        ToolReviewInput {
            name: "Write".into(),
            arguments_json: "reviewed input".into(),
        }
    }
    fn request(
        controller: &mut ExecutionController,
        id: &str,
        title: &str,
    ) -> Result<ExecutionEvent, AgentError> {
        let execution = controller.active_execution_id().unwrap().clone();
        controller.request_permission(
            &execution,
            PermissionId::new(id).unwrap(),
            tool(Some(title.into())),
            input(),
            options("Allow".into()),
            None,
        )
    }
    fn answer(id: &str) -> PermissionAnswer {
        PermissionAnswer {
            key: None,
            execution_id: ExecutionId::new("execution").unwrap(),
            id: PermissionId::new(id).unwrap(),
            option_id: PermissionOptionId::new("allow").unwrap(),
            attribution: ApprovalAttribution::new(
                ActionContext::new("actor", "surface", "answer").unwrap(),
                ApprovalBasis::Explicit,
            ),
        }
    }
    #[test]
    fn a_deadline_notice_is_made_once_and_only_for_a_review_its_deadline_settled() {
        use nessa_agent_domain::agent_execution::permissions::{
            PermissionToolClass, STANDARD_ALLOW_REASON, STANDARD_DENY_REASON,
        };
        use std::time::Duration;
        let execution = ExecutionId::new("execution").unwrap();
        let permission = PermissionId::new("permission").unwrap();
        let deadline = |effect, reason| {
            PermissionReviewDeadline::new(
                PermissionToolClass::Other,
                Duration::from_secs(30),
                effect,
                reason,
            )
            .unwrap()
        };
        let allow = deadline(PermissionEffect::Allow, STANDARD_ALLOW_REASON);
        let deny = deadline(PermissionEffect::Deny, STANDARD_DENY_REASON);
        let pending = |published: Option<PermissionReviewDeadline>| {
            let mut controller = controller();
            controller
                .request_permission(
                    &execution,
                    permission.clone(),
                    tool(None),
                    input(),
                    options("Allow".into()),
                    published.map(|deadline| deadline.promise(1_000).unwrap()),
                )
                .unwrap();
            controller
        };
        let allow_option = PermissionOptionId::new("allow").unwrap();
        let settle = |controller: &mut ExecutionController, deadline| {
            controller.settle_deadline(&execution, &permission, &allow_option, deadline)
        };
        let stale = |controller: &mut ExecutionController| {
            matches!(
                controller.deadline_answered(&execution, &permission),
                Err(AgentError::StalePermission)
            )
        };

        let mut unsettled = pending(Some(allow.clone()));
        assert!(stale(&mut unsettled), "a pending review has no notice");

        let mut answered = pending(Some(allow.clone()));
        settle(&mut answered, allow.clone()).unwrap();
        let event = answered.deadline_answered(&execution, &permission).unwrap();
        assert_eq!(
            event.update(),
            &ExecutionUpdate::DeadlineAnswered {
                id: permission.clone(),
                effect: PermissionEffect::Allow,
                reason: allow.recorded_reason(),
            },
            "the notice repeats the published deadline"
        );
        assert!(stale(&mut answered), "the notice is made once");

        let mut explicit = pending(Some(allow.clone()));
        explicit.answer_permission(answer("permission")).unwrap();
        assert!(
            stale(&mut explicit),
            "a person's answer has no deadline notice"
        );

        // A caller's answer cannot claim the deadline decided, even the
        // published one; a settlement that is not the published deadline, or
        // whose outcome is not the selected option's, is refused too. Neither
        // consumes anything: the review stays pending and has no notice.
        let mut claimed = pending(Some(allow.clone()));
        assert!(matches!(
            claimed.answer_permission(PermissionAnswer {
                key: None,
                attribution: ApprovalAttribution::deadline(&permission, allow.clone()).unwrap(),
                ..answer("permission")
            }),
            Err(AgentError::InvalidInput(_))
        ));
        assert!(claimed.answer_permission(answer("permission")).is_ok());
        assert!(stale(&mut claimed), "a refused claim makes no notice");
        let refused = |published: Option<PermissionReviewDeadline>, claimed| {
            let mut controller = pending(published);
            let refused = matches!(
                settle(&mut controller, claimed),
                Err(AgentError::InvalidInput(_))
            );
            let still_pending = controller.answer_permission(answer("permission")).is_ok();
            refused && still_pending && stale(&mut controller)
        };
        assert!(
            refused(
                Some(allow.clone()),
                deadline(PermissionEffect::Allow, "a different sentence")
            ),
            "another reason is not the published deadline"
        );
        assert!(
            refused(
                Some(allow.clone()),
                PermissionReviewDeadline::new(
                    PermissionToolClass::ReadOnly,
                    Duration::from_secs(8),
                    PermissionEffect::Allow,
                    STANDARD_ALLOW_REASON,
                )
                .unwrap()
            ),
            "another class and wait is not the published deadline"
        );
        assert!(
            refused(Some(deny.clone()), deny.clone()),
            "a deny deadline cannot select the allow option"
        );
        assert!(
            refused(None, allow.clone()),
            "a review that published no deadline cannot be answered by one"
        );

        let mut timed_out = pending(Some(deny.clone()));
        let _ = timed_out
            .cancel_permission(
                &execution,
                &permission,
                PermissionCancellationReason::deadline_exceeded(),
                CancellationOrigin::Runtime,
            )
            .unwrap()
            .unwrap();
        assert!(
            stale(&mut timed_out),
            "an execution timeout is not the review's deadline"
        );
        // A caller cannot cancel as the deadline, even with its reason and
        // the published deadline; the review stays pending.
        let mut claimed = pending(Some(deny.clone()));
        assert!(matches!(
            claimed.cancel_permission(
                &execution,
                &permission,
                PermissionCancellationReason::deadline_exceeded(),
                CancellationOrigin::Deadline(deny.clone()),
            ),
            Err(AgentError::InvalidInput(_))
        ));
        assert!(matches!(
            claimed.cancel_permissions(
                &execution,
                PermissionCancellationReason::deadline_exceeded(),
                CancellationOrigin::Deadline(deny.clone()),
            ),
            Err(AgentError::InvalidInput(_))
        ));
        assert!(matches!(
            claimed.close(
                PermissionCancellationReason::session_closed(),
                CancellationOrigin::Deadline(deny.clone()),
            ),
            Err(AgentError::InvalidInput(_))
        ));
        assert!(matches!(
            claimed.cancel_deadline(&execution, &permission, allow.clone()),
            Err(AgentError::InvalidInput(_))
        ));
        assert!(claimed.answer_permission(answer("permission")).is_ok());
        assert!(
            stale(&mut claimed),
            "a refused deadline cancel makes no notice"
        );

        let mut cancelled = pending(Some(deny.clone()));
        let record = cancelled
            .cancel_deadline(&execution, &permission, deny.clone())
            .unwrap()
            .unwrap();
        assert_eq!(record.origin(), &CancellationOrigin::Deadline(deny.clone()));
        let event = cancelled
            .deadline_answered(&execution, &permission)
            .unwrap();
        assert_eq!(
            event.update(),
            &ExecutionUpdate::DeadlineAnswered {
                id: permission.clone(),
                effect: PermissionEffect::Deny,
                reason: deny.recorded_reason(),
            }
        );

        let mut withdrawn = pending(Some(deny.clone()));
        let _ = withdrawn
            .cancel_permission(
                &execution,
                &permission,
                PermissionCancellationReason::provider_withdrawal(),
                CancellationOrigin::Provider,
            )
            .unwrap()
            .unwrap();
        assert!(
            stale(&mut withdrawn),
            "a review cancelled for another reason was not settled by its deadline"
        );

        let mut finished = pending(Some(deny));
        let _ = finished
            .cancel_permission(
                &execution,
                &permission,
                PermissionCancellationReason::deadline_exceeded(),
                CancellationOrigin::Runtime,
            )
            .unwrap();
        let _ = finished
            .finish_execution(&execution, Ok(ExecutionOutcome::Completed))
            .unwrap();
        assert!(finished.deadline_settled.is_empty() && finished.published_deadlines.is_empty());
    }

    #[test]
    fn a_hook_answer_with_a_terminal_outcome_is_rejected_and_stays_pending() {
        use crate::agent_execution::permissions::HookRefusal;
        let mut controller = controller();
        let execution = controller.active_execution_id().unwrap().clone();
        let deny = PermissionOptions::new(
            vec![PermissionOption::new(
                PermissionOptionId::new("deny").unwrap(),
                String::from("Deny"),
                PermissionDecision::new(PermissionEffect::Deny, PermissionScope::request()),
            )
            .unwrap()],
            &PermissionOfferPolicy::once_only(),
        )
        .unwrap();
        let id = PermissionId::new("permission").unwrap();
        controller
            .request_permission(&execution, id.clone(), tool(None), input(), deny, None)
            .unwrap();
        let hook_answer = |outcome| PermissionAnswer {
            key: None,
            execution_id: execution.clone(),
            id: id.clone(),
            option_id: PermissionOptionId::new("deny").unwrap(),
            attribution: ApprovalAttribution::hook(
                &id,
                HookRefusal::applied(Some(0), "no", outcome),
            )
            .unwrap(),
        };
        for terminal in [RefusalOutcome::EndTurn, RefusalOutcome::CloseSession] {
            assert!(matches!(
                controller.answer_permission(hook_answer(terminal)),
                Err(AgentError::InvalidInput(_))
            ));
        }
        controller
            .answer_permission(hook_answer(RefusalOutcome::Continue))
            .expect("a continue is still an answer");
    }
    #[test]
    fn permission_authority_is_scoped_and_weak() {
        let mut controller = controller();
        let source = controller.permission_authority_source();
        let first = source.read().unwrap().unwrap();
        let permission = PermissionId::new("permission").unwrap();
        assert_eq!(first.session_id(), controller.id());
        assert_eq!(
            first.execution_id(),
            controller.active_execution_id().unwrap()
        );
        assert!(!first.pending(&permission).unwrap());
        request(&mut controller, "permission", "original").unwrap();
        assert!(first.pending(&permission).unwrap());
        controller.answer_permission(answer("permission")).unwrap();
        assert!(!first.pending(&permission).unwrap());
        controller
            .finish_execution(
                &ExecutionId::new("execution").unwrap(),
                Ok(ExecutionOutcome::Completed),
            )
            .unwrap();
        assert_eq!(
            first.pending(&permission),
            Err(PermissionAuthorityError::Unavailable)
        );
        controller
            .begin_execution(ExecutionId::new("next").unwrap())
            .unwrap();
        request(&mut controller, "permission", "new execution").unwrap();
        let next = source.read().unwrap().unwrap();
        assert!(next.pending(&permission).unwrap());
        assert_eq!(
            first.pending(&permission),
            Err(PermissionAuthorityError::Unavailable)
        );
        controller
            .cancel_permissions(
                &ExecutionId::new("next").unwrap(),
                PermissionCancellationReason::provider_withdrawal(),
                CancellationOrigin::Provider,
            )
            .unwrap();
        assert!(!next.pending(&permission).unwrap());
        drop(controller);
        assert_eq!(
            next.pending(&permission),
            Err(PermissionAuthorityError::Unavailable)
        );
    }

    #[test]
    fn a_waiting_review_is_listed_with_what_it_shows_under_a_key_of_its_own() {
        let mut first_owner = controller();
        let authority = first_owner
            .permission_authority_source()
            .read()
            .unwrap()
            .unwrap();
        assert!(authority.reviews().unwrap().is_empty());
        request(&mut first_owner, "permission", "Write big.txt").unwrap();
        request(&mut first_owner, "second", "Write small.txt").unwrap();
        let listed = authority.reviews().unwrap();
        assert_eq!(
            listed
                .iter()
                .map(|review| review.id.as_str())
                .collect::<Vec<_>>(),
            ["permission", "second"]
        );
        let first = &listed[0];
        assert_eq!(first.execution_id.as_str(), "execution");
        assert_eq!(first.content.title(), Some("Write big.txt"));
        assert_eq!(first.content.arguments_json(), input().arguments_json);
        assert_eq!(first.content.key().len(), 32);
        assert_ne!(first.content.key(), listed[1].content.key());
        first_owner.answer_permission(answer("permission")).unwrap();
        assert_eq!(
            authority
                .reviews()
                .unwrap()
                .iter()
                .map(|review| review.id.as_str())
                .collect::<Vec<_>>(),
            ["second"]
        );
        // The same identities asked again after a restart, by a new owner:
        // a new review, under a new key, showing what it asks now.
        let mut restarted = controller();
        let after = restarted
            .permission_authority_source()
            .read()
            .unwrap()
            .unwrap();
        request(&mut restarted, "permission", "Write other.txt").unwrap();
        let again = &after.reviews().unwrap()[0];
        assert_eq!(again.id.as_str(), "permission");
        assert_eq!(again.execution_id, first.execution_id);
        assert_eq!(again.content.title(), Some("Write other.txt"));
        assert_ne!(again.content.key(), first.content.key());
    }

    #[test]
    fn an_answer_or_cancel_naming_another_key_is_stale_and_leaves_the_review_waiting() {
        let mut controller = controller();
        request(&mut controller, "permission", "Write").unwrap();
        let execution = ExecutionId::new("execution").unwrap();
        let id = PermissionId::new("permission").unwrap();
        let shown = controller
            .session
            .pending_review_key(&execution, &id)
            .expect("an opened review has a key");
        let stale = "0".repeat(32);
        assert_ne!(shown, stale);
        let keyed = |key: &str| PermissionAnswer {
            key: Some(key.into()),
            ..answer("permission")
        };
        assert!(matches!(
            controller.answer_permission(keyed(&stale)),
            Err(AgentError::StalePermission)
        ));
        assert!(matches!(
            controller.cancel_review(PermissionCancellationRequest {
                key: Some(stale.clone()),
                execution_id: execution.clone(),
                id: id.clone(),
                reason: PermissionCancellationReason::custom(
                    CustomPermissionCancellationReason::new("person", "not this one").unwrap(),
                ),
                actor: ActionContext::new("actor", "surface", "cancel").unwrap(),
            }),
            Err(AgentError::StalePermission)
        ));
        // Both refused before anything changed: the review still waits, and
        // its own key answers it.
        assert_eq!(
            controller.session.pending_review_key(&execution, &id),
            Some(shown.clone())
        );
        assert!(controller.answer_permission(keyed(&shown)).is_ok());
    }

    #[test]
    fn a_waiting_question_is_listed_under_a_key_of_its_own_until_it_ends() {
        use nessa_agent_domain::agent_execution::questions::{
            AgentQuestion, AnswerOption, AnswerShape, Question, QuestionId,
        };
        let ask = |value: &str| {
            AgentQuestion::new(
                format!("Choose {value}"),
                vec![Question::new(
                    "environment",
                    "Environment?",
                    None,
                    AnswerShape::One,
                    vec![AnswerOption::new(value, value, None).unwrap()],
                    None,
                    true,
                )
                .unwrap()],
            )
            .unwrap()
        };
        let execution = ExecutionId::new("execution").unwrap();
        let mut first_owner = controller();
        let authority = first_owner
            .permission_authority_source()
            .read()
            .unwrap()
            .unwrap();
        assert!(authority.questions().unwrap().is_empty());
        let admitted = first_owner
            .ask_question(&execution, QuestionId::new("ask").unwrap(), ask("staging"))
            .unwrap();
        let listed = authority.questions().unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id.as_str(), "ask");
        assert_eq!(listed[0].question.message(), "Choose staging");
        assert_eq!(listed[0].key().len(), 32);
        // What an adapter compares an answer's key with.
        assert_eq!(
            first_owner.question_key(admitted.id()),
            Some(listed[0].key())
        );
        first_owner.close_question(admitted.id());
        assert_eq!(first_owner.question_key(admitted.id()), None);
        assert!(authority.questions().unwrap().is_empty());
        // The same identities asked again after a restart: a new key.
        let mut restarted = controller();
        let after = restarted
            .permission_authority_source()
            .read()
            .unwrap()
            .unwrap();
        restarted
            .ask_question(
                &execution,
                QuestionId::new("ask").unwrap(),
                ask("production"),
            )
            .unwrap();
        let again = &after.questions().unwrap()[0];
        assert_eq!(again.id.as_str(), "ask");
        assert_eq!(again.question.message(), "Choose production");
        assert_ne!(again.key(), listed[0].key());
    }

    #[test]
    fn rejected_reviews_preserve_the_observation_and_exact_pending_input() {
        let mut controller = controller();
        request(&mut controller, "permission", "original").unwrap();
        assert!(request(&mut controller, "permission", "unaccepted").is_err());
        assert_eq!(
            controller
                .session
                .tool(&ToolCallId::new("tool").unwrap())
                .unwrap()
                .observation()
                .title()
                .as_deref(),
            Some("original")
        );
        let resolution = controller.answer_permission(answer("permission")).unwrap();
        assert_eq!(resolution.input(), &input());
        assert_eq!(controller.retained_review_bytes, 0);
        assert!(request(&mut controller, "permission", "replayed").is_err());
        assert_eq!(
            controller
                .close(
                    PermissionCancellationReason::session_closed(),
                    CancellationOrigin::Runtime
                )
                .unwrap()
                .len(),
            1
        );
        assert!(request(&mut controller, "other", "after close").is_err());
        assert_eq!(
            controller
                .session
                .tool(&ToolCallId::new("tool").unwrap())
                .unwrap()
                .observation()
                .title()
                .as_deref(),
            Some("original")
        );
    }
    #[test]
    fn permission_event_retains_snapshot_after_later_tool_updates() {
        let mut controller = controller();
        let event = request(&mut controller, "permission", "reviewed title").unwrap();
        controller
            .tool_event(
                &ExecutionId::new("execution").unwrap(),
                tool(Some("later title".into())),
            )
            .unwrap();
        let ExecutionUpdate::PermissionRequested {
            id,
            tool_id,
            observation,
            input: reviewed_input,
            ..
        } = event.update()
        else {
            panic!("expected permission review");
        };
        assert_eq!(event.execution_id().as_str(), "execution");
        assert_eq!(id.as_str(), "permission");
        assert_eq!(tool_id.as_str(), "tool");
        assert_eq!(observation.title().as_deref(), Some("reviewed title"));
        assert_eq!(reviewed_input, &input());
        assert_eq!(
            controller
                .session
                .tool(tool_id)
                .unwrap()
                .observation()
                .title()
                .as_deref(),
            Some("later title")
        );
        let resolution = controller.answer_permission(answer("permission")).unwrap();
        assert_eq!(resolution.request().tool_id(), tool_id);
        assert_eq!(resolution.input(), reviewed_input);
    }
    #[test]
    fn long_tool_identity_copies_count_at_admission_replacement_and_review_release() {
        let id = ToolCallId::new("t".repeat(256)).unwrap();
        let update = |title| ToolCallUpdate::new(id.clone(), title, None, None, None, None);
        let mut controller = controller();
        let identity_bytes = "execution".len() + 2 * id.as_str().len();
        assert!(controller
            .tool_event(
                &ExecutionId::new("execution").unwrap(),
                update(Some("x".repeat(MAX_RETAINED_BYTES - identity_bytes + 1)))
            )
            .is_err());
        assert_eq!(controller.session.tool_count(), 0);
        controller
            .tool_event(
                &ExecutionId::new("execution").unwrap(),
                update(Some("x".repeat(MAX_RETAINED_BYTES - identity_bytes))),
            )
            .unwrap();
        assert_eq!(controller.retained_tool_bytes, MAX_RETAINED_BYTES);
        controller
            .tool_event(&ExecutionId::new("execution").unwrap(), update(None))
            .unwrap();
        assert_eq!(controller.retained_tool_bytes, MAX_RETAINED_BYTES);
        assert!(controller
            .tool_event(
                &ExecutionId::new("execution").unwrap(),
                update(Some("x".repeat(MAX_RETAINED_BYTES - identity_bytes + 1)))
            )
            .is_err());
        assert_eq!(controller.retained_tool_bytes, MAX_RETAINED_BYTES);
        controller
            .tool_event(
                &ExecutionId::new("execution").unwrap(),
                update(Some(String::new())),
            )
            .unwrap();
        assert_eq!(controller.retained_tool_bytes, identity_bytes);
        for release in 0..5 {
            let target = controller.active_execution_id().unwrap().clone();
            let choices = options("Allow".into());
            let permission = PermissionId::new(format!("review-{release}")).unwrap();
            let overhead = id.as_str().len()
                + 3 * permission.as_str().len()
                + controller
                    .session
                    .active_execution()
                    .unwrap()
                    .as_str()
                    .len()
                + choices.payload_bytes()
                + "Read".len();
            let review = |extra| ToolReviewInput {
                name: "Read".into(),
                arguments_json: "x".repeat(MAX_RETAINED_BYTES - overhead + extra),
            };
            assert!(controller
                .request_permission(
                    &target,
                    permission.clone(),
                    update(None),
                    review(1),
                    choices.clone(),
                    None,
                )
                .is_err());
            assert_eq!(controller.retained_review_bytes, 0);
            controller
                .request_permission(
                    &target,
                    permission.clone(),
                    update(None),
                    review(0),
                    choices,
                    None,
                )
                .unwrap();
            assert_eq!(controller.retained_review_bytes, MAX_RETAINED_BYTES);
            match release {
                0 => {
                    controller
                        .answer_permission(answer(permission.as_str()))
                        .unwrap();
                }
                1 => {
                    assert!(controller
                        .cancel_permission(
                            &target,
                            &permission,
                            PermissionCancellationReason::provider_withdrawal(),
                            CancellationOrigin::Provider
                        )
                        .unwrap()
                        .is_some());
                }
                2 => {
                    assert_eq!(
                        controller
                            .cancel_permissions(
                                &target,
                                PermissionCancellationReason::deadline_exceeded(),
                                CancellationOrigin::Runtime
                            )
                            .unwrap()
                            .len(),
                        1
                    );
                }
                3 => {
                    let _evidence = controller
                        .finish_execution(&target, Ok(ExecutionOutcome::Completed))
                        .unwrap();
                    assert_eq!(controller.retained_tool_bytes, 0);
                    controller
                        .begin_execution(ExecutionId::new("next-execution").unwrap())
                        .unwrap();
                }
                _ => {
                    let records = controller
                        .close(
                            PermissionCancellationReason::session_closed(),
                            CancellationOrigin::Runtime,
                        )
                        .unwrap();
                    assert_eq!(records.len(), 2);
                }
            }
            assert_eq!(controller.retained_review_bytes, 0);
        }
    }

    #[test]
    fn tool_budget_retains_sparse_fields_and_releases_replaced_or_finished_content() {
        let mut controller = controller();
        let identity_bytes = controller
            .session
            .tool_payload_bytes_after(controller.session.active_execution().unwrap(), &tool(None))
            .unwrap();
        controller
            .tool_event(
                &ExecutionId::new("execution").unwrap(),
                tool(Some("x".repeat(MAX_RETAINED_BYTES - identity_bytes))),
            )
            .unwrap();
        controller
            .tool_event(&ExecutionId::new("execution").unwrap(), tool(None))
            .unwrap();
        assert_eq!(controller.retained_tool_bytes, MAX_RETAINED_BYTES);
        let other = ToolCallUpdate::new(
            ToolCallId::new("other").unwrap(),
            Some("y".into()),
            None,
            None,
            None,
            None,
        );
        assert!(controller
            .tool_event(&ExecutionId::new("execution").unwrap(), other.clone())
            .is_err());
        assert_eq!(controller.session.tool_count(), 1);
        controller
            .tool_event(
                &ExecutionId::new("execution").unwrap(),
                tool(Some(String::new())),
            )
            .unwrap();
        controller
            .tool_event(&ExecutionId::new("execution").unwrap(), other)
            .unwrap();
        controller
            .finish_execution(
                &ExecutionId::new("execution").unwrap(),
                Ok(ExecutionOutcome::Completed),
            )
            .unwrap();
        assert_eq!(controller.retained_tool_bytes, 0);
        assert_eq!(controller.session.tool_count(), 0);
    }
    #[test]
    fn oversized_options_are_rejected_before_tool_or_permission_mutation() {
        let mut controller = controller();
        assert!(controller
            .request_permission(
                &ExecutionId::new("execution").unwrap(),
                PermissionId::new("p").unwrap(),
                tool(Some("unaccepted".into())),
                input(),
                options("x".repeat(MAX_RETAINED_BYTES)),
                None,
            )
            .is_err());
        assert_eq!(controller.session.tool_count(), 0);
        assert_eq!(controller.session.permission_count(), 0);
        assert_eq!(controller.retained_review_bytes, 0);
    }
    #[test]
    fn cancellation_releases_only_its_review_and_execution_caps_include_resolved_ids() {
        let mut controller = controller();
        request(&mut controller, "first", "tool").unwrap();
        request(&mut controller, "second", "tool").unwrap();
        let both = controller.retained_review_bytes;
        assert!(matches!(controller
                .cancel_permission(
                    &ExecutionId::new("execution").unwrap(),
                    &PermissionId::new("first").unwrap(),
                    PermissionCancellationReason::provider_withdrawal(),
                    CancellationOrigin::Provider
                )
                .unwrap()
                .unwrap()
                .request()
                .state(),
            PermissionStateView::Cancelled { reason } if reason.view() == PermissionCancellationReasonView::ProviderWithdrawal
        ));
        assert!(controller.retained_review_bytes < both);
        assert_eq!(
            controller.answer_permission(answer("first")),
            Err(AgentError::StalePermission)
        );
        controller.answer_permission(answer("second")).unwrap();
        assert_eq!(controller.retained_review_bytes, 0);
        for index in 2..MAX_EXECUTION_PERMISSIONS {
            let id = index.to_string();
            request(&mut controller, &id, "tool").unwrap();
            controller.answer_permission(answer(&id)).unwrap();
        }
        assert!(request(&mut controller, "over-limit", "tool").is_err());
        controller
            .finish_execution(
                &ExecutionId::new("execution").unwrap(),
                Ok(ExecutionOutcome::Completed),
            )
            .unwrap();
        controller
            .begin_execution(ExecutionId::new("next-execution").unwrap())
            .unwrap();
        request(&mut controller, "first", "tool").unwrap();
        assert_eq!(
            controller
                .cancel_permissions(
                    &ExecutionId::new("next-execution").unwrap(),
                    PermissionCancellationReason::deadline_exceeded(),
                    CancellationOrigin::Runtime
                )
                .unwrap()
                .len(),
            1
        );
        assert_eq!(controller.retained_review_bytes, 0);
    }
    #[test]
    fn controller_rejects_reused_execution_identity_without_releasing_new_run() {
        let mut controller = controller();
        controller
            .finish_execution(
                &ExecutionId::new("execution").unwrap(),
                Ok(ExecutionOutcome::Completed),
            )
            .unwrap();
        assert!(matches!(
            controller.begin_execution(ExecutionId::new("execution").unwrap()),
            Err(AgentError::InvalidInput(_))
        ));
        assert_eq!(controller.session.active_execution(), None);
        controller
            .begin_execution(ExecutionId::new("next-execution").unwrap())
            .unwrap();
        request(&mut controller, "review", "tool").unwrap();
        let bytes = controller.retained_review_bytes;
        assert!(matches!(
            controller.finish_execution(
                &ExecutionId::new("next-execution").unwrap(),
                Err(PermissionCancellationReason::session_closed())
            ),
            Err(AgentError::InvalidInput(_))
        ));
        assert_eq!(
            controller.session.active_execution().unwrap().as_str(),
            "next-execution"
        );
        assert!(!controller.session.is_closed());
        assert_eq!(controller.retained_review_bytes, bytes);
        assert_eq!(
            controller
                .close(
                    PermissionCancellationReason::session_closed(),
                    CancellationOrigin::Runtime
                )
                .unwrap()
                .len(),
            2
        );
        assert_eq!(
            controller
                .finish_execution(
                    &ExecutionId::new("next-execution").unwrap(),
                    Err(PermissionCancellationReason::session_closed())
                )
                .unwrap()
                .len(),
            1
        );
    }
    #[test]
    fn stale_execution_close_preserves_later_run_and_review_accounting() {
        let mut controller = controller();
        controller
            .finish_execution(
                &ExecutionId::new("execution").unwrap(),
                Ok(ExecutionOutcome::Completed),
            )
            .unwrap();
        let next = ExecutionId::new("next").unwrap();
        controller.begin_execution(next.clone()).unwrap();
        request(&mut controller, "permission", "original").unwrap();
        let bytes = controller.retained_review_bytes;
        assert!(controller
            .finish_execution(
                &ExecutionId::new("execution").unwrap(),
                Ok(ExecutionOutcome::Completed)
            )
            .is_err());
        assert_eq!(controller.active_execution_id(), Some(&next));
        assert_eq!(controller.retained_review_bytes, bytes);
        assert!(controller
            .close_execution(
                &ExecutionId::new("execution").unwrap(),
                PermissionCancellationReason::execution_failed(),
                CancellationOrigin::Runtime,
            )
            .is_err());
        assert_eq!(controller.active_execution_id(), Some(&next));
        assert!(!controller.session.is_closed());
        assert_eq!(controller.retained_review_bytes, bytes);
        assert!(controller
            .close(
                PermissionCancellationReason::execution_failed(),
                CancellationOrigin::Runtime
            )
            .is_err());
        let records = controller
            .close_execution(
                &next,
                PermissionCancellationReason::execution_failed(),
                CancellationOrigin::Runtime,
            )
            .unwrap();
        assert_eq!(records.len(), 2);
        assert_eq!(controller.retained_review_bytes, 0);
    }

    #[test]
    fn only_the_hook_records_a_hook_refusal_withdrawal() {
        use nessa_agent_domain::agent_execution::permissions::RefusalOutcome;
        let execution = ExecutionId::new("execution").unwrap();
        let review = PermissionId::new("permission").unwrap();
        let session = ExecutionSessionId::new("session").unwrap();
        let reason = || {
            PermissionCancellationReason::custom(
                CustomPermissionCancellationReason::hook_refusal(
                    &session,
                    &execution,
                    &review,
                    RefusalOutcome::EndTurn,
                    "hook refused",
                )
                .unwrap(),
            )
        };
        let person =
            CancellationOrigin::Client(ActionContext::new("person", "app", "permission").unwrap());
        let hook = CancellationOrigin::Client(
            ActionContext::new("permission-review-hook", "0", "permission").unwrap(),
        );
        let mut controller = controller();
        request(&mut controller, "permission", "original").unwrap();
        for forged in [
            person.clone(),
            CancellationOrigin::Client(
                ActionContext::new("permission-review-hook", "00", "permission").unwrap(),
            ),
            CancellationOrigin::Client(
                ActionContext::new("permission-review-hook", "0", "other").unwrap(),
            ),
        ] {
            assert!(matches!(
                controller.cancel_permission(&execution, &review, reason(), forged),
                Err(AgentError::InvalidInput(_))
            ));
        }
        let withdrawn = controller
            .cancel_permission(&execution, &review, reason(), hook.clone())
            .unwrap()
            .expect("the hook withdraws its own review");
        // Saved evidence is held to the same rule when it is loaded again.
        let restore = |origin| {
            let saved = PermissionRequest::new(
                review.clone(),
                execution.clone(),
                ToolCallId::new("tool").unwrap(),
                options("Allow".into()),
            );
            let saved = saved.into_cancelled(reason()).unwrap();
            PermissionCancellation::from_record(
                withdrawn.session_id().clone(),
                saved,
                withdrawn.input().clone(),
                origin,
            )
        };
        assert!(matches!(restore(person), Err(AgentError::InvalidInput(_))));
        assert_eq!(restore(hook).unwrap(), withdrawn);
    }

    #[test]
    fn sparse_permission_on_subagent_tool_keeps_prior_observation_without_polluting_session_tools()
    {
        let execution = ExecutionId::new("execution").unwrap();
        let parent_id = ToolCallId::new("agent-1").unwrap();
        let child_id = ToolCallId::new("sub-1").unwrap();
        let mut controller = controller();
        controller
            .tool_event(
                &execution,
                ToolCallUpdate::new(
                    parent_id.clone(),
                    Some("Agent".into()),
                    Some(ToolKind::Other),
                    Some(ToolStatus::Running),
                    None,
                    None,
                ),
            )
            .unwrap();
        controller
            .subagent_tool_event(
                &execution,
                parent_id,
                ToolCallUpdate::new(
                    child_id.clone(),
                    Some("Run tests".into()),
                    Some(ToolKind::Execute),
                    Some(ToolStatus::Pending),
                    None,
                    None,
                ),
            )
            .unwrap();
        assert_eq!(controller.session.tool_count(), 1);
        assert!(controller.session.tool(&child_id).is_none());

        let sparse = ToolCallUpdate::new(child_id.clone(), None, None, None, None, None);
        let preview = controller.observation_after(&sparse);
        assert_eq!(*preview.kind(), Some(ToolKind::Execute));
        assert_eq!(preview.title().as_deref(), Some("Run tests"));

        let event = controller
            .request_permission(
                &execution,
                PermissionId::new("perm-sub-1").unwrap(),
                sparse,
                ToolReviewInput {
                    name: "Bash".into(),
                    arguments_json: r#"{"command":"cargo test"}"#.into(),
                },
                options("Allow".into()),
                None,
            )
            .unwrap();
        match event.update() {
            ExecutionUpdate::PermissionRequested { observation, .. } => {
                assert_eq!(*observation.kind(), Some(ToolKind::Execute));
                assert_eq!(observation.title().as_deref(), Some("Run tests"));
            }
            other => panic!("expected PermissionRequested, got {other:?}"),
        }
        assert!(controller.subagent_tools.is_empty());
        assert_eq!(controller.retained_subagent_tool_bytes, 0);
    }

    #[test]
    fn subagent_tool_event_enforces_aggregate_byte_budget() {
        let execution = ExecutionId::new("execution").unwrap();
        let parent_id = ToolCallId::new("agent-1").unwrap();
        let mut controller = controller();
        let large = "x".repeat(20 * 1024 * 1024);
        controller
            .subagent_tool_event(
                &execution,
                parent_id.clone(),
                ToolCallUpdate::new(
                    ToolCallId::new("sub-1").unwrap(),
                    Some(large.clone()),
                    Some(ToolKind::Read),
                    Some(ToolStatus::Running),
                    None,
                    None,
                ),
            )
            .unwrap();
        let second = controller.subagent_tool_event(
            &execution,
            parent_id.clone(),
            ToolCallUpdate::new(
                ToolCallId::new("sub-2").unwrap(),
                Some(large.clone()),
                Some(ToolKind::Read),
                Some(ToolStatus::Running),
                None,
                None,
            ),
        );
        assert!(matches!(second, Err(AgentError::Protocol(_))));
        assert_eq!(controller.subagent_tools.len(), 1);

        let same_tool_growth = controller.subagent_tool_event(
            &execution,
            parent_id,
            ToolCallUpdate::new(
                ToolCallId::new("sub-1").unwrap(),
                None,
                None,
                None,
                None,
                Some(vec![ToolContent::text(large)]),
            ),
        );
        assert!(matches!(same_tool_growth, Err(AgentError::Protocol(_))));
        assert_eq!(controller.subagent_tools.len(), 1);
    }

    #[test]
    fn failed_permission_does_not_mutate_subagent_tool_and_repeated_review_sees_updates() {
        let execution = ExecutionId::new("execution").unwrap();
        let parent_id = ToolCallId::new("agent-1").unwrap();
        let child_id = ToolCallId::new("sub-1").unwrap();
        let mut controller = controller();
        controller
            .subagent_tool_event(
                &execution,
                parent_id.clone(),
                ToolCallUpdate::new(
                    child_id.clone(),
                    Some("Initial title".into()),
                    Some(ToolKind::Read),
                    Some(ToolStatus::Pending),
                    None,
                    None,
                ),
            )
            .unwrap();
        let rejected = controller.request_permission(
            &execution,
            PermissionId::new("perm-bad").unwrap(),
            ToolCallUpdate::new(
                child_id.clone(),
                Some("Mutated title".into()),
                Some(ToolKind::Edit),
                None,
                None,
                None,
            ),
            ToolReviewInput {
                name: "Edit".into(),
                arguments_json: "x".repeat(MAX_RETAINED_BYTES + 1),
            },
            options("Allow".into()),
            None,
        );
        assert!(matches!(rejected, Err(AgentError::Protocol(_))));
        assert_eq!(
            controller
                .subagent_tools
                .get(&child_id)
                .and_then(|obs| obs.title().as_deref()),
            Some("Initial title")
        );
        assert!(controller.session.tool(&child_id).is_none());

        controller
            .request_permission(
                &execution,
                PermissionId::new("perm-1").unwrap(),
                ToolCallUpdate::new(child_id.clone(), None, None, None, None, None),
                ToolReviewInput {
                    name: "Read".into(),
                    arguments_json: "{}".into(),
                },
                options("Allow".into()),
                None,
            )
            .unwrap();
        assert!(controller.subagent_tools.is_empty());

        controller
            .subagent_tool_event(
                &execution,
                parent_id,
                ToolCallUpdate::new(
                    child_id.clone(),
                    Some("Updated title".into()),
                    Some(ToolKind::Edit),
                    Some(ToolStatus::Running),
                    None,
                    None,
                ),
            )
            .unwrap();
        assert!(controller.subagent_tools.is_empty());

        let sparse = ToolCallUpdate::new(child_id.clone(), None, None, None, None, None);
        let preview = controller.observation_after(&sparse);
        assert_eq!(preview.title().as_deref(), Some("Updated title"));
        assert_eq!(*preview.kind(), Some(ToolKind::Edit));

        let second = controller
            .request_permission(
                &execution,
                PermissionId::new("perm-2").unwrap(),
                sparse,
                ToolReviewInput {
                    name: "Edit".into(),
                    arguments_json: "{}".into(),
                },
                options("Allow".into()),
                None,
            )
            .unwrap();
        match second.update() {
            ExecutionUpdate::PermissionRequested { observation, .. } => {
                assert_eq!(observation.title().as_deref(), Some("Updated title"));
                assert_eq!(*observation.kind(), Some(ToolKind::Edit));
            }
            other => panic!("expected PermissionRequested, got {other:?}"),
        }
    }

    #[test]
    fn close_clears_retained_subagent_tools() {
        let execution = ExecutionId::new("execution").unwrap();
        let parent_id = ToolCallId::new("agent-1").unwrap();
        let mut controller = controller();
        controller
            .subagent_tool_event(
                &execution,
                parent_id,
                ToolCallUpdate::new(
                    ToolCallId::new("sub-1").unwrap(),
                    Some("Read".into()),
                    Some(ToolKind::Read),
                    Some(ToolStatus::Running),
                    None,
                    None,
                ),
            )
            .unwrap();
        assert!(!controller.subagent_tools.is_empty());
        assert!(controller.retained_subagent_tool_bytes > 0);
        let _ = controller
            .close(
                PermissionCancellationReason::session_closed(),
                CancellationOrigin::Runtime,
            )
            .unwrap();
        assert!(controller.subagent_tools.is_empty());
        assert_eq!(controller.retained_subagent_tool_bytes, 0);
    }

    #[test]
    fn top_level_tool_event_after_subagent_tool_is_rejected_without_mutation() {
        let execution = ExecutionId::new("execution").unwrap();
        let parent_id = ToolCallId::new("agent-1").unwrap();
        let child_id = ToolCallId::new("sub-1").unwrap();
        let mut controller = controller();
        controller
            .subagent_tool_event(
                &execution,
                parent_id,
                ToolCallUpdate::new(
                    child_id.clone(),
                    Some("Subagent read".into()),
                    Some(ToolKind::Read),
                    Some(ToolStatus::Running),
                    None,
                    None,
                ),
            )
            .unwrap();
        let bytes_before = controller.retained_subagent_tool_bytes;
        let promoted_attempt = controller.tool_event(
            &execution,
            ToolCallUpdate::new(
                child_id.clone(),
                Some("Top level hijack".into()),
                Some(ToolKind::Execute),
                Some(ToolStatus::Completed),
                None,
                None,
            ),
        );
        assert!(matches!(promoted_attempt, Err(AgentError::Protocol(_))));
        assert!(controller.session.tool(&child_id).is_none());
        assert_eq!(controller.retained_subagent_tool_bytes, bytes_before);
        assert_eq!(
            controller
                .subagent_tools
                .get(&child_id)
                .and_then(|obs| obs.title().as_deref()),
            Some("Subagent read")
        );
    }
}

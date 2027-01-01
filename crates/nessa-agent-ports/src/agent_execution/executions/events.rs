//! Owned, execution-correlated observations for storage and live projections.
#![deny(missing_docs)]

use super::{
    limits::{validate_message_chunk, validate_observation_id, MAX_MESSAGE_CHUNK_BYTES},
    ExecutionController,
};
use crate::agent_execution::agents::AgentError;
use crate::agent_execution::{
    permissions::{
        ActionContext, CancellationOrigin, DeclinedReview, PermissionAnswerBasis,
        PermissionCancellation,
    },
    tools::ToolReviewInput,
};
use nessa_agent_domain::agent_execution::{
    executions::{ExecutionId, ExecutionOutcome, MessageChunk},
    permissions::{
        PermissionEffect, PermissionId, PermissionOptions, PermissionRequest,
        PermissionReviewDeadline,
    },
    questions::{AgentQuestion, QuestionChoice, QuestionId},
    tools::{
        validate_target_fingerprint, validate_tool_name, ToolCall, ToolCallId, ToolCallUpdate,
        ToolObservation,
    },
};

use std::mem::{size_of, size_of_val};

fn validate_optional_tool_fields(
    tool_name: Option<&str>,
    target_fingerprint: Option<&str>,
) -> Result<(), AgentError> {
    if let Some(name) = tool_name {
        validate_tool_name(name).map_err(|error| AgentError::InvalidInput(error.to_string()))?;
    }
    if let Some(fingerprint) = target_fingerprint {
        validate_target_fingerprint(fingerprint)
            .map_err(|error| AgentError::InvalidInput(error.to_string()))?;
    }
    Ok(())
}

/// An immutable observation correlated to one execution.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExecutionEvent {
    execution_id: ExecutionId,
    update: ExecutionUpdate,
    native_hooks: Option<bool>,
    observed_at_ms: Option<u64>,
    /// Set by the session when it queues the report. A later read keeps
    /// `observed_at_ms`. A time the provider wrote has this clear, and the
    /// session replaces it.
    session_arrival: bool,
}
impl ExecutionEvent {
    /// Maximum retained UTF-8 allocation of one text or thought chunk (4 MiB).
    /// Adapters and snapshot admission reject larger allocations before copying
    /// or saving them. Domain construction already discards spare capacity; this
    /// is independent of token estimates and does not bound accumulated history.
    pub const MAX_MESSAGE_CHUNK_BYTES: usize = MAX_MESSAGE_CHUNK_BYTES;

    #[doc(hidden)]
    pub fn validate_payload_size(&self) -> Result<(), AgentError> {
        match &self.update {
            ExecutionUpdate::Finished(_) | ExecutionUpdate::Plan(_) => Ok(()),
            ExecutionUpdate::Message(chunk) => validate_message_chunk(chunk),
            ExecutionUpdate::Tool(tool) => {
                validate_observation_id(tool.id().as_str())?;
                validate_optional_tool_fields(tool.tool_name(), tool.target_fingerprint())?;
                ExecutionController::validate_tool_payload(
                    ToolCall::initial_payload_bytes(&self.execution_id, tool)
                        .saturating_add(tool.id().as_str().len()),
                )
            }
            ExecutionUpdate::SubagentTool { parent_id, update } => {
                validate_observation_id(parent_id.as_str())?;
                validate_observation_id(update.id().as_str())?;
                validate_optional_tool_fields(update.tool_name(), update.target_fingerprint())?;
                if parent_id == update.id() {
                    return Err(AgentError::Protocol(
                        "subagent tool cannot be its own parent".into(),
                    ));
                }
                ExecutionController::validate_tool_payload(
                    ToolCall::initial_payload_bytes(&self.execution_id, update)
                        .saturating_add(parent_id.as_str().len())
                        .saturating_add(update.id().as_str().len()),
                )
            }
            ExecutionUpdate::PermissionRequested {
                id,
                tool_id,
                observation,
                input,
                options,
                deadline: _,
            } => {
                validate_optional_tool_fields(
                    observation.tool_name(),
                    observation.target_fingerprint(),
                )?;
                ExecutionController::validate_review_payload(
                    &self.execution_id,
                    id,
                    tool_id,
                    input,
                    options,
                )?;
                ExecutionController::validate_tool_payload(
                    observation
                        .payload_bytes()
                        .saturating_add(self.execution_id.as_str().len())
                        .saturating_add(tool_id.as_str().len().saturating_mul(2)),
                )
            }
            ExecutionUpdate::PermissionAnswered {
                id, tool_id, basis, ..
            } => {
                validate_observation_id(id.as_str())?;
                validate_observation_id(tool_id.as_str())?;
                if let PermissionAnswerBasis::Rule { rule_id } = basis {
                    if rule_id.trim().is_empty()
                        || rule_id.len() > ActionContext::MAX_IDENTITY_BYTES
                    {
                        return Err(AgentError::InvalidInput(
                            "invalid permission rule ID".into(),
                        ));
                    }
                }
                Ok(())
            }
            ExecutionUpdate::PermissionCancelled(record) => {
                let request = record.request();
                ExecutionController::validate_review_payload(
                    request.execution_id(),
                    request.id(),
                    request.tool_id(),
                    record.input(),
                    request.options(),
                )?;
                Ok(())
            }
            ExecutionUpdate::ReviewDeclined(_) => Ok(()),
            ExecutionUpdate::DeadlineAnswered { id, .. } => validate_observation_id(id.as_str()),
            ExecutionUpdate::QuestionClosed { id } => validate_observation_id(id.as_str()),
            ExecutionUpdate::QuestionAnswered { id, choices } => {
                validate_observation_id(id.as_str())?;
                ExecutionController::validate_tool_payload(
                    choices
                        .iter()
                        .flatten()
                        .map(QuestionChoice::payload_bytes)
                        .fold(0usize, usize::saturating_add)
                        .saturating_add(self.execution_id.as_str().len())
                        .saturating_add(id.as_str().len()),
                )
            }
            ExecutionUpdate::QuestionAsked { id, question } => {
                validate_observation_id(id.as_str())?;
                ExecutionController::validate_tool_payload(
                    question
                        .payload_bytes()
                        .saturating_add(self.execution_id.as_str().len())
                        .saturating_add(id.as_str().len()),
                )
            }
        }
    }

    /// Account for one retained event, including its slot, identity, owned payload
    /// capacities and conservatively charged shared cancellation evidence.
    /// Vector spare slots and allocator overhead are separate.
    #[doc(hidden)]
    pub fn retained_bytes(&self) -> usize {
        let payload = match self.update() {
            ExecutionUpdate::Finished(_) | ExecutionUpdate::Plan(_) => 0,
            ExecutionUpdate::Message(chunk) => chunk.payload_bytes(),
            ExecutionUpdate::Tool(tool) => tool
                .id()
                .as_str()
                .len()
                .saturating_add(tool.payload_bytes()),
            ExecutionUpdate::SubagentTool { parent_id, update } => parent_id
                .as_str()
                .len()
                .saturating_add(update.id().as_str().len())
                .saturating_add(update.payload_bytes()),
            ExecutionUpdate::PermissionRequested {
                id,
                tool_id,
                observation,
                input,
                options,
                deadline,
            } => id
                .as_str()
                .len()
                .saturating_add(tool_id.as_str().len())
                .saturating_add(observation.payload_bytes())
                .saturating_add(input.name.capacity())
                .saturating_add(input.arguments_json.capacity())
                .saturating_add(options.payload_bytes())
                .saturating_add(
                    deadline
                        .as_ref()
                        .map_or(0, |deadline| deadline.reason().len()),
                ),
            ExecutionUpdate::PermissionAnswered {
                id, tool_id, basis, ..
            } => id
                .as_str()
                .len()
                .saturating_add(tool_id.as_str().len())
                .saturating_add(match basis {
                    PermissionAnswerBasis::Rule { rule_id } => rule_id.len(),
                    PermissionAnswerBasis::Person
                    | PermissionAnswerBasis::Mode
                    | PermissionAnswerBasis::Hook { .. }
                    | PermissionAnswerBasis::Deadline => 0,
                }),
            ExecutionUpdate::PermissionCancelled(record) => {
                let actor = match record.origin() {
                    CancellationOrigin::Client(actor) => actor
                        .principal_id()
                        .len()
                        .saturating_add(actor.surface_id().len())
                        .saturating_add(actor.request_id().len()),
                    CancellationOrigin::Deadline(deadline) => deadline.reason().len(),
                    CancellationOrigin::Provider | CancellationOrigin::Runtime => 0,
                };
                record
                    .session_id()
                    .as_str()
                    .len()
                    .saturating_add(size_of::<PermissionRequest>())
                    .saturating_add(2 * size_of::<usize>())
                    .saturating_add(record.request().payload_bytes())
                    .saturating_add(record.input().name.capacity())
                    .saturating_add(record.input().arguments_json.capacity())
                    .saturating_add(actor)
            }
            ExecutionUpdate::ReviewDeclined(review) => review
                .id()
                .as_str()
                .len()
                .saturating_add(review.decline().declared().map_or(0, str::len))
                .saturating_add(review.rule_bytes()),
            ExecutionUpdate::QuestionAsked { id, question } => id
                .as_str()
                .len()
                .saturating_add(question.allocation_bytes()),
            ExecutionUpdate::QuestionClosed { id } => id.as_str().len(),
            ExecutionUpdate::QuestionAnswered { id, choices } => {
                id.as_str()
                    .len()
                    .saturating_add(choices.as_deref().map_or(0, |choices| {
                        choices
                            .iter()
                            .map(QuestionChoice::allocation_bytes)
                            .fold(size_of_val(choices), usize::saturating_add)
                    }))
            }
            ExecutionUpdate::DeadlineAnswered { id, reason, .. } => {
                id.as_str().len().saturating_add(reason.as_str().len())
            }
        };
        size_of::<Self>()
            .saturating_add(self.execution_id().as_str().len())
            .saturating_add(payload)
    }

    /// Take ownership of `update` and its producing `execution_id`. Performs no I/O;
    /// adapters must supply the identity of the execution that produced this fact.
    /// This constructs a DTO; controller and session admission validate resource
    /// limits before the observation becomes authoritative or is persisted.
    pub fn new(execution_id: ExecutionId, update: ExecutionUpdate) -> Self {
        Self {
            execution_id,
            update,
            native_hooks: None,
            observed_at_ms: None,
            session_arrival: false,
        }
    }
    /// The same observation, stamped with the hooks choice of the process start
    /// that produced it. The stamp is saved with the event, so a reader after a
    /// restart sees the choice the call ran under, not the one in effect now.
    pub fn with_native_hooks(mut self, allowed: bool) -> Self {
        self.native_hooks = Some(allowed);
        self
    }
    /// Whether the producing process start allowed the harness's own hooks.
    /// `None` when that start had no such choice, or the event was saved
    /// without one.
    pub fn native_hooks(&self) -> Option<bool> {
        self.native_hooks
    }
    /// The same observation, stamped with the wall-clock time the session
    /// received it, in Unix milliseconds. The stamp is saved with the event,
    /// so when each report arrived — a tool's start and end among them —
    /// survives a restart.
    pub fn with_observed_at_ms(mut self, at_ms: u64) -> Self {
        self.observed_at_ms = Some(at_ms);
        self
    }
    /// The same observation, stamped when the session queued it.
    ///
    /// `at_ms` is the process timeline at that queue. A later read keeps it.
    /// This is not a provider's time: [`Self::with_observed_at_ms`] leaves
    /// the arrival mark clear so the session can replace that time.
    #[doc(hidden)]
    pub fn stamped_at_arrival(mut self, at_ms: u64) -> Self {
        self.observed_at_ms = Some(at_ms);
        self.session_arrival = true;
        self
    }
    /// Whether the session queued this report and stamped that time.
    #[doc(hidden)]
    pub fn session_arrival(&self) -> bool {
        self.session_arrival
    }
    /// When the session received this observation, in Unix milliseconds.
    /// The session stamps every report as it arrives; `None` is an event
    /// built outside a session, or one saved before stamps were kept.
    pub fn observed_at_ms(&self) -> Option<u64> {
        self.observed_at_ms
    }
    /// Borrow the stable identity used to route this observation.
    pub fn execution_id(&self) -> &ExecutionId {
        &self.execution_id
    }
    /// Borrow the immutable observation without consuming its envelope.
    pub fn update(&self) -> &ExecutionUpdate {
        &self.update
    }
    /// Consume the envelope and return its owned observation payload.
    pub fn into_update(self) -> ExecutionUpdate {
        self.update
    }
}

/// Application projections combine domain observations with tool review metadata.
/// Finished follows the execution's output; delivery failures are port errors.
/// No message, tool update, new review, or second Finished may follow it. Later
/// cancellation evidence may still record cleanup of a previously pending review;
/// that evidence does not resume provider execution.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExecutionUpdate {
    /// Provider-reported outcome after its output; Agent checks agreement with settlement.
    Finished(ExecutionOutcome),
    /// Exact streamed text or thought fragment.
    Message(MessageChunk),
    /// Sparse tool observation; omitted fields retain their previous meaning.
    Tool(ToolCallUpdate),
    /// Sparse tool observation from a subagent attributed to its parent tool step.
    SubagentTool {
        /// Top-level tool call in this execution that owns the subagent activity.
        parent_id: ToolCallId,
        /// Sparse update for the subagent's own tool call.
        update: ToolCallUpdate,
    },
    /// Once-only cancellation evidence; independent audit remains mandatory.
    PermissionCancelled(PermissionCancellation),
    /// Runtime-owned refusal of a review that never became actionable.
    ///
    /// Repeated observations with the same `id` advance one local fact from
    /// selection to its wire-write result. They do not describe provider
    /// acknowledgement, tool execution, or a terminal execution state.
    /// A stop carries the rule that required it. A continue carries none.
    ReviewDeclined(DeclinedReview),
    /// Pending review with the exact offered choices and captured tool input.
    PermissionRequested {
        /// Review identity, scoped to this execution.
        id: PermissionId,
        /// Tool whose proposed action requires a decision.
        tool_id: ToolCallId,
        /// Immutable tool state captured when the review was requested.
        observation: ToolObservation,
        /// Exact proposed action supplied for review and audit.
        input: ToolReviewInput,
        /// Validated choices offered for this request; no authority is granted by display.
        options: PermissionOptions,
        /// When this review answers itself if nobody does, and as what.
        /// Absent means the review waits for a person.
        deadline: Option<PermissionReviewDeadline>,
    },
    /// Durable observation that a pending review was answered, recording the
    /// settled effect and decision basis alongside the event's arrival timestamp.
    PermissionAnswered {
        /// Review identity, scoped to this execution.
        id: PermissionId,
        /// Tool call the review was about.
        tool_id: ToolCallId,
        /// Whether the answer allowed or denied the proposed action.
        effect: PermissionEffect,
        /// Who or what selected this answer.
        basis: PermissionAnswerBasis,
    },
    /// The review's deadline passed and selected `effect`.
    ///
    /// Selecting a refusal that stops the turn is still this event; the reason
    /// says so. The turn continues when the selected option does not stop it.
    ///
    /// This is the lasting fact a surface reads after the pending review is
    /// gone. It is not a second decision: the answer itself is the audit record.
    DeadlineAnswered {
        /// The review that the deadline answered.
        id: PermissionId,
        /// The outcome the deadline took.
        effect: PermissionEffect,
        /// The reason the deadline recorded, already bounded by construction.
        reason: nessa_agent_domain::agent_execution::permissions::DeadlineReason,
    },
    /// A question the agent put to a person, waiting on an answer.
    ///
    /// Not a review: nothing is being authorised, and an answer is the agent's
    /// own input rather than permission to act.
    QuestionAsked {
        /// Ask identity, scoped to this execution, that an answer names.
        id: QuestionId,
        /// What was asked and what will be accepted as an answer.
        question: AgentQuestion,
    },
    /// An ask that is no longer waiting, because a person answered or declined it.
    ///
    /// Carried as an observation rather than left to whoever answered, so a
    /// surface that was not the one answering — or one reading the session back
    /// afterwards — sees the question stop being open, and what was chosen.
    /// It says what the person decided, not that the provider received it: the
    /// answer's delivery is the audit record's.
    QuestionAnswered {
        /// The ask that is no longer waiting.
        id: QuestionId,
        /// What was chosen, already checked against the ask by the adapter that
        /// took the answer; `None` when the person declined to answer.
        choices: Option<Vec<QuestionChoice>>,
    },
    /// An ask that is no longer waiting, though nobody answered it.
    ///
    /// The provider withdrew it, its turn ended, or the session went away. A
    /// session saved before [`QuestionAnswered`](Self::QuestionAnswered)
    /// existed also holds this for an ask that was answered.
    QuestionClosed {
        /// The ask that is no longer waiting.
        id: QuestionId,
    },
    /// The agent's own plan for this turn, as step counts.
    ///
    /// Each one replaces the last for its execution. Only counts are kept,
    /// never the steps' text.
    Plan(PlanProgress),
}

/// How far an agent is through the plan it published for a turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlanProgress {
    completed: u16,
    in_progress: u16,
    total: u16,
}

impl PlanProgress {
    /// The most steps a plan is counted to.
    pub const MAX_STEPS: u16 = 256;
    /// Counts of a plan's steps. `None` when the counts do not add up or the
    /// plan is longer than [`Self::MAX_STEPS`].
    pub fn new(completed: u16, in_progress: u16, total: u16) -> Option<Self> {
        (total <= Self::MAX_STEPS
            && u32::from(completed) + u32::from(in_progress) <= u32::from(total))
        .then_some(Self {
            completed,
            in_progress,
            total,
        })
    }
    /// Steps the agent has finished.
    pub fn completed(&self) -> u16 {
        self.completed
    }
    /// Steps the agent is working on now.
    pub fn in_progress(&self) -> u16 {
        self.in_progress
    }
    /// Every step in the plan.
    pub fn total(&self) -> u16 {
        self.total
    }
    /// A plan with no steps: the agent has cleared its plan, so the turn
    /// has none to show, not an earlier one.
    pub fn is_empty(&self) -> bool {
        self.total == 0
    }
}

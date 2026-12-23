//! The execution audit, also told as turn telemetry.
//!
//! Wraps the durable execution audit. Each record is written first; only once
//! the write succeeded is the turn event it tells emitted, so telemetry never
//! says something happened that the audit does not hold. Telemetry is lossy
//! and the audit is not: a failed write fails exactly as it would unwrapped,
//! and emits nothing (`a_failed_write_emits_nothing`).
//!
//! ```text
//! SDK ──record──▶ ObservedExecutionAudit ──record──▶ durable audit
//!                          │ written
//!                          └──emit──▶ Telemetry (turn_telemetry's events)
//! ```
use super::audit_mapping::{
    cancellation_reason, execution_outcome, invocation_stage, scheduling_cause, submission_mode,
};
use super::evidence_record::told_id;
use super::execution_facts::{
    agent_closed, ask_answered, ask_not_shown, ask_withdrawn, configuration_changed, late_result,
    launched, question_answered, question_not_shown, queue_reordered, untested_version,
};
use crate::for_stores::{turn_ended, turn_point, turn_resumed};
use nessa_auth::application::ports::Clock;
use nessa_sdk::{
    application::agent_execution::{
        agents::AgentFuture,
        executions::{
            AttachmentAuditCause, AttachmentAuditStage, ExecutionAudit, ExecutionAuditRecord,
            TurnResumption,
        },
    },
    domain::agent_execution::{
        executions::{ExecutionId, ExecutionOutcome, InvocationStage},
        permissions::PermissionCancellationReasonView,
        sessions::AttachmentCause,
    },
};
use nessa_telemetry::{Event, Fact, Run, Telemetry};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

/// Most turns whose conversation is remembered at once, for their ends.
const MOST_REMEMBERED: usize = 4096;

const MOST_ENDED: usize = 256;

/// An execution audit whose written records are also emitted as telemetry.
pub struct ObservedExecutionAudit {
    audit: Arc<dyn ExecutionAudit>,
    telemetry: Telemetry,
    clock: Arc<dyn Clock>,
    admitted: Mutex<Admitted>,
}

/// Which conversation admitted each running execution. `Finished` names the
/// provider's session, not the conversation, and execution ids are unique
/// only within a conversation, so a turn's end is matched to the admission
/// that named it. Bounded: past [`MOST_REMEMBERED`] the oldest is forgotten,
/// and its end is not told (telemetry may be lost; the audit is not).
#[derive(Default)]
struct Admitted {
    /// Execution id to the conversations that admitted it, each with the
    /// order it was remembered in.
    by_execution: HashMap<String, Vec<(String, u64, Run)>>,
    order: VecDeque<(String, String, u64)>,
    next: u64,
    ended: VecDeque<(String, String, Run)>,
}

impl Admitted {
    fn remember(&mut self, conversation: &str, execution: &str, run: Run) {
        if self.order.len() >= MOST_REMEMBERED {
            if let Some((execution, conversation, seq)) = self.order.pop_front() {
                self.forget_exactly(&execution, &conversation, Some(seq));
            }
        }
        let seq = self.next;
        self.next += 1;
        let held = self.by_execution.entry(execution.to_owned()).or_default();
        held.retain(|(held, ..)| held != conversation);
        held.push((conversation.to_owned(), seq, run));
        self.order
            .push_back((execution.to_owned(), conversation.to_owned(), seq));
    }

    fn forget_exactly(&mut self, execution: &str, conversation: &str, seq: Option<u64>) {
        if let Some(held) = self.by_execution.get_mut(execution) {
            held.retain(|(held, at, _)| held != conversation || seq.is_some_and(|seq| seq != *at));
            if held.is_empty() {
                self.by_execution.remove(execution);
            }
        }
    }

    fn run_of(&self, conversation: &str, execution: &str) -> Option<Run> {
        let held = self.by_execution.get(execution)?;
        let (.., run) = held.iter().find(|(held, ..)| held == conversation)?;
        Some(run.clone())
    }

    fn forget(&mut self, conversation: &str, execution: &str) {
        self.forget_exactly(execution, conversation, None);
    }

    /// The one conversation running `execution`, taken out. Two
    /// conversations running the same id cannot be told apart, so neither is
    /// ended rather than the wrong one.
    fn finished(&mut self, execution: &str) -> Option<(String, Run)> {
        let turn = self.running(execution)?;
        self.by_execution.remove(execution);
        if self.ended.len() >= MOST_ENDED {
            self.ended.pop_front();
        }
        let (conversation, run) = turn.clone();
        self.ended
            .push_back((execution.to_owned(), conversation, run));
        Some(turn)
    }

    fn running_or_ended(&self, execution: &str) -> Option<(String, Run)> {
        let running = self.by_execution.get(execution).into_iter().flatten();
        let ended = self.ended.iter().rev();
        let ended = ended.filter(|(ended, ..)| ended == execution);
        let mut turns = running
            .map(|(conversation, _, run)| (conversation, run))
            .chain(ended.map(|(_, conversation, run)| (conversation, run)));
        let (conversation, run) = turns.next()?;
        turns
            .all(|(other, _)| other == conversation)
            .then(|| (conversation.clone(), run.clone()))
    }

    fn running(&self, execution: &str) -> Option<(String, Run)> {
        let held = self.by_execution.get(execution)?;
        let [(conversation, _, run)] = held.as_slice() else {
            return None;
        };
        Some((conversation.clone(), run.clone()))
    }
}

impl ObservedExecutionAudit {
    /// Write to `audit`; tell what was written to `telemetry`, at times read
    /// from `clock`.
    pub fn new(
        audit: Arc<dyn ExecutionAudit>,
        telemetry: Telemetry,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            audit,
            telemetry,
            clock,
            admitted: Mutex::new(Admitted::default()),
        }
    }

    fn tell(&self, told: Told, fact: Fact) {
        let Ok(mut admitted) = self.admitted.lock() else {
            return;
        };
        let told_of_turn = !matches!(told, Told::OfNoTurn);
        let otherwise = || match told_of_turn {
            true => Run::of_work("turn"),
            false => Run::here(),
        };
        let (event, fact, run) = match told {
            Told::Admitted {
                conversation,
                execution,
                event,
            } => {
                let run = Run::of_work("turn");
                admitted.remember(&conversation, &execution, run.clone());
                (Some(event), fact, Some(run))
            }
            Told::Ended {
                conversation,
                execution,
                event,
            } => {
                let run = admitted.run_of(&conversation, &execution);
                admitted.forget(&conversation, &execution);
                (Some(event), fact, run)
            }
            Told::Finished {
                execution,
                outcome,
                cause,
                unix_ms,
            } => match admitted.finished(&execution) {
                Some((conversation, run)) => (
                    Some(turn_ended(
                        &conversation,
                        &execution,
                        outcome,
                        cause,
                        unix_ms,
                    )),
                    fact.id("conversation", &conversation),
                    Some(run),
                ),
                None => (None, fact, None),
            },
            Told::Passed {
                conversation,
                execution,
                event,
            } => {
                let run = admitted.run_of(&conversation, &execution);
                (event, fact, run)
            }
            Told::During { execution } => match admitted.running_or_ended(&execution) {
                Some((conversation, run)) => {
                    (None, fact.id("conversation", &conversation), Some(run))
                }
                None => (None, fact, None),
            },
            Told::OfNoTurn => (None, fact, None),
        };
        drop(admitted);
        run.unwrap_or_else(otherwise).raise(fact);
        if let Some(event) = event.filter(|_| self.telemetry.keeps_spans()) {
            self.telemetry.emit(event);
        }
    }
}

impl ExecutionAudit for ObservedExecutionAudit {
    fn record(&self, record: ExecutionAuditRecord) -> AgentFuture<'_, ()> {
        let told = told(&record, self.clock.unix_milliseconds());
        Box::pin(async move {
            self.audit.record(record).await?;
            if let Some((told, fact)) = told {
                self.tell(told, fact);
            }
            Ok(())
        })
    }
}

/// What a record tells, before the conversation of a finished turn is known.
enum Told {
    Admitted {
        conversation: String,
        execution: String,
        event: Event,
    },
    Ended {
        conversation: String,
        execution: String,
        event: Event,
    },
    Finished {
        execution: String,
        outcome: &'static str,
        cause: &'static str,
        unix_ms: u64,
    },
    Passed {
        conversation: String,
        execution: String,
        event: Option<Event>,
    },
    During {
        execution: String,
    },
    OfNoTurn,
}

fn told(record: &ExecutionAuditRecord, unix_ms: u64) -> Option<(Told, Fact)> {
    let turn = |name, conversation: &str, execution: &str| {
        Fact::new(name)
            .id("conversation", conversation)
            .id("turn", &told_id(execution))
    };
    let during = |execution: &ExecutionId, fact: Fact| {
        let execution = execution.as_str().to_owned();
        let fact = fact.id("turn", &told_id(&execution));
        Some((Told::During { execution }, fact))
    };
    match record {
        ExecutionAuditRecord::QueueAdmitted(record) => {
            let conversation = record.session_id().as_str();
            let execution = record.execution_id().as_str();
            let event = turn_point(conversation, execution, "nessa.turn.admitted", unix_ms)
                .attr("nessa.turn.mode", submission_mode(record.mode()))
                .attr_some(
                    "nessa.turn.approval_mode",
                    record.approval_mode().map(|mode| mode.as_str()),
                )
                .attr_some(
                    "nessa.turn.effort",
                    record
                        .effort_level()
                        .map(|effort| effort.as_str().to_owned()),
                );
            let event = match record.model() {
                Some(model) => event
                    .attr("gen_ai.provider.name", model.name().to_owned())
                    .attr("gen_ai.request.model", model.model_id().to_owned()),
                None => event,
            };
            let told = Told::Admitted {
                conversation: conversation.to_owned(),
                execution: execution.to_owned(),
                event,
            };
            let fact = turn("turn.admitted", conversation, execution)
                .word("mode", submission_mode(record.mode()));
            Some((told, fact))
        }
        ExecutionAuditRecord::QueueSettled(record) => {
            let conversation = record.session_id().as_str();
            let execution = record.execution_id().as_str();
            let cause = scheduling_cause(record.cause());
            let name = match record.after() {
                InvocationStage::Queued => return None,
                InvocationStage::Running => "turn.dispatched",
                InvocationStage::Injected => "turn.joined_running_one",
                InvocationStage::Settled => "turn.failed",
                InvocationStage::Cancelled => "turn.cancelled",
            };
            let fact = turn(name, conversation, execution).word("cause", cause);
            let told = match record.after() {
                InvocationStage::Queued | InvocationStage::Running => Told::Passed {
                    conversation: conversation.to_owned(),
                    execution: execution.to_owned(),
                    event: Some(
                        turn_point(conversation, execution, "nessa.turn.dispatched", unix_ms)
                            .attr("nessa.turn.cause", cause),
                    ),
                },
                stage @ (InvocationStage::Injected
                | InvocationStage::Settled
                | InvocationStage::Cancelled) => Told::Ended {
                    conversation: conversation.to_owned(),
                    execution: execution.to_owned(),
                    event: turn_ended(
                        conversation,
                        execution,
                        invocation_stage(stage),
                        cause,
                        unix_ms,
                    ),
                },
            };
            Some((told, fact))
        }
        ExecutionAuditRecord::SteeringAcknowledged(record) => {
            let conversation = record.session_id().as_str();
            let execution = record.execution_id().as_str();
            let told = Told::Passed {
                conversation: conversation.to_owned(),
                execution: execution.to_owned(),
                event: None,
            };
            let fact = turn("turn.joined_running_one", conversation, execution)
                .id("running", &told_id(record.target().as_str()));
            Some((told, fact))
        }
        ExecutionAuditRecord::Finished(finish) => {
            let execution = finish.execution_id().as_str();
            let (outcome, cause, fact) = match finish.result() {
                Ok(outcome) => (
                    execution_outcome(outcome),
                    "finished",
                    match outcome {
                        ExecutionOutcome::Cancelled => {
                            Fact::new("turn.stopped").word("cause", "cancelled")
                        }
                        ExecutionOutcome::Completed
                        | ExecutionOutcome::OutputLimit
                        | ExecutionOutcome::RequestLimit
                        | ExecutionOutcome::Refused => {
                            Fact::new("turn.finished").word("outcome", execution_outcome(outcome))
                        }
                    },
                ),
                Err(reason) => (
                    "failed",
                    cancellation_reason(reason),
                    Fact::new(cut_short(reason.view())).word("cause", cancellation_reason(reason)),
                ),
            };
            let told = Told::Finished {
                execution: execution.to_owned(),
                outcome,
                cause,
                unix_ms,
            };
            Some((told, fact.id("turn", &told_id(execution))))
        }
        ExecutionAuditRecord::TurnResumed(record) => {
            let conversation = record.session_id().as_str();
            let execution = record.execution_id().as_str();
            let cause = scheduling_cause(record.cause());
            let (event, fact) = match record.resumption() {
                TurnResumption::Continued { successor } => (
                    Some(turn_resumed(
                        conversation,
                        execution,
                        successor.as_str(),
                        cause,
                        unix_ms,
                    )),
                    turn("turn.resumed", conversation, execution)
                        .id("next", &told_id(successor.as_str())),
                ),
                TurnResumption::Exhausted => (
                    None,
                    turn("turn.left_ended", conversation, execution).word("reason", "exhausted"),
                ),
                TurnResumption::Declined => (
                    None,
                    turn("turn.left_ended", conversation, execution).word("reason", "declined"),
                ),
            };
            let told = Told::Passed {
                conversation: conversation.to_owned(),
                execution: execution.to_owned(),
                event,
            };
            Some((told, fact.word("cause", cause)))
        }
        ExecutionAuditRecord::Attachment(record) => {
            let name = match record.after() {
                AttachmentAuditStage::Absent => "conversation.agent_start_dropped",
                AttachmentAuditStage::Waiting => return None,
                AttachmentAuditStage::Starting => "conversation.agent_starting",
                AttachmentAuditStage::ContextPublished | AttachmentAuditStage::Attached => {
                    "conversation.agent_started"
                }
                AttachmentAuditStage::Failed => "conversation.agent_start_failed",
            };
            let fact = Fact::new(name).id("conversation", record.session_id().as_str());
            Some((
                Told::OfNoTurn,
                fact.word("cause", start_cause(record.cause())),
            ))
        }
        ExecutionAuditRecord::Answered(record) => during(
            record.resolution().request().execution_id(),
            ask_answered(record),
        ),
        ExecutionAuditRecord::Cancelled(record) => {
            during(record.request().execution_id(), ask_withdrawn(record))
        }
        ExecutionAuditRecord::ReviewDeclined(record) => {
            during(record.execution_id(), ask_not_shown(record))
        }
        ExecutionAuditRecord::QuestionAnswered(record) => {
            during(record.execution_id(), question_answered(record))
        }
        ExecutionAuditRecord::QuestionRefused(record) => {
            during(record.execution_id(), question_not_shown(record))
        }
        ExecutionAuditRecord::LateProviderResult(record) => {
            during(record.execution_id(), late_result(record))
        }
        ExecutionAuditRecord::SessionClosed(record) => match record.closure().execution_id() {
            Some(execution) => during(execution, agent_closed(record)),
            None => Some((Told::OfNoTurn, agent_closed(record))),
        },
        ExecutionAuditRecord::QueueReordered(record) => {
            Some((Told::OfNoTurn, queue_reordered(record)))
        }
        ExecutionAuditRecord::EffortLevelChanged(_) => None,
        ExecutionAuditRecord::ConfigurationControlled(record) => {
            configuration_changed(record).map(|fact| (Told::OfNoTurn, fact))
        }
        ExecutionAuditRecord::NativeHooksLaunch(record) => Some((Told::OfNoTurn, launched(record))),
        ExecutionAuditRecord::UntestedVersionLaunch(record) => {
            Some((Told::OfNoTurn, untested_version(record)))
        }
    }
}

fn cut_short(reason: PermissionCancellationReasonView<'_>) -> &'static str {
    match reason {
        PermissionCancellationReasonView::SessionFailed
        | PermissionCancellationReasonView::ExecutionFailed
        | PermissionCancellationReasonView::DeadlineExceeded => "turn.failed",
        PermissionCancellationReasonView::ProviderWithdrawal
        | PermissionCancellationReasonView::SessionClosed
        | PermissionCancellationReasonView::ExecutionFinished
        | PermissionCancellationReasonView::EventConsumerDropped
        | PermissionCancellationReasonView::SessionHandlesDropped
        | PermissionCancellationReasonView::PolicyRefusal
        | PermissionCancellationReasonView::Custom(_) => "turn.stopped",
    }
}

fn start_cause(cause: AttachmentAuditCause) -> &'static str {
    match cause {
        AttachmentAuditCause::Started(AttachmentCause::Initial) => "initial",
        AttachmentAuditCause::Started(AttachmentCause::Reopen) => "reopen",
        AttachmentAuditCause::Started(AttachmentCause::AutomaticRecovery) => "automatic_recovery",
        AttachmentAuditCause::AuthorizationAbandoned => "abandoned",
        AttachmentAuditCause::Closed => "closed",
        AttachmentAuditCause::Published => "published",
        AttachmentAuditCause::Failed => "failed",
    }
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../../tests/conversation/observed_audit.rs"]
mod tests;

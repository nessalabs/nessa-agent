use crate::records;
use crate::tool_uis::{McpToolUis, NoMcpToolUis};
use crate::view_of::{IntoView, ViewOf};
use nessa_agent_launch::protocol::{
    BudgetPeriodKind, BudgetScopeKind, PayerKind, TurnFactsRecord, TurnOutcomeRecord,
};
use nessa_protocol::conversation::domain::{
    ConversationApprovalMode, ConversationId, LATEST_TIME_MS,
};
use nessa_protocol::conversation::nudge;
use nessa_protocol::conversation::plan::{
    checked, finished, ConversationAgentPlan, ConversationPlanStep,
};
use nessa_protocol::conversation::view::{
    ConversationAnswerOption, ConversationApprovalModeChangeView, ConversationArtifact,
    ConversationArtifactAsk, ConversationAsked, ConversationBound, ConversationBudgetExhausted,
    ConversationBudgetPeriod, ConversationBudgetScope, ConversationCapabilities,
    ConversationEarlier, ConversationHandoffKind, ConversationLeaseCause, ConversationLeaseCleanup,
    ConversationLeaseEnvironment, ConversationLeaseRefusal, ConversationLeaseSandbox,
    ConversationLeaseState, ConversationLeaseView, ConversationLifecycle,
    ConversationLifecyclePhase, ConversationMcpTool, ConversationMessage,
    ConversationMessageStatus, ConversationModelChangeEffect, ConversationModelChangeView,
    ConversationPart, ConversationPartPosition, ConversationPending, ConversationPendingMode,
    ConversationPermission, ConversationPermissionAsk, ConversationPermissionDeadline,
    ConversationPermissionOption, ConversationPermissionOptionEffect, ConversationPermissionOrigin,
    ConversationPoint, ConversationQuestion, ConversationQuestionEntry, ConversationReviewEntry,
    ConversationReviewKind, ConversationRuntime, ConversationSelectionView, ConversationTool,
    ConversationToolChange, ConversationToolStep, ConversationTranscriptState,
    ConversationUnreadable, ConversationUsageLimit, ConversationUsageLimitProvider,
    ConversationUsageLimitRecovery, ConversationView, NativeHooksChoice,
    MAX_STRUCTURED_CONTENT_BYTES, MAX_TOOL_CHANGES, MAX_TOOL_CHANGE_PATH_BYTES,
    MAX_TOOL_CHANGE_SIDE_BYTES, MAX_TOOL_STEPS,
};
use nessa_sdk::application::agent_execution::permissions::{
    is_remember_option, ApprovalRuleReference, CancellationOrigin, DeclinedReview,
    PermissionCancellation,
};
use nessa_sdk::application::agent_execution::{
    agents::{owed_turn_ids, resumed_request, AgentError, UsageLimit, UsageLimitRecovery},
    executions::{ExecutionEvent, ExecutionUpdate, SubmissionMode},
    sessions::{
        CommittedSession, CommittedStatus, CurrentLease, CurrentLeaseState, InvocationRecord,
        LeaseRecord, PlanRecord, SessionSnapshot,
    },
};
use nessa_sdk::domain::agent_execution::leases::{
    EnvironmentRef, LeaseCleanup, LeaseEndCause, LeasePhase, LeaseRefusal, LeaseRevision,
    SandboxProfile,
};
// The schema's bound on `ConversationTool.input` is the SDK's bound on the
// input an agent reports. A review's input past it is left off the tool row;
// the review still offers all of it.
use nessa_sdk::domain::agent_execution::prompts::MessageSender;
use nessa_sdk::domain::agent_execution::tools::{McpTool, MAX_TOOL_INPUT_BYTES};
use nessa_sdk::domain::agent_execution::{
    executions::{
        ExecutionId, ExecutionOutcome, InvocationStage, MessageChunk, MessageKind, Resumption,
    },
    permissions::{
        PendingQuestion, PendingReview, PermissionCancellationReasonView, PermissionEffect,
        PermissionReviewDeadline, PermissionScope, PermissionStateView, RefusalOutcome,
        ReviewDecline, ReviewDeclineId, ReviewDeclineReason, ReviewDeclineStage,
    },
    questions::{AnswerShape, MAX_OPEN_QUESTIONS},
    tools::{ToolContentView, ToolKind, ToolStatus},
};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};
use uuid::Uuid;

const MAX_MESSAGES: usize = 24;
pub const MAX_TEXT: usize = 8192;
/// The most tool calls one view lists, as the schema allows. A view with
/// more lets its oldest turns go, to be read as earlier turns.
pub const MAX_VIEW_TOOLS: usize = 128;
/// What a tool's output reads as once a view gave it up for room.
const OUTPUT_CUT: &str = "[Output truncated]";
/// Most published files the view lists: the newest record of each name, the
/// newest names, in the order those records were made.
pub const MAX_VIEW_ARTIFACTS: usize = 64;
/// Most notes the view lists: the newest, in the order they were left.
pub const MAX_VIEW_NOTES: usize = 64;
/// Most handoffs the view lists: as many as a conversation keeps.
pub const MAX_VIEW_HANDOFFS: usize =
    nessa_sdk::application::agent_execution::sessions::HandoffRecord::MAX_PER_CONVERSATION;
pub use nessa_protocol::conversation::view::MAX_VIEW_BYTES;
pub use nessa_protocol::product::generated::{
    MAX_LISTED_REVIEWS, MAX_REVIEW_ENTRY_TOOL_NAME_BYTES,
};
/// The most one review entry takes of a view, encoded, with the comma that
/// separates it from the next.
pub const MAX_REVIEW_ENTRY_BYTES: usize = 160;
/// What the most reviews a view can list take of it. A bounded view gives up
/// everything else before any of them, and never gives one up, so this
/// leaves the rest of the view most of its budget.
pub const MAX_REVIEW_LIST_BYTES: usize = MAX_LISTED_REVIEWS * MAX_REVIEW_ENTRY_BYTES;
pub use nessa_protocol::product::generated::MAX_QUESTION_ENTRY_MESSAGE_BYTES;
/// The most one question entry takes of a view, encoded, with its comma.
pub const MAX_QUESTION_ENTRY_BYTES: usize = 112;
/// What the most questions a view can list take of it: the SDK holds no
/// more than [`MAX_OPEN_QUESTIONS`] open at once.
pub const MAX_QUESTION_LIST_BYTES: usize = MAX_OPEN_QUESTIONS * MAX_QUESTION_ENTRY_BYTES;
/// The room a bounded view keeps for every review and question it lists,
/// which it never gives up.
pub const MAX_INTERACTION_LIST_BYTES: usize = MAX_REVIEW_LIST_BYTES + MAX_QUESTION_LIST_BYTES;
const _: () = assert!(MAX_INTERACTION_LIST_BYTES <= MAX_VIEW_BYTES * 2 / 5);
const REQUIRED_WORK_FAILURE: &str = "The turn could not complete all required work.";
const PROVIDER_FAILURE_PREFIX: &str = "The agent provider reported an error: ";

/// The conversation's latest lease as the view shows it: what the records
/// fold into, never more. An unreadable lease claims nothing, not even the
/// revision before it, which the fold keeps for itself.
pub fn lease_view(current: &CurrentLease) -> ConversationLeaseView {
    let mut view = ConversationLeaseView {
        state: ConversationLeaseState::Unreadable,
        // Only a lease this build can read says which revision it is; the
        // fold keeps the one before an unreadable lease for itself.
        revision: None,
        environment: None,
        host: None,
        sandbox: None,
        cause: None,
        cleanup: None,
        refusal: None,
        dropped_events: 0,
        commands: None,
    };
    let terms = match current.state() {
        CurrentLeaseState::Unreadable { .. } => return view,
        CurrentLeaseState::Refused { refusal, .. } => {
            view.state = ConversationLeaseState::Refused;
            view.refusal = Some(match refusal {
                LeaseRefusal::SandboxUnavailable => ConversationLeaseRefusal::SandboxUnavailable,
                LeaseRefusal::EnvironmentUnreachable => {
                    ConversationLeaseRefusal::EnvironmentUnreachable
                }
                LeaseRefusal::EnvironmentVersionMismatch => {
                    ConversationLeaseRefusal::EnvironmentVersionMismatch
                }
                LeaseRefusal::EnvironmentBusy => ConversationLeaseRefusal::EnvironmentBusy,
                // Not granted there is, to a person, the environment not
                // running this agent for this gateway: the product contract
                // has no spelling of its own for it.
                LeaseRefusal::AgentUnavailable | LeaseRefusal::EnvironmentNotGranted => {
                    ConversationLeaseRefusal::AgentUnavailable
                }
                LeaseRefusal::EnvironmentPlatformUnsupported => {
                    ConversationLeaseRefusal::EnvironmentPlatformUnsupported
                }
                LeaseRefusal::EnvironmentInstallFailed => {
                    ConversationLeaseRefusal::EnvironmentInstallFailed
                }
            });
            current.records().first().and_then(|record| match record {
                LeaseRecord::Refused { terms, .. } => Some(terms),
                _ => None,
            })
        }
        CurrentLeaseState::Held(lease) => {
            view.dropped_events = lease.dropped_events();
            view.commands = u64::try_from(lease.commands().len())
                .ok()
                .filter(|live| *live > 0);
            let (state, cause, cleanup) = match lease.phase() {
                LeasePhase::Live => (ConversationLeaseState::Live, None, None),
                LeasePhase::Ending { cause } => (ConversationLeaseState::Ending, Some(cause), None),
                LeasePhase::Ended { cause, cleanup } => {
                    (ConversationLeaseState::Ended, Some(cause), Some(cleanup))
                }
                LeasePhase::Interrupted {
                    cause,
                    late_cleanup,
                } => (
                    ConversationLeaseState::Interrupted,
                    Some(cause),
                    late_cleanup,
                ),
            };
            view.state = state;
            view.cause = cause.map(|cause| match cause {
                LeaseEndCause::Stopped => ConversationLeaseCause::Stopped,
                LeaseEndCause::Closed => ConversationLeaseCause::Closed,
                LeaseEndCause::Revoked => ConversationLeaseCause::Revoked,
                LeaseEndCause::Expired => ConversationLeaseCause::Expired,
                LeaseEndCause::Lost => ConversationLeaseCause::Lost,
                LeaseEndCause::Idle => ConversationLeaseCause::Idle,
            });
            view.cleanup = cleanup.map(|cleanup| match cleanup {
                LeaseCleanup::Confirmed { forced: false } => ConversationLeaseCleanup::Confirmed,
                LeaseCleanup::Confirmed { forced: true } => ConversationLeaseCleanup::Forced,
                LeaseCleanup::NotHeld => ConversationLeaseCleanup::NotHeld,
            });
            Some(lease.terms())
        }
    };
    view.revision = current.revision().map(LeaseRevision::get);
    if let Some(terms) = terms {
        view.environment = Some(match &terms.environment {
            EnvironmentRef::Here => ConversationLeaseEnvironment::Here,
            EnvironmentRef::Boat => ConversationLeaseEnvironment::Boat,
            EnvironmentRef::Ssh(host) => {
                view.host = Some(host.as_str().to_owned());
                ConversationLeaseEnvironment::Ssh
            }
            EnvironmentRef::Peer(peer) => {
                view.host = Some(peer.name());
                ConversationLeaseEnvironment::Peer
            }
            EnvironmentRef::OrgSandbox => ConversationLeaseEnvironment::OrgSandbox,
        });
        view.sandbox = Some(match terms.sandbox {
            SandboxProfile::HarnessDefault => ConversationLeaseSandbox::HarnessDefault,
            SandboxProfile::None => ConversationLeaseSandbox::None,
        });
    }
    view
}

/// `restarted` is an execution that was already unfinished when this
/// projection first accepted history, and that this process has not run.
/// A result is that result even then.
/// `a_restored_turn_takes_its_result_without_being_passed_as_active`.
/// How a turn ended is its ending edge ([`InvocationRecord::ending`]), never
/// a later decision about its owed work.
/// `an_injected_or_cancelled_turn_keeps_that_status`,
/// `a_failed_turn_the_host_stops_resuming_stays_failed`.
/// A missing result is otherwise still running: the turn was admitted here
/// and is between being saved and being active, or between leaving active
/// and its result being committed.
/// `a_turn_admitted_after_open_stays_running_until_its_result`.
fn record_status(record: &InvocationRecord, restarted: bool) -> ConversationMessageStatus {
    let ending = record.ending().map(|event| event.stage);
    let closed = record
        .scheduling
        .last()
        .is_some_and(|event| event.stage == InvocationStage::Cancelled);
    match (&record.result, ending) {
        (Some(Ok(value)), _) => outcome(*value),
        (Some(Err(_)), Some(InvocationStage::Cancelled)) => ConversationMessageStatus::Cancelled,
        (Some(Err(_)), _) => ConversationMessageStatus::Failed,
        (None, Some(InvocationStage::Injected)) => ConversationMessageStatus::Injected,
        (None, Some(InvocationStage::Cancelled)) => ConversationMessageStatus::Cancelled,
        (None, Some(InvocationStage::Settled)) if closed => ConversationMessageStatus::Failed,
        (None, _) if restarted => ConversationMessageStatus::Unresolved,
        (None, _) => ConversationMessageStatus::Running,
    }
}

/// Unfinished executions in `snapshot` that this replacement is not running.
fn unfinished_not_live(snapshot: &SessionSnapshot, live_here: &HashSet<String>) -> HashSet<String> {
    snapshot
        .invocations
        .iter()
        .filter(|record| {
            record.result.is_none() && !live_here.contains(record.request.execution_id.as_str())
        })
        .map(|record| record.request.execution_id.as_str().to_owned())
        .collect()
}

/// A view's place in the committed history ([`Projection::committed_cursor`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommittedCursor {
    /// The stored history's incarnation; positions compare only within one.
    pub incarnation: String,
    /// The committed position the view was folded through.
    pub position: u64,
    /// The history's head as that read observed it.
    pub observed_head: u64,
    /// How far the read this view last answered downloaded: at least
    /// `position` when that read replaced the view, less when it was behind
    /// the view and refused. A reader of a stale view compares it, not
    /// `position`, to tell a read that got further from one that got nowhere.
    pub read_through: u64,
}

/// Stored semantic facts are changed through their projection-owned operations.
/// External callers can inspect the immutable view but cannot revise it directly.
///
/// ```compile_fail
/// use nessa_protocol::conversation::projection::Projection;
/// use nessa_protocol::conversation::view::ConversationCapabilities;
/// let mut projection = Projection::new("conversation".into(), ConversationCapabilities::read_only(), None);
/// projection.view.selection = None;
/// ```
pub struct Projection {
    view: ConversationView,
    turns: HashMap<String, u32>,
    epoch: Uuid,
    revision: u64,
    committed_position: Option<(String, u64, u64, u64)>,
    /// [`CommittedCursor::read_through`]: how far the last read offered in
    /// `committed_position`'s history downloaded, accepted or not.
    read_through: u64,
    resolved_permissions: HashSet<(String, String)>,
    /// Permission ids a request named in this execution, with the deadline
    /// that request published. A deadline notice is shown only when it repeats
    /// that deadline: one whose id is absent, whose request published no
    /// deadline, or whose outcome differs is ignored. A deadline cancellation
    /// must decide as it in full, not only share its outcome.
    requested_permissions: HashMap<(String, String), Option<PermissionReviewDeadline>>,
    /// Reviews cancelled for a reason other than their own deadline. Their
    /// deadline did not settle them, so a later notice is ignored.
    cancelled_otherwise: HashSet<(String, String)>,
    terminal_executions: HashSet<String>,
    /// The calls heard in each turn, by execution and clipped tool id, so a
    /// call's later updates find its part without scanning the turn's parts,
    /// and a call whose row was let go is not mistaken for a new one. A call
    /// goes in on its first report, even when the turn had no room left for
    /// its part, and an execution leaves when its parts do: cleared for a
    /// replayed record, or its message let go.
    tool_parts: HashMap<String, HashSet<String>>,
    /// The hooks choice each execution's tool events were saved with. One
    /// execution runs on one process start, so its events agree. `None`
    /// marks saved events that disagree: no choice can be shown for them.
    execution_hooks: HashMap<String, Option<bool>>,
    /// End-turn hook sentences waiting for the execution to be cancelled.
    /// A finish that is not a cancel drops them: the provider completed the
    /// turn, so the sentence must not say the hook stopped it.
    pending_hook_stops: HashMap<String, Vec<(String, String)>>,
    /// The execution this replacement was told is active. It is who may be
    /// offered an interaction. It does not, by itself, decide that every
    /// other unfinished record was interrupted.
    live_here: HashSet<String>,
    /// Unfinished executions present when this projection first accepted a
    /// snapshot, except any this process has since run. A record admitted
    /// later is absent, so a read while it is saved but not active — or no
    /// longer active, before its result is committed — stays running.
    /// `a_turn_admitted_after_open_stays_running_until_its_result`.
    unfinished_at_fold: HashSet<String>,
    /// Set once a snapshot has been accepted. Until then the next
    /// replacement is that first acceptance, and its unfinished records are
    /// restarts. `the_first_snapshot_folded_into_an_empty_projection_is_a_restart`.
    history_accepted: bool,
    /// Where an MCP call's UI is looked up when the view is read.
    tool_uis: Arc<dyn McpToolUis>,
    /// The event offsets of each execution that a steering message was
    /// injected at, by target execution. Streamed text joins the part before
    /// it only when no steering message falls between the two, so the person's
    /// message stays where it was sent. Read from the whole history before any
    /// record is projected: a steering record comes after the turn it steers.
    steering_points: HashMap<String, Vec<usize>>,
    /// Where each call's row is in the view's tools, by execution and
    /// clipped tool id, so a call's later updates find it without a scan.
    /// Rows only leave with their message, and the map is rebuilt then.
    tool_rows: HashMap<(String, String), usize>,
    /// The plan the conversation's history holds ([`SessionSnapshot::plan`]),
    /// as `update_plan` recorded it. Read into [`ConversationView::plan`]
    /// when the view is read; the projection never makes one.
    plan: Option<SavedPlan>,
    turn_plans: HashMap<String, TurnPlan>,
    /// Each turn's budget refusal, as the leader recorded it on the turn
    /// ([`SessionSnapshot::turn_outcomes`]), by execution id.
    budget_refusals: HashMap<String, ConversationBudgetExhausted>,
    /// The turns folded here that the person started ([`starts_turn`]), read
    /// from their records, which the view's messages do not carry.
    person_turns: HashSet<String>,
}

#[derive(Clone, Debug)]
struct SavedPlan {
    execution_id: String,
    sequence: u64,
    steps: Vec<ConversationPlanStep>,
    /// A turn the person started came after the plan's own. Kept here, not
    /// read off the listed turns alone, which may have let that turn go.
    superseded: bool,
}

#[derive(Clone, Debug)]
struct TurnPlan {
    sequence: u64,
    steps: Vec<ConversationPlanStep>,
}

fn plan_steps(record: &PlanRecord) -> Option<Vec<ConversationPlanStep>> {
    let value = serde_json::from_str::<serde_json::Value>(record.steps.as_str()).ok()?;
    checked(serde_json::json!({ "steps": value })).ok()
}

fn listed_plans(
    turn_plans: &HashMap<String, TurnPlan>,
    messages: &[ConversationMessage],
) -> Vec<ConversationAgentPlan> {
    messages
        .iter()
        .filter_map(|message| {
            let plan = turn_plans.get(&message.execution_id)?;
            Some(ConversationAgentPlan {
                version: format!("{}/{}", message.execution_id, plan.sequence),
                execution_id: message.execution_id.clone(),
                steps: plan.steps.clone(),
                running: matches!(
                    message.status,
                    ConversationMessageStatus::Running | ConversationMessageStatus::Queued
                ),
            })
        })
        .collect()
}

fn turn_plans(snapshot: &SessionSnapshot) -> HashMap<String, TurnPlan> {
    snapshot
        .earlier_plans
        .iter()
        .chain(snapshot.plan.as_ref())
        .filter_map(|record| {
            let steps = plan_steps(record).filter(|steps| !steps.is_empty())?;
            Some((
                record.turn.as_str().to_owned(),
                TurnPlan {
                    sequence: record.sequence,
                    steps,
                },
            ))
        })
        .collect()
}

/// The history's plan, with whether a turn the person started came after
/// its own: the turns are read from the newest back to the plan's, and
/// stop at the first such turn.
fn saved_plan(snapshot: &SessionSnapshot) -> Option<SavedPlan> {
    let record = snapshot.plan.as_ref()?;
    let steps = plan_steps(record)?;
    let superseded = snapshot
        .invocations
        .iter()
        .rev()
        .take_while(|invocation| invocation.request.execution_id != record.turn)
        .any(starts_turn);
    Some(SavedPlan {
        execution_id: record.turn.as_str().to_owned(),
        sequence: record.sequence,
        steps,
        superseded,
    })
}

/// A turn the person started, themselves or through an app on their behalf:
/// not Nessa's own continuation, not another agent's message, not a steering
/// message into a running turn, and not a turn sent again.
fn starts_turn(record: &InvocationRecord) -> bool {
    matches!(
        record.request.user_message.sender(),
        MessageSender::Person | MessageSender::App(_)
    ) && record.resumed_from.is_none()
        && !record
            .scheduling
            .iter()
            .any(|event| event.stage == InvocationStage::Injected && event.target.is_some())
}
pub fn clipped(value: &str, bytes: usize) -> String {
    let mut end = value.len().min(bytes);
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    value[..end].to_owned()
}
/// The execution a steering record targets, and at which of its event
/// offsets. Both are saved at admission, before the record is injected: text
/// streamed in between must already split there. A steer never injected
/// leaves a split that joins nothing apart.
fn steering_point(record: &InvocationRecord) -> Option<(&str, usize)> {
    let target = record
        .scheduling
        .iter()
        .find_map(|event| event.target.as_ref())?;
    Some((target.as_str(), record.target_event_offset?))
}
/// Where an injected record's reply is: the turn it joined and that turn's
/// event count when the steer was admitted. Only an injected record has one,
/// and it always has both, so the view's three fields (`injected`,
/// `steeringTarget`, `steeringOffset`) are decided here together. A steer
/// that never joined a turn (it fell back to a turn of its own, or still
/// waits) keeps its own status and names no target, though its offset was
/// saved at admission. Admission saves the offset with every target, so an
/// injected record without one is not written; were one read, its reply is
/// placed from the start of the turn it joined.
fn injected_place(record: &InvocationRecord, restarted: bool) -> Option<(&str, usize)> {
    if record_status(record, restarted) != ConversationMessageStatus::Injected {
        return None;
    }
    let target = record.ending()?.target.as_ref()?;
    Some((target.as_str(), record.target_event_offset.unwrap_or(0)))
}
/// The rows that leave the window when the message at `index` does, oldest
/// first: the message, and every listed message that joined its turn. A
/// joined message's ending is the turn it joined (MIDTURN-003), and its reply
/// is placed inside that turn, so the window lists the two together or
/// neither: a joined message kept without its turn reads as never ending
/// (MIDTURN-008).
fn leaving_together(messages: &[ConversationMessage], index: usize) -> Vec<usize> {
    let host = messages[index].execution_id.as_str();
    messages
        .iter()
        .enumerate()
        .filter(|(at, message)| *at == index || message.steering_target.as_deref() == Some(host))
        .map(|(at, _)| at)
        .collect()
}
/// The oldest row the window may give up: not one that `stays`, nor one that
/// joined a turn that stays, since the two leave together. The running turn
/// stays: it is what a person stops by its id
/// (`the_running_turn_stays_listed_past_the_recent_message_window`).
fn oldest_leaving(
    messages: &[ConversationMessage],
    stays: impl Fn(&ConversationMessage) -> bool,
) -> Option<usize> {
    messages.iter().position(|message| {
        !stays(message)
            && !message.steering_target.as_deref().is_some_and(|target| {
                messages
                    .iter()
                    .any(|listed| listed.execution_id == target && stays(listed))
            })
    })
}
/// The rows the window gives up next: the oldest that may go with what
/// joined it, or when every row stays (the running turn and what joined it
/// fill the window), the oldest row that joined it alone, so the turn a
/// person stops stays listed.
fn giving_up(
    messages: &[ConversationMessage],
    stays: impl Fn(&ConversationMessage) -> bool,
) -> Vec<usize> {
    if let Some(oldest) = oldest_leaving(messages, stays) {
        return leaving_together(messages, oldest);
    }
    messages
        .iter()
        .position(|message| message.steering_target.is_some())
        .or((!messages.is_empty()).then_some(0))
        .into_iter()
        .collect()
}
/// Listed messages whose joined turn the window does not list, oldest first:
/// after a fold, those that joined a turn older than the records folded in.
fn strays(messages: &[ConversationMessage]) -> Vec<usize> {
    messages
        .iter()
        .enumerate()
        .filter(|(_, message)| {
            message
                .steering_target
                .as_deref()
                .is_some_and(|target| !messages.iter().any(|listed| listed.execution_id == target))
        })
        .map(|(at, _)| at)
        .collect()
}
/// Removes `rows` (oldest first) from `view`, calling `gone` with each row as
/// it leaves. Rows that start the list are read again as earlier turns; any
/// other leaves a gap.
fn cut_rows(
    view: &mut ConversationView,
    rows: &[usize],
    mut gone: impl FnMut(&mut ConversationView, ConversationMessage),
) {
    for (n, at) in rows.iter().enumerate() {
        if *at == n {
            view.earlier = true;
        } else {
            view.truncated = true;
        }
    }
    for at in rows.iter().rev() {
        let message = view.messages.remove(*at);
        gone(view, message);
    }
}
/// Every steering point in `records`, by target execution.
fn steering_points(records: &[InvocationRecord]) -> HashMap<String, Vec<usize>> {
    let mut points: HashMap<String, Vec<usize>> = HashMap::new();
    for (target, offset) in records.iter().filter_map(steering_point) {
        points.entry(target.to_owned()).or_default().push(offset);
    }
    points
}
fn outcome(value: ExecutionOutcome) -> ConversationMessageStatus {
    match value {
        ExecutionOutcome::Completed => ConversationMessageStatus::Completed,
        ExecutionOutcome::Cancelled => ConversationMessageStatus::Cancelled,
        ExecutionOutcome::OutputLimit
        | ExecutionOutcome::RequestLimit
        | ExecutionOutcome::Refused => ConversationMessageStatus::Failed,
    }
}
fn permission_deadline(
    deadline: &PermissionReviewDeadline,
    holding: bool,
) -> Option<ConversationPermissionDeadline> {
    // A restored deadline is a record of what was promised, not a promise this
    // process will keep. `holding` is a review this process's worker is still
    // waiting on: storage cannot record that, so the live read says so and
    // the card counts down. Any other unarmed deadline stays off the card.
    // `a_saved_deadline_counts_down_while_this_process_holds_the_review`.
    if !deadline.armed() && !holding {
        return None;
    }
    Some(ConversationPermissionDeadline {
        wait_ms: nessa_sdk::domain::agent_execution::permissions::wait_ms(deadline.wait()),
        due_at_ms: deadline.due_at_ms()?,
        effect: ConversationPermissionOptionEffect::view_of(deadline.effect()),
        reason: deadline.reason().to_owned(),
        stops_turn: deadline.stops_turn(),
    })
}
fn deadline_notice(effect: PermissionEffect, reason: &str) -> String {
    let verb = match effect {
        PermissionEffect::Allow => "Allowed automatically",
        PermissionEffect::Deny => "Denied automatically",
    };
    format!("{verb}: {reason}")
}
fn decline_reason(reason: ReviewDeclineReason) -> &'static str {
    match reason {
        ReviewDeclineReason::ToolNotReviewable => "That tool is not reviewable here.",
        ReviewDeclineReason::UnreadableRequest => "The request could not be read safely.",
        ReviewDeclineReason::UnusableOptions => "The request offered no usable choices.",
    }
}

fn stopped_tool(name: Option<&str>) -> &str {
    name.unwrap_or("the requested tool")
}

/// The sentence for a configured stop. The rule and the tool come from the
/// event, not from the audit sink.
fn stopping_rule_notice(decline: &ReviewDecline, rule: &ApprovalRuleReference) -> String {
    let verb = match decline.outcome() {
        RefusalOutcome::EndTurn => "stopped this turn",
        // The decline requests the close. Cleanup can still be unconfirmed,
        // and this projection does not see that confirmation. The confirmed
        // transition is the session_closed audit, not this sentence.
        RefusalOutcome::CloseSession => "is closing the session",
        RefusalOutcome::Continue => "declined a tool review",
    };
    format!(
        "Nessa {verb} before {} ran because rule {} (revision {}) refused it. {}",
        stopped_tool(decline.declared()),
        rule.rule_id(),
        rule.revision(),
        decline_reason(decline.reason()),
    )
}

fn decline_notice(review: &DeclinedReview) -> String {
    if let Some(rule) = review.rule() {
        // The stop is published once, before the turn finishes. A later
        // delivery stage stays in the audit. The sentence keeps the rule.
        return stopping_rule_notice(review.decline(), rule);
    }
    let decline = review.decline();
    let target = decline
        .declared()
        .map(|tool| format!(" labeled {tool}"))
        .unwrap_or_default();
    let reason = match decline.reason() {
        ReviewDeclineReason::ToolNotReviewable => "that tool is not reviewable here",
        ReviewDeclineReason::UnreadableRequest => "the request could not be read safely",
        ReviewDeclineReason::UnusableOptions => "the request offered no usable choices",
    };
    let delivery = match review.stage() {
        ReviewDeclineStage::Selected => "Nessa has not confirmed writing the refusal to the agent.",
        ReviewDeclineStage::WriteConfirmed => "",
        ReviewDeclineStage::WriteUnconfirmed => {
            "Nessa could not confirm writing the refusal to the agent."
        }
        ReviewDeclineStage::WriteNotAttempted => {
            "Nessa did not attempt to write the refusal to the agent."
        }
    };
    let mut text = format!("Nessa declined a tool review{target} because {reason}.");
    if !delivery.is_empty() {
        text.push(' ');
        text.push_str(delivery);
    }
    text
}

/// A declined review. Its decimal is the decline id.
const REVIEW_NOTICE: &str = "review";
/// A hook that stopped the turn. Its decimal is the permission's, which is a
/// different identity from a review decline even when the text matches.
const HOOK_NOTICE: &str = "hook";
/// A deadline that settled its review. Its decimal is the permission's.
/// A declined review may use the same decimal; this kind keeps that sentence.
const DEADLINE_NOTICE: &str = "deadline";

fn same_notice(part: &ConversationPart, kind: &str, id: &str) -> bool {
    part.kind == "local_notice" && part.notice_kind == kind && part.notice_id == id
}

/// A hook that ended the turn or closed the session. Continue stays quiet
/// here: the turn is still running. An end-turn sentence is held until that
/// execution is cancelled, and dropped if it finishes any other way. A
/// review id that is not a notice id is skipped, because the client rejects
/// the whole view for one bad notice id. The notice is a hook notice, so a
/// declined review that already used the same decimal stays beside it.
fn hook_stop_notice(
    cancellation: &PermissionCancellation,
) -> Option<(String, String, RefusalOutcome)> {
    let PermissionStateView::Cancelled { reason } = cancellation.request().state() else {
        return None;
    };
    let PermissionCancellationReasonView::Custom(custom) = reason.view() else {
        return None;
    };
    let outcome = custom.hook_stop()?;
    let id = ReviewDeclineId::new(cancellation.request().id().as_str()).ok()?;
    let verb = match outcome {
        RefusalOutcome::EndTurn => "stopped this turn",
        RefusalOutcome::CloseSession => "closed the session",
        RefusalOutcome::Continue => return None,
    };
    let tool = cancellation.input().name.as_str();
    let tool = if tool.is_empty() {
        "the requested tool"
    } else {
        tool
    };
    Some((
        id.as_str().to_owned(),
        format!(
            "Nessa {verb} before {tool} ran because a hook refused it: {}.",
            custom.explanation()
        ),
        outcome,
    ))
}
// A provider report owns dispatched settlement. Before dispatch, the retained
// terminal result owns automatic-attachment failure, including its primary cause
// through queue audit/storage wrappers (startup_authentication tests).
fn authentication_refusal(record: &InvocationRecord) -> Option<&AgentError> {
    let mut error = match record.provider_report.as_ref() {
        Some(report) => report.provider_result()?.as_ref().err()?,
        None => record.result.as_ref()?.as_ref().err()?,
    };
    loop {
        match error {
            AgentError::AuthenticationRequired { .. } => return Some(error),
            AgentError::MultipleOperationFailures { first_error, .. } => error = first_error,
            AgentError::OperationAndCleanupFailure {
                operation_error, ..
            } => error = operation_error,
            AgentError::StorageAfterExecution {
                execution_result, ..
            } => {
                error = execution_result.as_ref().as_ref().err()?;
            }
            _ => return None,
        }
    }
}
/// A typed authentication refusal kept a separate cleanup or storage failure.
/// The view publishes this fact as `required_work_failed`; `error` still
/// carries the person-facing sentence and is not how a surface decides.
fn authentication_independent_failure(record: &InvocationRecord) -> bool {
    let Some(refusal) = authentication_refusal(record) else {
        return false;
    };
    let Some(final_error) = record
        .result
        .as_ref()
        .and_then(|result| result.as_ref().err())
    else {
        return false;
    };
    let report_error = record
        .provider_report
        .as_ref()
        .and_then(|report| report.clone().into_result().err());
    report_error.as_ref().is_some_and(|error| error != refusal) || refusal != final_error
}
fn turn_facts(
    facts: &nessa_sdk::domain::agent_execution::executions::HostTurnFacts,
) -> Option<nessa_protocol::conversation::view::ConversationTurnFacts> {
    let record = TurnFactsRecord::decode(facts.as_bytes())?;
    use nessa_protocol::conversation::view::{ConversationPayerKind, ConversationTurnFacts};
    Some(ConversationTurnFacts {
        initiator_id: record.initiator,
        owning_group_id: record.owning_team,
        payer_kind: match record.payer.kind {
            PayerKind::Team => ConversationPayerKind::Team,
            PayerKind::Organization => ConversationPayerKind::Organization,
        },
        payer_id: record.payer.group,
        payer_fallback: record.payer.fallback,
        profile_id: record.profile,
        profile_revision: record.profile_revision,
    })
}

/// The budget refusals the leader recorded on the history's turns. An
/// outcome this build cannot read is no refusal.
fn budget_refusals(snapshot: &SessionSnapshot) -> HashMap<String, ConversationBudgetExhausted> {
    snapshot
        .turn_outcomes
        .iter()
        .filter_map(|record| {
            let outcome = TurnOutcomeRecord::decode(record.outcome.as_bytes())?.budget_exhausted;
            Some((
                record.turn.as_str().to_owned(),
                ConversationBudgetExhausted {
                    scope: match outcome.scope {
                        BudgetScopeKind::Organization => ConversationBudgetScope::Organization,
                        BudgetScopeKind::Team => ConversationBudgetScope::Team,
                        BudgetScopeKind::Person => ConversationBudgetScope::Person,
                    },
                    period: match outcome.period {
                        BudgetPeriodKind::Day => ConversationBudgetPeriod::Day,
                        BudgetPeriodKind::Month => ConversationBudgetPeriod::Month,
                    },
                    period_end_ms: outcome.period_end_ms,
                },
            ))
        })
        .collect()
}

/// The saved usage limit. [`AgentError::usage_limit`] is the only walk of
/// nested operation failures. A provider report owns the settlement when one
/// was saved. Without one, that walk reads every position of an aggregate, so
/// a limit carried only as `subsequent_error` is still the card. A diagnostic
/// that merely mentions a limit is not one.
fn usage_limit_refusal(record: &InvocationRecord) -> Option<&UsageLimit> {
    let error = match record.provider_report.as_ref() {
        Some(report) => report.provider_result()?.as_ref().err()?,
        None => record.result.as_ref()?.as_ref().err()?,
    };
    error.usage_limit()
}

/// A typed usage limit kept a separate failure beside it.
///
/// The live settlement records the provider error as both the observation and
/// the execution result. That wrap is still the usage limit. A different
/// error, a successful execution beside the limit, storage after the turn, or
/// hook failures after it are a second failure.
fn usage_limit_independent_failure(record: &InvocationRecord) -> bool {
    if usage_limit_refusal(record).is_none() {
        return false;
    }
    let saved = record
        .result
        .as_ref()
        .and_then(|result| result.as_ref().err())
        .is_some_and(distinct_from_usage_limit);
    let reported = record
        .provider_report
        .as_ref()
        .and_then(|report| report.clone().into_result().err())
        .as_ref()
        .is_some_and(distinct_from_usage_limit);
    saved || reported
}

/// Whether `error` contains a failure other than a usage limit.
fn distinct_from_usage_limit(error: &AgentError) -> bool {
    match error {
        AgentError::UsageLimitReached(_) => false,
        AgentError::ExecutionObservation {
            error,
            execution_result,
        } => match execution_result.as_deref() {
            Some(Ok(_)) => true,
            Some(Err(failed)) => {
                distinct_from_usage_limit(error) || distinct_from_usage_limit(failed)
            }
            None => distinct_from_usage_limit(error),
        },
        AgentError::MultipleOperationFailures {
            first_error,
            subsequent_error,
        } => distinct_from_usage_limit(first_error) || distinct_from_usage_limit(subsequent_error),
        AgentError::OperationAndCleanupFailure {
            operation_error,
            cleanup_error,
        } => distinct_from_usage_limit(operation_error) || distinct_from_usage_limit(cleanup_error),
        _ => true,
    }
}

fn published_usage_limit(record: &InvocationRecord) -> Option<ConversationUsageLimit> {
    Some(conversation_usage_limit(usage_limit_refusal(record)?))
}

fn conversation_usage_limit(limit: &UsageLimit) -> ConversationUsageLimit {
    ConversationUsageLimit {
        provider: ConversationUsageLimitProvider(limit.provider().agent()),
        recovery: match limit.recovery() {
            UsageLimitRecovery::TimedReset => ConversationUsageLimitRecovery::TimedReset,
            UsageLimitRecovery::UserAction => ConversationUsageLimitRecovery::UserAction,
            UsageLimitRecovery::Unknown => ConversationUsageLimitRecovery::Unknown,
        },
        resets_at_ms: limit.resets_at_ms(),
        auto_resuming: None,
        plan_name: limit.plan().map(|plan| plan.name().to_owned()),
        upgrade_url: limit
            .plan()
            .and_then(|plan| plan.upgrade_url())
            .map(str::to_owned),
    }
}

fn failure_notice(record: &InvocationRecord) -> Option<String> {
    let final_error = record.result.as_ref()?.as_ref().err()?;
    let report = record.provider_report.as_ref();
    let provider_error = report
        .and_then(|report| report.provider_result())
        .and_then(|result| result.as_ref().err());
    if authentication_refusal(record).is_some() {
        return authentication_independent_failure(record).then(|| REQUIRED_WORK_FAILURE.into());
    }
    if usage_limit_refusal(record).is_some() {
        return usage_limit_independent_failure(record).then(|| REQUIRED_WORK_FAILURE.into());
    }
    let Some(AgentError::Provider {
        diagnostic: Some(diagnostic),
        ..
    }) = provider_error
    else {
        return Some(REQUIRED_WORK_FAILURE.into());
    };
    let diagnostic = diagnostic.as_str().trim();
    if diagnostic.is_empty() {
        return Some(REQUIRED_WORK_FAILURE.into());
    }
    let mut notice = format!("{PROVIDER_FAILURE_PREFIX}{diagnostic}");
    let report_error = report.and_then(|report| report.clone().into_result().err());
    if report_error.as_ref() != provider_error || provider_error != Some(final_error) {
        if !matches!(notice.chars().last(), Some('.' | '!' | '?')) {
            notice.push('.');
        }
        notice.push(' ');
        notice.push_str(REQUIRED_WORK_FAILURE);
    }
    Some(notice)
}
/// Bound a retained snapshot through the same display owner as gateway reads.
///
/// The cache supplies the snapshot and status from one validated fold for `id`.
/// This mapping performs no semantic validation, source contact or dispatch.
/// The injected revision identity is transient presentation evidence; all action
/// capabilities are disabled. Display truncation does not change SDK completeness.
pub fn retained_view(
    id: &ConversationId,
    snapshot: Option<&SessionSnapshot>,
    status: CommittedStatus,
    revision: Uuid,
) -> ConversationView {
    let mut projection = Projection::from_snapshot_with_epoch(
        id.to_string(),
        ConversationCapabilities::read_only(),
        snapshot,
        HashSet::new(),
        revision,
        None,
    );
    projection.transcript_state(status.view_state().into_view());
    // The fold records the provider the conversation was opened under. A
    // catalogue entry is not required to know which agent that was.
    if let Some(selection) = snapshot.and_then(selection_of_snapshot) {
        projection.selection(selection);
    }
    let mut view = projection.read();
    for message in &mut view.messages {
        message.retry_owed = None;
    }
    bound_view(view)
}

/// When the retained fold was created and last updated, from the times saved
/// with its events, notes, and handoffs. A time no summary can hold is left
/// out. Both are `0` when the fold recorded none: a list read does not
/// substitute the clock it happens to run on.
pub fn retained_activity(snapshot: Option<&SessionSnapshot>) -> (u64, u64) {
    let Some(snapshot) = snapshot else {
        return (0, 0);
    };
    let mut earliest = None;
    let mut latest = None;
    let mut note = |at: u64| {
        if at > LATEST_TIME_MS {
            return;
        }
        earliest = Some(earliest.map_or(at, |seen: u64| seen.min(at)));
        latest = Some(latest.map_or(at, |seen: u64| seen.max(at)));
    };
    for invocation in &snapshot.invocations {
        for event in &invocation.events {
            if let Some(at) = event.observed_at_ms() {
                note(at);
            }
        }
    }
    for saved in &snapshot.notes {
        note(saved.accepted_at_ms);
        if let Some(retired) = saved.retired {
            note(retired.at_ms);
        }
    }
    for handoff in &snapshot.handoffs {
        note(handoff.at_ms);
    }
    (earliest.unwrap_or(0), latest.unwrap_or(0))
}

/// The agent and model the retained fold was opened under, when that provider
/// is one this product has an agent for. A mode the fold did not record stays
/// ask, which is the mode a new conversation is opened in.
fn selection_of_snapshot(snapshot: &SessionSnapshot) -> Option<ConversationSelectionView> {
    let agent = nessa_protocol::agents::of_session_provider(snapshot.provider.name())?;
    let approval_mode = snapshot
        .current_configuration
        .as_ref()
        .and_then(|configuration| configuration.after().approval_mode())
        .map(|mode| match mode {
            nessa_sdk::application::agent_execution::providers::ApprovalMode::Ask => {
                ConversationApprovalMode::Ask
            }
            nessa_sdk::application::agent_execution::providers::ApprovalMode::Auto => {
                ConversationApprovalMode::Auto
            }
            nessa_sdk::application::agent_execution::providers::ApprovalMode::Full => {
                ConversationApprovalMode::Full
            }
        })
        .unwrap_or(ConversationApprovalMode::Ask);
    Some(ConversationSelectionView {
        agent,
        model: snapshot.provider.model_id().to_owned(),
        approval_mode,
    })
}

impl Projection {
    pub fn new(
        id: String,
        capabilities: ConversationCapabilities,
        snapshot: Option<&SessionSnapshot>,
    ) -> Self {
        Self::from_snapshot(id, capabilities, snapshot, HashSet::new(), None)
    }

    fn from_snapshot(
        id: String,
        capabilities: ConversationCapabilities,
        snapshot: Option<&SessionSnapshot>,
        live_here: HashSet<String>,
        carried_unfinished: Option<HashSet<String>>,
    ) -> Self {
        Self::from_snapshot_with_epoch(
            id,
            capabilities,
            snapshot,
            live_here,
            Uuid::new_v4(),
            carried_unfinished,
        )
    }

    fn from_snapshot_with_epoch(
        id: String,
        capabilities: ConversationCapabilities,
        snapshot: Option<&SessionSnapshot>,
        live_here: HashSet<String>,
        epoch: Uuid,
        carried_unfinished: Option<HashSet<String>>,
    ) -> Self {
        let history_accepted = carried_unfinished.is_some() || snapshot.is_some();
        let unfinished_at_fold = match carried_unfinished {
            Some(unfinished) => unfinished,
            None => snapshot
                .map(|snapshot| unfinished_not_live(snapshot, &live_here))
                .unwrap_or_default(),
        };
        let mut projection = Self {
            turns: snapshot.map_or_else(HashMap::new, |snapshot| {
                snapshot
                    .invocations
                    .iter()
                    .enumerate()
                    .map(|(turn, record)| {
                        (
                            record.request.execution_id.as_str().to_owned(),
                            u32::try_from(turn).unwrap_or(u32::MAX),
                        )
                    })
                    .collect()
            }),
            epoch,
            revision: 0,
            committed_position: None,
            read_through: 0,
            resolved_permissions: HashSet::new(),
            requested_permissions: HashMap::new(),
            cancelled_otherwise: HashSet::new(),
            terminal_executions: HashSet::new(),
            tool_parts: HashMap::new(),
            execution_hooks: HashMap::new(),
            pending_hook_stops: HashMap::new(),
            live_here: live_here.clone(),
            unfinished_at_fold,
            history_accepted,
            tool_uis: Arc::new(NoMcpToolUis),
            steering_points: snapshot
                .map(|snapshot| steering_points(&snapshot.invocations))
                .unwrap_or_default(),
            tool_rows: HashMap::new(),
            plan: snapshot.and_then(saved_plan),
            turn_plans: snapshot.map_or_else(HashMap::new, turn_plans),
            budget_refusals: snapshot.map_or_else(HashMap::new, budget_refusals),
            person_turns: HashSet::new(),
            view: ConversationView {
                selection: None,
                approval_mode_change: None,
                model_change: None,
                model_change_effect: None,
                conversation_id: id,
                revision: String::new(),
                messages: Vec::new(),
                pending: Vec::new(),
                permissions: Vec::new(),
                questions: Vec::new(),
                tools: Vec::new(),
                plan: None,
                plans: None,
                runtime: None,
                capabilities,
                lifecycle: ConversationLifecycle {
                    phase: ConversationLifecyclePhase::Absent,
                    failure: None,
                    evidence_failure: None,
                },
                truncated: false,
                earlier: false,
                queue_complete: true,
                transcript_state: ConversationTranscriptState::NotLoaded,
                interaction_view_error: None,
                // Not the projection's: the service fills it from the summary.
                title: None,
                sandbox: None,
                lease: snapshot
                    .and_then(|snapshot| snapshot.lease.as_ref())
                    .map(lease_view),
                setup: Vec::new(),
                artifacts: snapshot.map_or_else(Vec::new, |snapshot| {
                    let published =
                        nessa_sdk::application::agent_execution::sessions::published_files(
                            &snapshot.artifacts,
                        );
                    published[published.len().saturating_sub(MAX_VIEW_ARTIFACTS)..]
                        .iter()
                        .map(|record| ConversationArtifact::view_of(*record))
                        .collect()
                }),
                artifacts_total: snapshot.map_or(0, |snapshot| {
                    let published =
                        nessa_sdk::application::agent_execution::sessions::published_files(
                            &snapshot.artifacts,
                        );
                    u32::try_from(published.len()).unwrap_or(u32::MAX)
                }),
                notes: snapshot.map_or_else(Vec::new, |snapshot| {
                    let shown = snapshot.notes.len().saturating_sub(MAX_VIEW_NOTES);
                    snapshot.notes[shown..]
                        .iter()
                        .zip(&snapshot.note_states()[shown..])
                        .map(|(note, state)| records::note(note, state))
                        .collect()
                }),
                handoffs: snapshot.map_or_else(Vec::new, |snapshot| {
                    snapshot.handoffs[snapshot.handoffs.len().saturating_sub(MAX_VIEW_HANDOFFS)..]
                        .iter()
                        .map(records::handoff)
                        .collect()
                }),
                unreadable: Vec::new(),
                unreadable_truncated: false,
            },
        };
        if let Some(snapshot) = snapshot {
            // The turns before the window are read as earlier turns.
            projection.view.earlier = snapshot.invocations.len() > MAX_MESSAGES;
            projection.view.truncated = snapshot.notes.len() > MAX_VIEW_NOTES;
            // The turn running here is listed however many turns came after
            // it: it is the one a person stops, and a queue longer than the
            // window would otherwise hide it (`ensure_message` never drops it).
            // The turns between it and the window are then a gap no read of
            // earlier turns fills.
            for record in
                &snapshot.invocations[..snapshot.invocations.len().saturating_sub(MAX_MESSAGES)]
            {
                if live_here.contains(record.request.execution_id.as_str()) {
                    let restarted = projection
                        .unfinished_at_fold
                        .contains(record.request.execution_id.as_str());
                    if record_status(record, restarted) == ConversationMessageStatus::Running {
                        projection.record(record, restarted);
                        projection.view.truncated = true;
                    }
                }
            }
            for record in snapshot
                .invocations
                .iter()
                .rev()
                .take(MAX_MESSAGES)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
            {
                let restarted = projection
                    .unfinished_at_fold
                    .contains(record.request.execution_id.as_str());
                projection.record(record, restarted);
            }
            let strays = strays(&projection.view.messages);
            projection.leave(&strays);
        }
        if let Some(snapshot) = snapshot {
            projection.mark_owed_retries(snapshot);
        }
        projection.bump();
        projection
    }

    /// Mark each ended turn the gateway will send again: its history still
    /// owes the work ([`owed_turn_ids`], the same rule the resume reads) and
    /// its chain has a successor left. A usage limit holds its turn for the
    /// reset instead, and a turn still running is a Stop target, not a retry.
    fn mark_owed_retries(&mut self, snapshot: &SessionSnapshot) {
        let owed: HashSet<String> = owed_turn_ids(&snapshot.invocations)
            .into_iter()
            .filter(|id| Resumption::of(id).successor().is_some())
            .map(|id| id.as_str().to_owned())
            .collect();
        for message in &mut self.view.messages {
            message.retry_owed = (owed.contains(&message.execution_id)
                && message.usage_limit.is_none()
                && message.authentication_required.is_none()
                && matches!(
                    message.status,
                    ConversationMessageStatus::Failed
                        | ConversationMessageStatus::Cancelled
                        | ConversationMessageStatus::Unresolved
                ))
            .then_some(true);
        }
    }

    /// Replace transcript fields from the SDK's committed snapshot. Live
    /// broadcast callbacks may prompt this read, but their provisional text or
    /// terminal status cannot become a replacement view. The SDK owns the
    /// lifecycle fold that produced `snapshot`; this method only bounds display.
    ///
    /// `active` is who may be offered an interaction. An execution admitted
    /// after this projection first accepted history stays running while its
    /// result is uncommitted, including when `active` is absent.
    /// `a_turn_admitted_after_open_stays_running_until_its_result`.
    pub fn replace_committed(
        &mut self,
        committed: &CommittedSession,
        order: &[ExecutionId],
        active: Option<&ExecutionId>,
    ) -> bool {
        self.replace(committed, order, active)
    }

    fn replace(
        &mut self,
        committed: &CommittedSession,
        order: &[ExecutionId],
        active: Option<&ExecutionId>,
    ) -> bool {
        let incarnation = committed.incarnation();
        let position = committed.position();
        let downloaded = committed.downloaded();
        let observed_head = committed.observed_head();
        let snapshot = committed.snapshot();
        if let Some((current_incarnation, current_position, current_downloaded, current_head)) =
            &self.committed_position
        {
            if current_incarnation != incarnation
                || position < *current_position
                || downloaded < *current_downloaded
                || observed_head < *current_head
            {
                // Behind this view in its own history: an earlier read got
                // further (a receiver let go starts over), so this one does
                // not replace it. What it saw still holds. A head past the
                // one the view was read at means the view is behind the
                // history now, and how far it downloaded is how far reading
                // has got, so a reader reads on rather than waiting for a
                // commit that already happened
                // (`a_read_behind_the_view_that_saw_a_newer_head_marks_it_stale`).
                if current_incarnation == incarnation {
                    let moved = observed_head > *current_head;
                    self.read_through = downloaded;
                    if moved {
                        self.transcript_state(ConversationTranscriptState::Stale);
                    }
                }
                return false;
            }
        }
        let active_set = active
            .map(|id| id.as_str().to_owned())
            .into_iter()
            .collect();
        let carried = self.continued_unfinished(active);
        let mut next = Self::from_snapshot(
            self.view.conversation_id.clone(),
            self.view.capabilities.clone(),
            snapshot,
            active_set,
            carried,
        )
        .with_tool_uis(self.tool_uis.clone());
        next.epoch = self.epoch;
        next.revision = self.revision;
        next.committed_position = Some((incarnation.into(), position, downloaded, observed_head));
        next.read_through = downloaded;
        next.view.revision = self.view.revision.clone();
        next.view.transcript_state = self.view.transcript_state;
        next.view.selection = self.view.selection.clone();
        next.view.runtime = self.view.runtime.clone();
        next.view.lifecycle = self.view.lifecycle.clone();
        next.view.approval_mode_change = self.view.approval_mode_change.clone();
        next.view.model_change = self.view.model_change.clone();
        next.view.model_change_effect = self.view.model_change_effect;
        next.view.title = self.view.title.clone();
        next.view.unreadable = committed
            .unreadable()
            .iter()
            .map(|part| ConversationUnreadable {
                id: part.id().to_owned(),
                after_execution_id: part.after_execution_id().map(str::to_owned),
            })
            .collect();
        next.view.unreadable_truncated = committed.unreadable_truncated();
        if let Some(snapshot) = snapshot {
            for id in order {
                let Some(record) = snapshot
                    .invocations
                    .iter()
                    .find(|record| record.request.execution_id == *id)
                else {
                    next.view.queue_complete = false;
                    continue;
                };
                let internal = hidden_input(record);
                let text = if internal { "" } else { person_text(record) };
                let mode = match record.submission {
                    SubmissionMode::Steering | SubmissionMode::BoundarySteering => {
                        ConversationPendingMode::Steering
                    }
                    SubmissionMode::Immediate | SubmissionMode::Queued => {
                        ConversationPendingMode::Queued
                    }
                };
                if next.view.pending.len() < 64 {
                    next.view.pending.push(ConversationPending {
                        execution_id: id.as_str().into(),
                        // A queued message's preview. Once it runs, its turn
                        // shows all of it.
                        text: clipped(text, MAX_TEXT),
                        attachments: record
                            .request
                            .user_message
                            .images()
                            .iter()
                            .filter(|_| !internal)
                            .map(IntoView::into_view)
                            .collect(),
                        uploads: record
                            .request
                            .user_message
                            .uploads()
                            .iter()
                            .filter(|_| !internal)
                            .map(IntoView::into_view)
                            .collect(),
                        files: record
                            .request
                            .user_message
                            .files()
                            .iter()
                            .filter(|_| !internal)
                            .map(IntoView::into_view)
                            .collect(),
                        app: records::message_app(&record.request.user_message),
                        agent: records::message_agent(&record.request.user_message),
                        mode,
                    });
                } else {
                    next.view.queue_complete = false;
                    next.view.truncated = true;
                }
                if let Some(message) = next
                    .view
                    .messages
                    .iter_mut()
                    .find(|message| message.execution_id == id.as_str())
                {
                    message.status = ConversationMessageStatus::Queued;
                }
            }
        }
        let changed = serde_json::to_vec(&next.view).ok() != serde_json::to_vec(&self.view).ok();
        if changed {
            next.bump();
        }
        *self = next;
        true
    }

    /// The restart set for a later replacement. `None` until history has been
    /// accepted, so the first snapshot's unfinished records are restarts.
    /// Once accepted, an execution this process runs leaves the set: the gap
    /// after it stops being active is not a new restart. The other restored
    /// turns stay in the set.
    /// `a_turn_this_process_runs_stays_running_after_it_stops_being_active`,
    /// `running_one_restored_turn_leaves_the_other_unresolved`.
    fn continued_unfinished(&self, active: Option<&ExecutionId>) -> Option<HashSet<String>> {
        if !self.history_accepted {
            return None;
        }
        let mut unfinished = self.unfinished_at_fold.clone();
        if let Some(active) = active {
            unfinished.remove(active.as_str());
        }
        Some(unfinished)
    }

    pub fn transcript_state(&mut self, state: ConversationTranscriptState) {
        if self.view.transcript_state != state {
            self.view.transcript_state = state;
            self.bump();
        }
        if !matches!(
            state,
            ConversationTranscriptState::Complete | ConversationTranscriptState::CompleteEmpty
        ) {
            self.view.queue_complete = false;
            self.view.capabilities.queue = false;
            self.view.capabilities.steer = false;
            self.view.capabilities.permissions = false;
            self.view.permissions.clear();
            self.view.questions.clear();
            self.view.pending.clear();
        }
    }
    /// Look an MCP call's UI up in `tool_uis` when the view is read. A
    /// projection without one shows no UI.
    pub fn with_tool_uis(mut self, tool_uis: Arc<dyn McpToolUis>) -> Self {
        self.tool_uis = tool_uis;
        self
    }
    /// Inspect stored facts without bypassing their replacement/revision owner.
    ///
    /// ```compile_fail
    /// use nessa_protocol::conversation::projection::Projection;
    /// use nessa_protocol::conversation::view::ConversationCapabilities;
    /// let mut projection = Projection::new("conversation".into(), ConversationCapabilities::read_only(), None);
    /// projection.view().selection = None;
    /// ```
    pub fn view(&self) -> &ConversationView {
        &self.view
    }
    /// Replace the coherent durable selection and revise only when it changes.
    /// `selection_and_runtime_replacements_own_revision_without_transcript_output`.
    pub fn selection(&mut self, selection: ConversationSelectionView) {
        let selection = Some(selection);
        if self.view.selection != selection {
            self.view.selection = selection;
            self.bump();
        }
    }
    /// Publish an acknowledged committed mode through the selection owner.
    /// `publishing_mode_without_a_selection_does_not_invent_one`.
    pub fn approval_mode(&mut self, mode: ConversationApprovalMode) {
        if let Some(selection) = self.view.selection.clone() {
            self.selection(ConversationSelectionView {
                approval_mode: mode,
                ..selection
            });
        }
    }
    /// Publish the durably confirmed model and associated settings together.
    pub fn model_selection(
        &mut self,
        model: String,
        approval_mode: ConversationApprovalMode,
        effect: ConversationModelChangeEffect,
    ) {
        if let Some(selection) = self.view.selection.clone() {
            let next = ConversationSelectionView {
                model,
                approval_mode,
                ..selection
            };
            if self.view.selection.as_ref() != Some(&next)
                || self.view.model_change_effect != Some(effect)
            {
                self.view.selection = Some(next);
                self.view.model_change_effect = Some(effect);
                self.bump();
            }
        }
    }
    /// Retain the committed selection while a correlated request is unsettled.
    pub fn read_with_model_change(
        &self,
        change: Option<ConversationModelChangeView>,
    ) -> ConversationView {
        let mut view = self.read_with_mode_change(None);
        if let Some(change) = change {
            let digest = Sha256::digest(
                format!(
                    "{}:{}:{:?}",
                    change.request_id, change.requested_model, change.status
                )
                .as_bytes(),
            );
            view.revision = format!("{}:model:{:x}", view.revision, digest);
            view.model_change = Some(change);
        }
        view
    }
    /// Replace runtime display facts through the same revision owner.
    /// `selection_and_runtime_replacements_own_revision_without_transcript_output`.
    pub fn runtime(&mut self, runtime: ConversationRuntime) {
        let runtime = Some(runtime);
        if self.view.runtime != runtime {
            self.view.runtime = runtime;
            self.bump();
        }
    }
    fn bump(&mut self) {
        self.revision = self.revision.wrapping_add(1);
        self.view.revision = format!("{}:{}", self.epoch, self.revision);
    }
    pub fn lifecycle(&mut self, lifecycle: ConversationLifecycle) {
        if self.view.lifecycle != lifecycle {
            self.view.lifecycle = lifecycle;
            self.bump();
        }
    }
    /// Replace the coherent capability snapshot and revise the view only when it changed.
    pub fn capabilities(&mut self, capabilities: ConversationCapabilities) {
        let mut capabilities = capabilities;
        if !matches!(
            self.view.transcript_state,
            ConversationTranscriptState::Complete | ConversationTranscriptState::CompleteEmpty
        ) {
            capabilities.queue = false;
            capabilities.steer = false;
            capabilities.permissions = false;
        }
        if self.view.capabilities != capabilities {
            self.view.capabilities = capabilities;
            self.bump();
        }
    }
    fn ensure_message(&mut self, id: &str) -> usize {
        if let Some(index) = self
            .view
            .messages
            .iter()
            .position(|message| message.execution_id == id)
        {
            return index;
        }
        if self.view.messages.len() == MAX_MESSAGES {
            let rows = giving_up(&self.view.messages, |message| {
                self.live_here.contains(&message.execution_id)
            });
            self.leave(&rows);
        }
        let next = u32::try_from(self.turns.len()).unwrap_or(u32::MAX);
        let turn = *self.turns.entry(id.to_owned()).or_insert(next);
        self.view.messages.push(ConversationMessage {
            turn,
            turn_facts: None,
            budget_exhausted: None,
            authentication_required: None,
            required_work_failed: None,
            usage_limit: None,
            parts: Vec::new(),
            starts_at: None,
            steering_offset: None,
            event_count: 0,
            retained_text: 0,
            execution_id: id.into(),
            user_text: String::new(),
            retried: None,
            resumed_from: None,
            resume_attempt: None,
            retry_owed: None,
            retry_at_ms: None,
            attachments: Vec::new(),
            files: Vec::new(),
            uploads: Vec::new(),
            artifact: None,
            app: None,
            agent: None,
            steering_target: None,
            status: ConversationMessageStatus::Running,
            error: None,
        });
        self.view.messages.len() - 1
    }

    pub fn injected(&mut self, id: &str, target: &str) {
        let index = self.ensure_message(id);
        self.view.messages[index].status = ConversationMessageStatus::Injected;
        self.view.messages[index].steering_target = Some(target.into());
        self.view.pending.retain(|value| value.execution_id != id);
        self.bump();
    }
    pub fn resolved_permission(&mut self, execution: &str, id: &str) {
        self.resolved_permissions
            .insert((execution.to_owned(), id.to_owned()));
        self.bump();
    }

    /// Nothing this execution asked or wanted reviewed is waiting. Called
    /// when its message is not running, and when it is running but is not
    /// the execution active here. Left in place, a stale entry still counted
    /// against the open limits and crowded out an ask somebody could answer.
    fn stop_waiting(&mut self, execution: &str) {
        self.live_here.remove(execution);
    }

    fn observe_permission(&mut self, event: &ExecutionEvent) {
        let ExecutionUpdate::PermissionRequested {
            id: permission,
            tool_id,
            input,
            deadline,
            ..
        } = event.update()
        else {
            return;
        };
        let execution = event.execution_id().as_str();
        // A later notice still names a request this execution saw.
        self.requested_permissions.insert(
            (execution.to_owned(), permission.as_str().to_owned()),
            deadline.clone(),
        );
        let key = (execution.to_owned(), permission.as_str().to_owned());
        if self.resolved_permissions.contains(&key) || self.terminal_executions.contains(execution)
        {
            return;
        }
        // The review itself is not listed from history: whether it still
        // waits, and what it shows, is the live owner's to say
        // (`agent_review`). Its tool's row shows the input it was asked with.
        if let Some(tool) = self
            .view
            .tools
            .iter_mut()
            .find(|tool| tool.execution_id == execution && tool.tool_id == tool_id.as_str())
        {
            // Past the bound the review's arguments are left out, never cut,
            // and the input the call already reported stays.
            if input.arguments_json.len() <= MAX_TOOL_INPUT_BYTES {
                tool.input = input.arguments_json.clone();
            }
        }
    }

    fn observe_interaction(&mut self, event: &ExecutionEvent) {
        let execution = event.execution_id().as_str();
        match event.update() {
            ExecutionUpdate::PermissionRequested { .. } => self.observe_permission(event),
            // What a question asks, and whether it still waits, is its live
            // owner's to say (`agent_question`); the fold lists none.
            ExecutionUpdate::QuestionAsked { .. } => {}
            ExecutionUpdate::PermissionCancelled(cancellation) => {
                // Only the review's own published deadline settles it by
                // cancelling. An execution timeout shares the reason but has
                // a runtime origin, so its review was settled otherwise.
                let by_deadline = matches!(
                    cancellation.origin(),
                    CancellationOrigin::Deadline(deadline)
                        if self.deadline_settled(
                            execution,
                            cancellation.request().id().as_str(),
                            |published| published.decides_as(deadline),
                        )
                );
                if !by_deadline {
                    self.cancelled_otherwise.insert((
                        execution.to_owned(),
                        cancellation.request().id().as_str().to_owned(),
                    ));
                }
                self.resolved_permission(execution, cancellation.request().id().as_str());
            }
            ExecutionUpdate::DeadlineAnswered { id, effect, reason } => {
                if self.deadline_settled(execution, id.as_str(), |published| {
                    published.effect() == *effect && published.reason() == reason.as_str()
                }) {
                    self.resolved_permission(execution, id.as_str());
                }
            }
            ExecutionUpdate::QuestionClosed { .. } => {}
            ExecutionUpdate::Finished(_) => {
                self.terminal_executions.insert(execution.to_owned());
                self.stop_waiting(execution);
            }
            _ => {}
        }
    }

    /// Whether `permission` published a deadline that `settled_by` accepts,
    /// and nothing but that deadline ended it. A stale, duplicate, or
    /// contradictory notice in restored history is not one.
    fn deadline_settled(
        &self,
        execution: &str,
        permission: &str,
        settled_by: impl FnOnce(&PermissionReviewDeadline) -> bool,
    ) -> bool {
        let key = (execution.to_owned(), permission.to_owned());
        matches!(
            self.requested_permissions.get(&key),
            Some(Some(published)) if settled_by(published)
        ) && !self.cancelled_otherwise.contains(&key)
    }

    /// Render one observation from a validated committed SDK record.
    /// Show held end-turn hook sentences once the execution is cancelled, and
    /// drop them when it finishes any other way.
    fn take_hook_stops(&mut self, id: &str, index: usize, cancelled: bool) {
        let Some(pending) = self.pending_hook_stops.remove(id) else {
            return;
        };
        if !cancelled {
            return;
        }
        for (notice_id, text) in pending {
            let already = self.view.messages[index]
                .parts
                .iter()
                .any(|part| same_notice(part, HOOK_NOTICE, &notice_id));
            if already {
                continue;
            }
            let offset = self.view.messages[index].event_count.saturating_sub(1);
            let part = ConversationPart {
                message_id: None,
                offset,
                kind: "local_notice".into(),
                text,
                tool_id: String::new(),
                notice_id,
                notice_kind: HOOK_NOTICE.into(),
            };
            self.push_part(index, part);
        }
    }

    /// Adds `part` to the message at `index`, whole: a turn's text is never
    /// cut here. Only the view's own bound for the wire gives any up.
    fn push_part(&mut self, index: usize, part: ConversationPart) {
        let message = &mut self.view.messages[index];
        message.retained_text += part.text.len();
        message.parts.push(part);
    }

    /// Whether a steering message was injected into `id` after the event at
    /// `after` and at or before the one at `through`.
    fn steered_between(&self, id: &str, after: usize, through: usize) -> bool {
        self.steering_points
            .get(id)
            .is_some_and(|points| points.iter().any(|at| *at > after && *at <= through))
    }

    fn stream(&mut self, index: usize, offset: usize, kind: &str, chunk: &MessageChunk) {
        let text = chunk.as_str();
        let can_append = {
            let message = &self.view.messages[index];
            let id = message.execution_id.as_str();
            message.parts.last().is_some_and(|last| {
                last.kind == kind
                    && last.message_id.as_deref() == chunk.message_id()
                    && !self.steered_between(id, last.offset, offset)
            })
        };
        if can_append {
            let message = &mut self.view.messages[index];
            if let Some(last) = message.parts.last_mut() {
                last.text.push_str(text);
                message.retained_text += text.len();
                return;
            }
        }
        self.push_part(
            index,
            ConversationPart {
                message_id: chunk.message_id().map(str::to_owned),
                offset,
                kind: kind.into(),
                text: text.to_owned(),
                tool_id: String::new(),
                notice_id: String::new(),
                notice_kind: String::new(),
            },
        );
    }

    fn observe(&mut self, event: &ExecutionEvent) {
        let id = event.execution_id().as_str();
        let index = self.ensure_message(id);
        // Decided once, before this event changes anything: a notice is shown
        // for the deadline that settled its review, and only the first time.
        // The notice part is that record, so a replayed record shows it again.
        // The permission id becomes the notice's. A notice id is a decimal a
        // review decline can use; a saved history may hold any permission id,
        // so one that is not a notice id shows no notice rather than a view
        // the client refuses whole. A hook notice and a declined-review
        // notice use different kinds, so neither counts as this deadline.
        let deadline_notice_shown = match event.update() {
            ExecutionUpdate::DeadlineAnswered {
                id: permission,
                effect,
                reason,
            } => {
                ReviewDeclineId::new(permission.as_str()).is_ok()
                    && self.deadline_settled(id, permission.as_str(), |published| {
                        published.effect() == *effect && published.reason() == reason.as_str()
                    })
                    && !self.view.messages[index]
                        .parts
                        .iter()
                        .any(|part| same_notice(part, DEADLINE_NOTICE, permission.as_str()))
            }
            _ => false,
        };
        self.view
            .pending
            .retain(|pending| pending.execution_id != id);
        let offset = self.view.messages[index].event_count;
        self.view.messages[index].event_count += 1;
        // Whether this turn heard the call before this report: its row may
        // since have been let go for room, but this is not its first report.
        let heard = match event.update() {
            ExecutionUpdate::Tool(update) => self
                .tool_parts
                .get(id)
                .is_some_and(|calls| calls.contains(&clipped(update.id().as_str(), 256))),
            _ => false,
        };
        let part = match event.update() {
            ExecutionUpdate::Message(chunk) => {
                let kind = if chunk.kind() == MessageKind::Text {
                    "text"
                } else {
                    "thought"
                };
                self.stream(index, offset, kind, chunk);
                None
            }
            // One part per tool call, where it was first seen: a call's later
            // updates change its `tools` entry, not the turn's parts.
            ExecutionUpdate::Tool(update) => (!heard).then(|| ConversationPart {
                message_id: None,
                offset,
                kind: "tool".into(),
                text: String::new(),
                tool_id: clipped(update.id().as_str(), 256),
                notice_id: String::new(),
                notice_kind: String::new(),
            }),
            ExecutionUpdate::DeadlineAnswered {
                id: permission,
                effect,
                reason,
            } => {
                if !deadline_notice_shown {
                    None
                } else {
                    let text = deadline_notice(*effect, reason.as_str());
                    Some(ConversationPart {
                        message_id: None,
                        offset,
                        kind: "local_notice".into(),
                        text,
                        tool_id: String::new(),
                        notice_id: permission.as_str().into(),
                        notice_kind: DEADLINE_NOTICE.into(),
                    })
                }
            }
            ExecutionUpdate::ReviewDeclined(review) => {
                let notice_id = review.id().as_str();
                let text = decline_notice(review);
                if let Some(position) = self.view.messages[index]
                    .parts
                    .iter()
                    .position(|part| same_notice(part, REVIEW_NOTICE, notice_id))
                {
                    let message = &mut self.view.messages[index];
                    message.retained_text =
                        message.retained_text - message.parts[position].text.len() + text.len();
                    message.parts[position].text = text;
                    None
                } else {
                    Some(ConversationPart {
                        message_id: None,
                        offset,
                        kind: "local_notice".into(),
                        text,
                        tool_id: String::new(),
                        notice_id: notice_id.into(),
                        notice_kind: REVIEW_NOTICE.into(),
                    })
                }
            }
            ExecutionUpdate::PermissionCancelled(cancellation) => {
                match hook_stop_notice(cancellation) {
                    Some((notice_id, text, RefusalOutcome::EndTurn)) => {
                        self.pending_hook_stops
                            .entry(id.to_owned())
                            .or_default()
                            .push((notice_id, text));
                        None
                    }
                    Some((notice_id, text, RefusalOutcome::CloseSession)) => {
                        let already = self.view.messages[index]
                            .parts
                            .iter()
                            .any(|part| same_notice(part, HOOK_NOTICE, &notice_id));
                        if already {
                            None
                        } else {
                            Some(ConversationPart {
                                message_id: None,
                                offset,
                                kind: "local_notice".into(),
                                text,
                                tool_id: String::new(),
                                notice_id,
                                notice_kind: HOOK_NOTICE.into(),
                            })
                        }
                    }
                    Some((_, _, RefusalOutcome::Continue)) | None => None,
                }
            }
            _ => None,
        };
        if let Some(part) = part {
            if part.kind == "tool" {
                self.tool_parts
                    .entry(id.to_owned())
                    .or_default()
                    .insert(part.tool_id.clone());
            }
            self.push_part(index, part);
        }
        self.observe_interaction(event);
        match event.update() {
            ExecutionUpdate::Message(_) => {
                self.view.messages[index].status = ConversationMessageStatus::Running;
            }
            ExecutionUpdate::Finished(result) => {
                let status = outcome(*result);
                self.view.messages[index].status = status;
                self.take_hook_stops(id, index, status == ConversationMessageStatus::Cancelled);
            }
            ExecutionUpdate::QuestionAsked { .. } | ExecutionUpdate::PermissionRequested { .. } => {
                self.view.messages[index].status = ConversationMessageStatus::Running;
            }
            ExecutionUpdate::PermissionCancelled(_)
            | ExecutionUpdate::QuestionClosed { .. }
            | ExecutionUpdate::Plan(_) => {}
            ExecutionUpdate::DeadlineAnswered { .. } => {
                if deadline_notice_shown {
                    self.view.messages[index].status = ConversationMessageStatus::Running;
                }
            }
            ExecutionUpdate::ReviewDeclined(review) => {
                if review.decline().outcome() == RefusalOutcome::Continue {
                    self.view.messages[index].status = ConversationMessageStatus::Running;
                }
            }
            ExecutionUpdate::Tool(update) => {
                self.view.messages[index].status = ConversationMessageStatus::Running;
                // The choice of the process start that produced the call,
                // saved with its event. Never the choice in effect now.
                let hooks = event.native_hooks().map(|allowed| {
                    let agreed = match self.execution_hooks.get(id) {
                        None => Some(allowed),
                        Some(Some(saved)) if *saved == allowed => Some(allowed),
                        Some(_) => None,
                    };
                    self.execution_hooks.insert(id.to_owned(), agreed);
                    if agreed.is_none() {
                        // Saved events of one execution disagree. Showing
                        // either would be a guess, so none of its calls
                        // shows one.
                        for tool in self
                            .view
                            .tools
                            .iter_mut()
                            .filter(|tool| tool.execution_id == id)
                        {
                            tool.native_hooks = None;
                        }
                    }
                    agreed
                });
                // When the session heard this report. A time no JSON reader
                // can hold, read back from a damaged file, is left unknown
                // rather than refusing the whole view.
                let at = event.observed_at_ms().filter(|at| *at <= LATEST_TIME_MS);
                let row = (id.to_owned(), clipped(update.id().as_str(), 256));
                let tool = if let Some(&position) = self.tool_rows.get(&row) {
                    &mut self.view.tools[position]
                } else {
                    self.tool_rows.insert(row, self.view.tools.len());
                    self.view.tools.push(ConversationTool {
                        background_task_id: None,
                        input: String::new(),
                        details: String::new(),
                        execution_id: id.into(),
                        tool_id: clipped(update.id().as_str(), 256),
                        title: "Tool".into(),
                        kind: String::new(),
                        status: "pending".into(),
                        mcp: None,
                        structured_content: None,
                        native_hooks: None,
                        // The call's span is when the session first heard of
                        // it, to when it heard the call settle. Only the
                        // call's first report sets the start: a call first
                        // reported before arrivals were stamped, or whose row
                        // was let go for room and is back, keeps an unknown
                        // start rather than taking a later report's time.
                        started_at_ms: at.filter(|_| !heard),
                        ended_at_ms: None,
                        changes: Vec::new(),
                        changes_cut: false,
                        steps: Vec::new(),
                        steps_cut: false,
                    });
                    self.view.tools.last_mut().unwrap()
                };
                // A later report of a settled call does not move its end.
                if let Some(input) = update.input() {
                    tool.input = input.as_str().to_owned();
                }
                if let Some(agreed) = hooks {
                    tool.native_hooks = agreed.map(|allowed| {
                        if allowed {
                            NativeHooksChoice::On
                        } else {
                            NativeHooksChoice::Off
                        }
                    });
                }
                if let Some(title) = update.title() {
                    tool.title = clipped(title, 512);
                }
                // What a call does is the provider's own word for it. A panel
                // cannot read it off the title — "grep -l" and "Find `**/*`"
                // are both searches and neither says so.
                if let Some(kind) = update.kind() {
                    tool.kind = tool_kind_name(*kind).into();
                }
                if let Some(mcp) = update.mcp_tool() {
                    let carried = update
                        .mcp_arguments()
                        .map(|arguments| arguments.as_str().to_owned());
                    // An update that does not repeat the arguments leaves the
                    // ones already carried, and only for the same server and
                    // tool: a different identity is a different call.
                    let arguments_json = carried.or_else(|| {
                        tool.mcp.as_ref().and_then(|existing| {
                            (existing.server == mcp.server() && existing.tool == mcp.tool())
                                .then(|| existing.arguments_json.clone())
                                .flatten()
                        })
                    });
                    tool.mcp = Some(ConversationMcpTool {
                        server: mcp.server().into(),
                        tool: mcp.tool().into(),
                        // Filled when the view is read, from the tools as
                        // last listed: see `read_with_mode_change`.
                        resource_uri: None,
                        arguments_json,
                    });
                } else if let Some(arguments) = update.mcp_arguments() {
                    // The identity was named on an earlier update. This one
                    // carries the arguments and does not repeat it, so they
                    // join the identity already on this call. With no identity
                    // yet there is no server to show them under.
                    if let Some(existing) = tool.mcp.as_mut() {
                        existing.arguments_json = Some(arguments.as_str().to_owned());
                    }
                }
                if let Some(content) = update.content() {
                    // The structured result is read apart from the text, so a
                    // long text cannot push it out; the last one reported is
                    // the result's. Replaced with the content, as details are.
                    // Past the bound it is left out, never cut: JSON cut short
                    // is not JSON, and its text is in the details either way.
                    let structured = content.iter().rev().find_map(|item| match item.view() {
                        ToolContentView::Structured(json) => Some(json),
                        _ => None,
                    });
                    tool.structured_content = structured
                        .filter(|json| json.len() <= MAX_STRUCTURED_CONTENT_BYTES)
                        .map(str::to_owned);
                    let mut details = String::new();
                    // Once the details are full, later items still list their
                    // file changes; only their text is left out.
                    let mut details_full = false;
                    tool.changes.clear();
                    tool.changes_cut = false;
                    for item in content {
                        let text = match item.view() {
                            ToolContentView::Structured(_) => continue,
                            ToolContentView::Text(text) => {
                                (!details_full).then(|| clipped(text, 16384))
                            }
                            ToolContentView::Diff { path, old, new } => {
                                let before =
                                    old.map(|old| clipped(old, MAX_TOOL_CHANGE_SIDE_BYTES));
                                let after = clipped(new, MAX_TOOL_CHANGE_SIDE_BYTES);
                                let cut = before
                                    .as_ref()
                                    .is_some_and(|before| before.len() < old.map_or(0, str::len))
                                    || after.len() < new.len();
                                // Only while the details have room, and no
                                // more of the path than they could hold. A
                                // clipped side says so in the text too.
                                let text = (!details_full).then(|| {
                                    format!(
                                        "File: {}\nBefore:\n{}\nAfter:\n{}{}",
                                        clipped(path.as_str(), 16384),
                                        before.as_deref().unwrap_or("(not provided)"),
                                        after,
                                        if cut { "\n[Output truncated]" } else { "" }
                                    )
                                });
                                // A path past its bound is not listed rather
                                // than cut: a cut path names another file.
                                if tool.changes.len() == MAX_TOOL_CHANGES
                                    || path.as_str().len() > MAX_TOOL_CHANGE_PATH_BYTES
                                {
                                    tool.changes_cut = true;
                                } else {
                                    tool.changes.push(ConversationToolChange {
                                        path: path.as_str().to_owned(),
                                        cut,
                                        before,
                                        after,
                                    });
                                }
                                text
                            }
                        };
                        let Some(text) = text else {
                            continue;
                        };
                        if !details.is_empty() {
                            details.push('\n');
                        }
                        details.push_str(&text);
                        if details.len() > 16000 {
                            details = clipped(&details, 16000);
                            details.push_str("\n[Output truncated]");
                            details_full = true;
                        }
                    }
                    tool.details = details;
                }
                if let Some(status) = update.status() {
                    tool.status = tool_status_name(*status).into();
                    match status {
                        ToolStatus::Completed | ToolStatus::Failed => {
                            tool.ended_at_ms = tool.ended_at_ms.or(at);
                        }
                        ToolStatus::Pending | ToolStatus::Running => tool.ended_at_ms = None,
                    }
                }
            }
            ExecutionUpdate::SubagentTool { parent_id, update } => {
                self.view.messages[index].status = ConversationMessageStatus::Running;
                let at = event.observed_at_ms().filter(|at| *at <= LATEST_TIME_MS);
                let parent_row = (id.to_owned(), clipped(parent_id.as_str(), 256));
                if let Some(&position) = self.tool_rows.get(&parent_row) {
                    let parent = &mut self.view.tools[position];
                    let child_id = clipped(update.id().as_str(), 256);
                    let step = if let Some(existing) = parent
                        .steps
                        .iter_mut()
                        .find(|step| step.tool_id == child_id)
                    {
                        existing
                    } else if parent.steps.len() < MAX_TOOL_STEPS {
                        parent.steps.push(ConversationToolStep {
                            tool_id: child_id,
                            title: "Tool".into(),
                            kind: String::new(),
                            status: "pending".into(),
                            started_at_ms: at,
                            ended_at_ms: None,
                        });
                        parent.steps.last_mut().unwrap()
                    } else {
                        parent.steps_cut = true;
                        self.bump();
                        return;
                    };
                    if let Some(title) = update.title() {
                        step.title = clipped(title, 512);
                    }
                    if let Some(kind) = update.kind() {
                        step.kind = tool_kind_name(*kind).into();
                    }
                    if let Some(status) = update.status() {
                        step.status = tool_status_name(*status).into();
                        match status {
                            ToolStatus::Completed | ToolStatus::Failed => {
                                step.ended_at_ms = step.ended_at_ms.or(at);
                            }
                            ToolStatus::Pending | ToolStatus::Running => step.ended_at_ms = None,
                        }
                    }
                }
            }
        }
        self.bump();
    }
    /// Takes `rows` (oldest first) out of the window.
    fn leave(&mut self, rows: &[usize]) {
        for at in rows.iter().rev() {
            self.note_leaving(*at);
        }
        let mut gone = Vec::new();
        cut_rows(&mut self.view, rows, |view, message| {
            view.tools
                .retain(|tool| tool.execution_id != message.execution_id);
            gone.push(message.execution_id);
        });
        for id in gone {
            self.tool_parts.remove(&id);
            self.execution_hooks.remove(&id);
        }
        self.tool_rows = self
            .view
            .tools
            .iter()
            .enumerate()
            .map(|(row, tool)| ((tool.execution_id.clone(), tool.tool_id.clone()), row))
            .collect();
    }

    /// The listed message at `leaving` is let go: if it started a turn after
    /// the plan's, the plan keeps that it was superseded.
    fn note_leaving(&mut self, leaving: usize) {
        let messages = &self.view.messages;
        let Some(plan) = self.plan.as_mut() else {
            return;
        };
        let own = messages
            .iter()
            .position(|message| message.execution_id == plan.execution_id);
        if own.is_none_or(|own| own < leaving)
            && self.person_turns.contains(&messages[leaving].execution_id)
        {
            plan.superseded = true;
        }
    }

    /// A steering message or a turn sent again carries on a turn already
    /// listed, so it is not a later one.
    fn plan_view(&self, messages: &[ConversationMessage]) -> Option<ConversationAgentPlan> {
        let plan = self.plan.as_ref().filter(|plan| !plan.steps.is_empty())?;
        let from = messages
            .iter()
            .position(|message| message.execution_id == plan.execution_id);
        let after = match from {
            Some(at) => &messages[at + 1..],
            None => messages,
        };
        let later = plan.superseded
            || after
                .iter()
                .any(|message| self.person_turns.contains(&message.execution_id));
        let running = messages[from.unwrap_or(0)..].iter().any(|message| {
            matches!(
                message.status,
                ConversationMessageStatus::Running | ConversationMessageStatus::Queued
            )
        });
        if later || (finished(&plan.steps) && !running) {
            return None;
        }
        Some(ConversationAgentPlan {
            version: format!("{}/{}", plan.execution_id, plan.sequence),
            execution_id: plan.execution_id.clone(),
            steps: plan.steps.clone(),
            running,
        })
    }

    fn plans_view(&self, messages: &[ConversationMessage]) -> Vec<ConversationAgentPlan> {
        listed_plans(&self.turn_plans, messages)
    }

    pub(crate) fn transcript_turn(
        conversation: &str,
        record: &InvocationRecord,
    ) -> Option<(ConversationMessage, Vec<ConversationTool>)> {
        let mut projection = Self::new(
            conversation.to_owned(),
            ConversationCapabilities::read_only(),
            None,
        );
        projection.record(record, false);
        let view = projection.read();
        let message = view
            .messages
            .into_iter()
            .find(|message| message.execution_id == record.request.execution_id.as_str())?;
        Some((message, view.tools))
    }

    fn record(&mut self, record: &InvocationRecord, restarted: bool) {
        let id = record.request.execution_id.as_str();
        if let Some((target, offset)) = steering_point(record) {
            let points = self.steering_points.entry(target.to_owned()).or_default();
            if !points.contains(&offset) {
                points.push(offset);
            }
        }
        if starts_turn(record) {
            self.person_turns.insert(id.to_owned());
        } else {
            self.person_turns.remove(id);
        }
        let index = self.ensure_message(id);
        let internal = hidden_input(record);
        // A successor turn's text opens with a notice for the model; the
        // person sees their own words, marked as sent again.
        self.view.messages[index].retried = resumed_request(record).is_some().then_some(true);
        self.view.messages[index].resumed_from = record
            .resumed_from
            .as_ref()
            .map(|source| source.as_str().to_owned());
        self.view.messages[index].resume_attempt = record.resumed_from.as_ref().and_then(|_| {
            let attempt = Resumption::of(&record.request.execution_id).attempt();
            (attempt > 0).then_some(attempt)
        });
        self.view.messages[index].user_text = if internal {
            String::new()
        } else {
            person_text(record).to_owned()
        };
        self.view.messages[index].attachments = record
            .request
            .user_message
            .images()
            .iter()
            .filter(|_| !internal)
            .map(IntoView::into_view)
            .collect();
        self.view.messages[index].uploads = record
            .request
            .user_message
            .uploads()
            .iter()
            .filter(|_| !internal)
            .map(IntoView::into_view)
            .collect();
        self.view.messages[index].files = record
            .request
            .user_message
            .files()
            .iter()
            .filter(|_| !internal)
            .map(IntoView::into_view)
            .collect();
        self.view.messages[index].artifact = record
            .request
            .user_message
            .artifact()
            .filter(|_| !internal)
            .map(|ask| ConversationArtifactAsk {
                artifact_id: ask.artifact().to_string(),
                version: ask.version(),
                quote: ask.quote().map(str::to_owned),
                comment_id: ask.comment(),
            });
        self.view.messages[index].turn_facts = record.host_facts.as_ref().and_then(turn_facts);
        self.view.messages[index].app = records::message_app(&record.request.user_message);
        self.view.messages[index].agent = records::message_agent(&record.request.user_message);
        self.view.messages[index].parts.clear();
        self.view.messages[index].retained_text = 0;
        self.tool_parts.remove(id);
        self.execution_hooks.remove(id);
        self.view.messages[index].event_count = 0;
        self.view.messages[index].steering_target = None;
        self.view.messages[index].steering_offset = None;
        self.view.messages[index].status = ConversationMessageStatus::Running;
        self.view.messages[index].error = None;
        for event in &record.events {
            self.observe(event);
        }
        let index = self.ensure_message(id);
        match injected_place(record, restarted) {
            Some((target, offset)) => {
                self.injected(id, target);
                self.view.messages[index].steering_offset = Some(offset);
            }
            None => self.view.messages[index].status = record_status(record, restarted),
        }
        self.view.messages[index].error = failure_notice(record);
        let budget = matches!(
            self.view.messages[index].status,
            ConversationMessageStatus::Failed | ConversationMessageStatus::Cancelled
        )
        .then(|| self.budget_refusals.get(id).cloned())
        .flatten();
        let budget_refused = budget.is_some();
        self.view.messages[index].budget_exhausted = budget;
        self.view.messages[index].authentication_required = (self.view.messages[index].status
            == ConversationMessageStatus::Failed)
            .then_some(record)
            .and_then(authentication_refusal)
            .map(|_| true);
        self.view.messages[index].required_work_failed = (self.view.messages[index].status
            == ConversationMessageStatus::Failed
            && (authentication_independent_failure(record)
                || usage_limit_independent_failure(record)))
        .then_some(true);
        self.view.messages[index].usage_limit = (self.view.messages[index].status
            == ConversationMessageStatus::Failed)
            .then_some(record)
            .and_then(published_usage_limit);
        if budget_refused {
            self.view.messages[index].authentication_required = None;
            self.view.messages[index].usage_limit = None;
            self.view.messages[index].required_work_failed = None;
        }
        // An ask is offered only while its execution is the one running here.
        // A settled or restarted message drops it, and so does a turn that is
        // running but not active: the gap around liveness is not an open ask.
        // `an_ask_whose_closure_never_reached_storage_is_not_offered_after_restart`,
        // `a_turn_admitted_after_open_stays_running_until_its_result`.
        let running_here = self.view.messages[index].status == ConversationMessageStatus::Running
            && self.live_here.contains(id);
        if !running_here {
            self.stop_waiting(id);
        }
        self.view.pending.retain(|value| value.execution_id != id);
    }

    pub fn read(&self) -> ConversationView {
        self.read_with_mode_change(None)
    }
    /// Where in the committed history the view was folded through: the
    /// position this projection last accepted, never a read it refused as
    /// older (`replace_committed`). `None` before any history was accepted.
    pub fn committed_cursor(&self) -> Option<CommittedCursor> {
        self.committed_position
            .as_ref()
            .map(
                |(incarnation, position, _, observed_head)| CommittedCursor {
                    incarnation: incarnation.clone(),
                    position: *position,
                    observed_head: *observed_head,
                    read_through: self.read_through,
                },
            )
    }
    pub fn read_with_mode_change(
        &self,
        change: Option<ConversationApprovalModeChangeView>,
    ) -> ConversationView {
        let mut view = self.view.clone();
        view.plan = self.plan_view(&view.messages);
        view.plans = Some(self.plans_view(&view.messages)).filter(|plans| !plans.is_empty());
        if let Some(change) = change {
            let digest = Sha256::digest(
                format!(
                    "{}:{}:{:?}",
                    change.request_id, change.requested_mode, change.status
                )
                .as_bytes(),
            );
            view.revision = format!("{}:mode:{:x}", view.revision, digest);
            view.approval_mode_change = Some(change);
        }
        // Each MCP call's UI, from its server's tools as last listed: a tool's
        // declaration is the server's, not the call's, and no harness passes it
        // through ACP (ADR 344). Filled here, before the byte budget below, and
        // folded into the revision, so a window holding this revision holds
        // these URIs: a list read after the call still reaches the window.
        let mut drawn = Sha256::new();
        let mut any = false;
        let conversation = ConversationId::new(&view.conversation_id).ok();
        for tool in &mut view.tools {
            let Some(mcp) = &mut tool.mcp else { continue };
            mcp.resource_uri = McpTool::new(mcp.server.as_str(), mcp.tool.as_str())
                .ok()
                .zip(conversation.as_ref())
                .and_then(|(call, conversation)| self.tool_uis.resource_uri(conversation, &call))
                .map(|uri| uri.as_str().to_owned());
            if let Some(uri) = &mcp.resource_uri {
                any = true;
                for part in [&tool.execution_id, &tool.tool_id, uri] {
                    drawn.update((part.len() as u64).to_be_bytes());
                    drawn.update(part.as_bytes());
                }
            }
        }
        if any {
            view.revision = format!("{}:ui:{:x}", view.revision, drawn.finalize());
        }
        view
    }
}

/// One entry of a view's review list: `key`, who asked, and the start of
/// `tool_name`, clipped at a character so its encoding (without the quotes)
/// takes at most [`MAX_REVIEW_ENTRY_TOOL_NAME_BYTES`]. The entry, encoded
/// with its comma, takes at most [`MAX_REVIEW_ENTRY_BYTES`].
pub fn review_entry(
    key: &str,
    origin: ConversationReviewKind,
    tool_name: &str,
) -> ConversationReviewEntry {
    ConversationReviewEntry {
        review: key.to_owned(),
        origin,
        tool_name: clipped_encoded(tool_name, MAX_REVIEW_ENTRY_TOOL_NAME_BYTES).to_owned(),
    }
}

/// One entry of a view's question list: `key`, and the start of `message`
/// clipped as [`review_entry`] clips a tool's name, to at most
/// [`MAX_QUESTION_ENTRY_MESSAGE_BYTES`]. The entry, encoded with its comma,
/// takes at most [`MAX_QUESTION_ENTRY_BYTES`].
pub fn question_entry(key: &str, message: &str) -> ConversationQuestionEntry {
    ConversationQuestionEntry {
        question: key.to_owned(),
        message: clipped_encoded(message, MAX_QUESTION_ENTRY_MESSAGE_BYTES).to_owned(),
    }
}

/// The start of `text`, cut at a character, whose JSON encoding (without its
/// quotes) takes at most `max` bytes.
fn clipped_encoded(text: &str, max: usize) -> &str {
    let mut end = text.len();
    loop {
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        let encoded = serde_json::to_string(&text[..end]).map_or(usize::MAX, |e| e.len());
        if encoded.saturating_sub(2) <= max {
            return &text[..end];
        }
        end -= 1;
    }
}

/// What a person is shown of one question the agent's live invocation waits
/// on, from that owner's own record, under the key the view lists it by.
pub fn agent_question(pending: &PendingQuestion) -> ConversationQuestion {
    let question = &pending.question;
    ConversationQuestion {
        question: pending.key(),
        execution_id: pending.execution_id.as_str().to_owned(),
        question_id: pending.id.as_str().to_owned(),
        message: question.message().to_owned(),
        questions: question
            .questions()
            .iter()
            .map(|asked| ConversationAsked {
                key: asked.key().to_owned(),
                prompt: asked.prompt().to_owned(),
                header: asked.header().map(str::to_owned),
                multi_select: asked.shape() == AnswerShape::Many,
                free_text: asked.free_text(),
                required: asked.required(),
                options: asked
                    .options()
                    .iter()
                    .map(|option| ConversationAnswerOption {
                        value: option.value().to_owned(),
                        label: option.label().to_owned(),
                        description: option.description().map(str::to_owned),
                    })
                    .collect(),
            })
            .collect(),
    }
}

/// What a person is shown of one review the agent's live invocation waits
/// on, from that owner's own record: none when it offers a choice reaching
/// past this one request, which no surface can show as what it is.
pub fn agent_review(review: &PendingReview) -> Option<ConversationPermission> {
    // An option says what it decides (`effect`), not how far it reaches. Live
    // offers decide one request (`once_only`, and the ACP parser admits no
    // persistent kind); one that reached further would read as one that does
    // not, so it is not offered.
    if review
        .options
        .choices()
        .iter()
        .any(|option| *option.decision().scope() != PermissionScope::request())
    {
        return None;
    }
    let content = &review.content;
    Some(ConversationPermission {
        review: content.key(),
        execution_id: review.execution_id.as_str().into(),
        permission_id: review.id.as_str().into(),
        tool_id: review.tool_id.as_str().into(),
        title: clipped(content.title().unwrap_or("Tool permission"), 512),
        tool_name: content.tool_name().into(),
        arguments_json: content.arguments_json().into(),
        origin: ConversationPermissionOrigin::Harness,
        ask: ConversationPermissionAsk::Tool,
        // The live owner holds it, so its deadline is that worker's promise.
        deadline: content
            .deadline()
            .and_then(|deadline| permission_deadline(deadline, true)),
        // A choice the harness keeps past this request follows the
        // once-only ones, so a surface's first allow (its Allow once, and
        // the desktop's ↩) never remembers anything, whatever order the
        // harness listed them in. Otherwise the harness's order.
        options: review
            .options
            .choices()
            .iter()
            .filter(|option| !option.kept_by_harness())
            .chain(
                review
                    .options
                    .choices()
                    .iter()
                    .filter(|option| option.kept_by_harness()),
            )
            .map(|option| {
                permission_option(
                    option.id().as_str(),
                    option.label(),
                    ConversationPermissionOptionEffect::view_of(option.decision().effect()),
                    option.kept_by_harness(),
                )
            })
            .collect(),
    })
}

pub fn permission_option(
    id: &str,
    label: &str,
    effect: ConversationPermissionOptionEffect,
    kept_by_harness: bool,
) -> ConversationPermissionOption {
    ConversationPermissionOption {
        id: id.into(),
        label: label.into(),
        effect,
        remembers: kept_by_harness || is_remember_option(id),
    }
}

/// Bound the complete service result after its metadata and authority additions.
pub fn bound_view(view: ConversationView) -> ConversationView {
    bound_view_within(view, MAX_VIEW_BYTES, true)
}

/// As [`bound_view`], within `limit` bytes: the view that leaves room for
/// what is added beside it after. Its interactions — the agent's reviews
/// and questions — are given up for that room only when `interactions`
/// says so; otherwise it stops short of them, over `limit` if need be.
pub fn bound_view_within(
    mut view: ConversationView,
    limit: usize,
    interactions: bool,
) -> ConversationView {
    // A fork's copied turns come before every turn of the conversation. A
    // view that leaves out earlier turns leaves them out too: they are read
    // with the earliest turns (`earlier_turns`). Shown, they would read as if
    // nothing came between them and the turns listed.
    if view.earlier {
        clear_fork_turns(&mut view);
    }
    // What gives way first is what a read gives back: older turns, then the
    // start of the one turn left, both read again as earlier turns. Only then
    // does display data go that no read returns.
    // The size is kept as each step changes one entry, measuring only that
    // entry: a view holding megabytes is not encoded whole at every step.
    // Once the running size fits, the whole is measured once to be sure.
    let mut size = encoded_len(&view);
    loop {
        let crowded = view.tools.len() > MAX_VIEW_TOOLS;
        if size <= limit && !crowded {
            size = encoded_len(&view);
            if size <= limit {
                break;
            }
        }
        let over = size > limit;
        if over
            && view
                .handoffs
                .iter()
                .any(|handoff| !handoff.turns.is_empty())
        {
            let before = encoded_len(&view.handoffs);
            if view.messages.is_empty() {
                // No turn to read before: the copied turns are counted as
                // left out, which the handoff itself says.
                for handoff in &mut view.handoffs {
                    let dropped = u32::try_from(handoff.turns.len()).unwrap_or(u32::MAX);
                    handoff.omitted_turns = handoff.omitted_turns.saturating_add(dropped);
                }
                clear_fork_turns(&mut view);
            } else {
                clear_fork_turns(&mut view);
                view.earlier = true;
            }
            size = resized(size, before, encoded_len(&view.handoffs));
            continue;
        }
        let listed = view.messages.len();
        let leaving = (listed > 1)
            .then(|| {
                giving_up(&view.messages, |message| {
                    message.status == ConversationMessageStatus::Running
                })
            })
            .map(|rows| {
                if rows.len() < listed {
                    rows
                } else {
                    rows.into_iter().skip(1).collect()
                }
            })
            .filter(|rows: &Vec<usize>| !rows.is_empty());
        if let Some(rows) = leaving {
            cut_rows(&mut view, &rows, |view, message| {
                size = removed(size, &message);
                if let Some(plans) = &mut view.plans {
                    if let Some(at) = plans
                        .iter()
                        .position(|plan| plan.execution_id == message.execution_id)
                    {
                        size = removed(size, &plans.remove(at));
                    }
                }
                view.tools.retain(|tool| {
                    let kept = tool.execution_id != message.execution_id;
                    if !kept {
                        size = removed(size, tool);
                    }
                    kept
                });
            });
            continue;
        }
        if let Some(message) = view.messages.first_mut().filter(|message| {
            over && message.starts_at.is_none()
                && (!message.user_text.is_empty()
                    || !message.attachments.is_empty()
                    || !message.files.is_empty()
                    || !message.uploads.is_empty())
        }) {
            // One turn left: its start gives way first, the person's message
            // with it, read again as an earlier turn. A message too long for a
            // page of its own could never be read again, so it is left out.
            let before = encoded_len(message);
            let pageable = input_fits_a_page(&view.conversation_id, message);
            message.user_text.clear();
            message.attachments.clear();
            message.files.clear();
            message.uploads.clear();
            if pageable {
                message.starts_at = Some(ConversationPartPosition { part: 0, byte: 0 });
                view.earlier = true;
            } else {
                view.truncated = true;
            }
            size = resized(size, before, encoded_len(message));
            continue;
        }
        if view
            .messages
            .first()
            .is_some_and(|message| message.parts.len() > 1)
        {
            size = trim_head(&mut view, size, over.then(|| size - limit));
            continue;
        }
        if over {
            // The structured result is optional display data, and so are the
            // structured changes: the same text is in the details.
            if let Some(tool) = view
                .tools
                .iter_mut()
                .find(|tool| tool.structured_content.is_some())
            {
                let before = encoded_len(tool);
                tool.structured_content = None;
                size = resized(size, before, encoded_len(tool));
                continue;
            }
            if let Some(tool) = view.tools.iter_mut().find(|tool| !tool.changes.is_empty()) {
                let before = encoded_len(tool);
                tool.changes.clear();
                tool.changes_cut = true;
                size = resized(size, before, encoded_len(tool));
                continue;
            }
            if let Some(tool) = view.tools.iter_mut().find(|tool| !tool.steps.is_empty()) {
                let before = encoded_len(tool);
                tool.steps.clear();
                tool.steps_cut = true;
                size = resized(size, before, encoded_len(tool));
                continue;
            }
            // A tool's output gives way before the reply's last words do. The
            // row says its output was cut.
            if let Some(tool) = view
                .tools
                .iter_mut()
                .find(|tool| tool.details.len() > OUTPUT_CUT.len())
            {
                let before = encoded_len(tool);
                tool.details = OUTPUT_CUT.into();
                size = resized(size, before, encoded_len(tool));
                continue;
            }
        }
        if view
            .messages
            .first()
            .is_some_and(|message| !message.parts.is_empty())
        {
            // The oldest text gives way, as much of it as the view is over:
            // the newest is what a person is reading.
            size = trim_head(&mut view, size, over.then(|| size - limit));
            continue;
        }
        // Arguments are what an app is told its call with. They yield once
        // the history has nothing left to give, and before the tool row
        // itself does: a row removed here would leave the desktop on the
        // previous state. Dropping them does not say the view was truncated.
        // The tool and its status stay, as when a structured result is left
        // out.
        if over && !transcript_can_yield(&view) {
            if let Some(tool) = view.tools.iter_mut().find(|tool| {
                tool.mcp
                    .as_ref()
                    .is_some_and(|mcp| mcp.arguments_json.is_some())
            }) {
                let before = encoded_len(tool);
                if let Some(mcp) = &mut tool.mcp {
                    mcp.arguments_json = None;
                }
                size = resized(size, before, encoded_len(tool));
                continue;
            }
        }
        // Only the interactions are left, and they are not to be given up:
        // nothing is removed, so the view is not truncated either.
        if !interactions && !gives_up_anything_but_interactions(&view) {
            break;
        }
        view.truncated = true;
        if !view.notes.is_empty() {
            // The oldest listed note yields once the transcript has nothing
            // left to give: the conversation still holds it.
            size = removed(size, &view.notes.remove(0));
        } else if !view.artifacts.is_empty() {
            // The oldest listed artifact yields once the transcript has
            // nothing left to give: the conversation still holds it.
            size = removed(size, &view.artifacts.remove(0));
        } else if !view.tools.is_empty() {
            size = removed(size, &view.tools.remove(0));
        } else if !view.pending.is_empty() {
            size = removed(size, &view.pending.remove(0));
            view.queue_complete = false;
        } else {
            // The reviews and questions listed are never given up: each entry
            // is small and of fixed size, and room for the most a view can
            // list is kept (`MAX_INTERACTION_LIST_BYTES`).
            break;
        }
    }
    if view.plans.as_ref().is_some_and(Vec::is_empty) {
        view.plans = None;
    }
    // A queued turn is listed beside its pending entry until it runs: one
    // the view does not list is said to be left out.
    if view.pending.iter().any(|pending| {
        !view
            .messages
            .iter()
            .any(|message| message.execution_id == pending.execution_id)
    }) {
        view.truncated = true;
    }
    view
}

/// Whether the person's message of `message`, with nothing of its reply,
/// fits a page of earlier turns on its own.
fn input_fits_a_page(conversation_id: &str, message: &ConversationMessage) -> bool {
    let mut page = Projection::new(
        conversation_id.to_owned(),
        ConversationCapabilities::read_only(),
        None,
    )
    .read();
    let mut input = message.clone();
    input.parts.clear();
    input.retained_text = 0;
    input.starts_at = None;
    page.messages.push(input);
    encoded_len(&page) <= MAX_VIEW_BYTES
}

/// The most turns one page of earlier turns lists, as the schema allows.
const MAX_PAGE_TURNS: usize = 128;

/// What came before `before` in `snapshot` — after `after`, when given — as
/// `conversation.readEarlier` answers: the turns nearest `before` that fit one
/// frame, each projected whole as a view projects it, then cut where the
/// points fall. `None` when a point names no turn of this history, a place
/// its turn does not have, or `after` is not before `before`. A turn with no
/// result that is not `live` — running or queued here — is shown as one a
/// restart left unresolved, as a view shows it.
pub fn earlier_turns(
    conversation_id: &str,
    snapshot: &SessionSnapshot,
    tool_uis: Arc<dyn McpToolUis>,
    before: &ConversationBound,
    after: Option<&ConversationBound>,
    live: &HashSet<String>,
) -> Option<ConversationEarlier> {
    let records = &snapshot.invocations;
    let point = |bound: &ConversationBound| match bound {
        ConversationBound::Point(point) => Some(point.clone()),
        ConversationBound::Turn(turn) => records.get(*turn).map(|record| ConversationPoint {
            execution_id: record.request.execution_id.as_str().to_owned(),
            at: None,
        }),
    };
    let before = &point(before)?;
    let after = match after {
        Some(bound) => Some(point(bound)?),
        None => None,
    };
    let after = after.as_ref();
    let find = |point: &ConversationPoint| {
        records
            .iter()
            .position(|record| record.request.execution_id.as_str() == point.execution_id)
    };
    let last = find(before)?;
    let first = match after {
        Some(after) => find(after)?,
        None => 0,
    };
    if first > last {
        return None;
    }
    let restarted = unfinished_not_live(snapshot, live);
    let mut points = steering_points(records);
    let refusals = budget_refusals(snapshot);
    let mut base = Projection::new(
        conversation_id.to_owned(),
        ConversationCapabilities::read_only(),
        None,
    )
    .read();
    let mut messages = Vec::new();
    let mut tools = Vec::new();
    let mut size = encoded_len(&base);
    let mut more = false;
    for index in (first..=last).rev() {
        let record = &records[index];
        let id = record.request.execution_id.as_str();
        let to = if index == last {
            match before.at {
                // `before` is this turn's start: nothing of it is earlier.
                None => continue,
                Some(at) => Some(at),
            }
        } else {
            None
        };
        let from = match after {
            Some(after) if index == first => after.at,
            _ => None,
        };
        if !messages.is_empty() && (size > MAX_VIEW_BYTES || messages.len() == MAX_PAGE_TURNS) {
            more = true;
            break;
        }
        let mut projection = Projection::new(
            conversation_id.to_owned(),
            ConversationCapabilities::read_only(),
            None,
        )
        .with_tool_uis(tool_uis.clone());
        if let Some(points) = points.remove(id) {
            projection.steering_points.insert(id.to_owned(), points);
        }
        if let Some(refusal) = refusals.get(id) {
            projection
                .budget_refusals
                .insert(id.to_owned(), refusal.clone());
        }
        projection.record(record, restarted.contains(id));
        let view = projection.read();
        let mut message = view
            .messages
            .into_iter()
            .find(|message| message.execution_id == id)?;
        let mut made = view.tools;
        cut_turn(&mut message, &mut made, from, to)?;
        message.turn = u32::try_from(index).unwrap_or(u32::MAX);
        size += encoded_len(&message) + 1;
        size += made.iter().map(|tool| encoded_len(tool) + 1).sum::<usize>();
        messages.push(message);
        tools.push(made);
    }
    // A fork's copied turns are the earliest of all: they come with the page
    // that reaches the start, or on a page of their own when they do not fit
    // beside it.
    let forks = (!more && after.is_none()).then(|| {
        snapshot
            .handoffs
            .iter()
            .map(records::handoff)
            .filter(|handoff| handoff.kind == ConversationHandoffKind::Fork)
            .collect::<Vec<_>>()
    });
    messages.reverse();
    tools.reverse();
    base.earlier = more;
    base.messages = messages;
    base.tools = tools.into_iter().flatten().collect();
    base.plans =
        Some(listed_plans(&turn_plans(snapshot), &base.messages)).filter(|plans| !plans.is_empty());
    let mut view = bound_view_within(base, MAX_VIEW_BYTES, true);
    let mut handoffs = Vec::new();
    if let Some(mut forks) = forks.filter(|forks| !forks.is_empty()) {
        if view.earlier {
            // Left for the page before this one's first message.
        } else if encoded_len(&view) + encoded_len(&forks) <= MAX_VIEW_BYTES {
            handoffs = forks;
        } else if view.messages.is_empty() {
            // On their own and still too long: the oldest copied turns go,
            // counted as the copy's own bound counts them.
            while encoded_len(&forks) > MAX_VIEW_BYTES {
                let Some(fork) = forks.iter_mut().find(|fork| !fork.turns.is_empty()) else {
                    break;
                };
                fork.turns.remove(0);
                fork.omitted_turns = fork.omitted_turns.saturating_add(1);
            }
            handoffs = forks;
        } else {
            view.earlier = true;
        }
    }
    Some(ConversationEarlier {
        conversation_id: conversation_id.to_owned(),
        messages: view.messages,
        tools: view.tools,
        handoffs,
        plans: view.plans,
        more: view.earlier,
        truncated: view.truncated,
    })
}

/// Keeps the part of `message` from `from` up to `to`, each a place among
/// its parts (`ConversationPoint::at`); absent means the turn's own start or
/// end. Content before `from` goes, the person's message with it, and the
/// message then starts there. Tool rows go with their parts. `None` when a
/// place is not in the turn, splits a tool call or a character, or `from`
/// comes after `to`.
fn cut_turn(
    message: &mut ConversationMessage,
    tools: &mut Vec<ConversationTool>,
    from: Option<ConversationPartPosition>,
    to: Option<ConversationPartPosition>,
) -> Option<()> {
    let fits = |at: ConversationPartPosition, parts: &[ConversationPart]| {
        if at.byte == 0 {
            return at.part <= parts.len();
        }
        parts.get(at.part).is_some_and(|part| {
            part.kind != "tool" && at.byte < part.text.len() && part.text.is_char_boundary(at.byte)
        })
    };
    if from.is_some_and(|at| !fits(at, &message.parts))
        || to.is_some_and(|at| !fits(at, &message.parts))
    {
        return None;
    }
    if from.zip(to).is_some_and(|(from, to)| from > to) {
        return None;
    }
    if from.is_some() && from == to {
        message.parts.clear();
    } else if let Some(to) = to {
        message.parts.truncate(to.part + usize::from(to.byte > 0));
        if to.byte > 0 {
            message.parts[to.part].text.truncate(to.byte);
        }
    }
    if let Some(from) = from {
        message.parts.drain(..from.part.min(message.parts.len()));
        if from.byte > 0 {
            if let Some(part) = message.parts.first_mut() {
                part.text.drain(..from.byte);
            }
        }
        message.user_text.clear();
        message.attachments.clear();
        message.files.clear();
        message.uploads.clear();
        message.starts_at = Some(from);
    }
    message.retained_text = message.parts.iter().map(|part| part.text.len()).sum();
    let calls: HashSet<&str> = message
        .parts
        .iter()
        .filter(|part| part.kind == "tool")
        .map(|part| part.tool_id.as_str())
        .collect();
    tools.retain(|tool| calls.contains(tool.tool_id.as_str()));
    Some(())
}

/// Leaves out every fork's copied turns: they are listed with the earliest
/// turns, which this view no longer shows.
fn clear_fork_turns(view: &mut ConversationView) {
    for handoff in &mut view.handoffs {
        handoff.turns.clear();
    }
}

/// Gives up the start of the first listed message's first part: `excess`
/// bytes of its text, or the whole part when that is all of it, when the part
/// is not text, or when no byte count is asked for. A tool's row goes with
/// its part. Where the message starts moves with what went, so the rest is
/// read as an earlier turn. Returns the view's size after.
///
/// Only the part is measured, never the whole message: a long turn has many
/// parts, and this runs on every read. A comma the running total misses is
/// caught by the whole-view measure before a view is returned.
fn trim_head(view: &mut ConversationView, size: usize, excess: Option<usize>) -> usize {
    view.earlier = true;
    let message = &mut view.messages[0];
    let at = message
        .starts_at
        .get_or_insert(ConversationPartPosition { part: 0, byte: 0 });
    let part = &mut message.parts[0];
    let before = encoded_len(part);
    let cut = excess
        .filter(|_| part.kind != "tool")
        .and_then(|excess| encoded_prefix(&part.text, excess));
    if let Some(start) = cut {
        // The length leaves with the text: a returned view otherwise claims
        // bytes for text it no longer contains
        // (`the_text_budget_keeps_a_running_total`).
        message.retained_text -= start;
        part.text.drain(..start);
        at.byte += start;
        return resized(size, before, encoded_len(part));
    }
    message.retained_text -= part.text.len();
    at.part += 1;
    at.byte = 0;
    let part = message.parts.remove(0);
    let mut size = removed(size, &part);
    if part.kind == "tool" {
        let execution = message.execution_id.clone();
        if let Some(row) = view
            .tools
            .iter()
            .position(|tool| tool.execution_id == execution && tool.tool_id == part.tool_id)
        {
            size = removed(size, &view.tools.remove(row));
        }
    }
    size
}

/// The bytes `value` takes encoded.
fn encoded_len<T: serde::Serialize + ?Sized>(value: &T) -> usize {
    serde_json::to_vec(value).map_or(usize::MAX, |bytes| bytes.len())
}

/// The shortest head of `text`, ending on a char boundary, whose JSON string
/// encoding is at least `bytes` long; `None` when that takes all of it. An
/// escaped character counts as its escape, so text full of quotes or control
/// characters is not cut more than the view is over.
fn encoded_prefix(text: &str, bytes: usize) -> Option<usize> {
    let mut encoded = 0;
    for (at, character) in text.char_indices() {
        if encoded >= bytes {
            return Some(at);
        }
        encoded += match character {
            '"' | '\\' | '\n' | '\r' | '\t' | '\u{8}' | '\u{c}' => 2,
            character if u32::from(character) < 0x20 => 6,
            character => character.len_utf8(),
        };
    }
    None
}

/// A view's size after one of its entries went from `before` bytes to `after`.
fn resized(size: usize, before: usize, after: usize) -> usize {
    size.saturating_sub(before).saturating_add(after)
}

/// A view's size after `entry` left a list, with the comma beside it.
fn removed<T: serde::Serialize>(size: usize, entry: &T) -> usize {
    size.saturating_sub(encoded_len(entry).saturating_add(1))
}

/// Whether `view`'s transcript still has a message, part, or linked file a
/// bound may give up.
fn transcript_can_yield(view: &ConversationView) -> bool {
    view.messages.len() > 1
        || view.messages.first().is_some_and(|message| {
            !message.parts.is_empty()
                || !message.user_text.is_empty()
                || !message.files.is_empty()
                || !message.attachments.is_empty()
        })
}

/// Whether `view` still has anything a bound may give up before its
/// interactions: its transcript, notes, artifacts, tool calls or queue.
fn gives_up_anything_but_interactions(view: &ConversationView) -> bool {
    transcript_can_yield(view)
        || view
            .handoffs
            .iter()
            .any(|handoff| !handoff.turns.is_empty())
        || !view.notes.is_empty()
        || !view.artifacts.is_empty()
        || !view.tools.is_empty()
        || !view.pending.is_empty()
}

#[cfg(test)]
#[path = "../tests/projection.rs"]
mod tests;

#[cfg(test)]
#[path = "../tests/tool_parts.rs"]
mod tool_part_tests;

#[cfg(test)]
#[path = "../tests/earlier_turns.rs"]
mod earlier_turn_tests;

#[cfg(test)]
#[path = "../tests/plan.rs"]
mod plan_tests;

fn tool_kind_name(kind: ToolKind) -> &'static str {
    match kind {
        ToolKind::Read => "read",
        ToolKind::Edit => "edit",
        ToolKind::Search => "search",
        ToolKind::Fetch => "fetch",
        ToolKind::Execute => "execute",
        ToolKind::Think => "think",
        ToolKind::Delete => "delete",
        ToolKind::Move => "move",
        ToolKind::SwitchMode => "switch_mode",
        ToolKind::Other => "other",
    }
}

fn tool_status_name(status: ToolStatus) -> &'static str {
    match status {
        ToolStatus::Pending => "pending",
        ToolStatus::Running => "running",
        ToolStatus::Completed => "completed",
        ToolStatus::Failed => "failed",
    }
}

pub(crate) fn hidden_input(record: &InvocationRecord) -> bool {
    matches!(
        record.request.user_message.sender(),
        MessageSender::Internal
    ) && nudge::settled_execution(record.request.execution_id.as_str()).is_none()
}

/// The words the person sent with a turn: a successor turn's own text opens
/// with a notice for the model, which is dropped. The queued preview and the
/// turn's message both read it here, so they never disagree.
fn person_text(record: &InvocationRecord) -> &str {
    resumed_request(record).unwrap_or_else(|| record.request.user_message.text_str())
}

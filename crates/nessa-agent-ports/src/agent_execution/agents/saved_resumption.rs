//! How saved history says that one turn continues another.
//!
//! [`saved_turns`](super::saved_turns) says which turns are owed. This says what
//! a continuation has to look like, for the engine that admits one and for the
//! check of a saved session that holds one.
#![deny(missing_docs)]

use super::saved_turns::{self, dispatched, ended_owed, stopped_owed};
use super::AgentError;
use crate::agent_execution::{
    executions::ExecutionRequest,
    sessions::{InvocationRecord, SessionSnapshot, StorageError},
};
use nessa_agent_core::fate::Owing;
use nessa_agent_domain::agent_execution::{
    executions::{ExecutionId, Resumption, SchedulingCause, SubmissionMode},
    prompts::{PromptText, UserMessage},
};
use std::collections::HashMap;

/// Opens the successor of a turn the provider had been given.
const CUT_OFF_NOTICE: &str = "[Nessa restarted while you were working on this request, so your \
last turn was cut off before it finished. Some of it may already be done: check the current \
state before repeating any step, then carry on. If the work is already finished, say so and \
stop.]\n\nThe request was:\n\n";
/// Opens the successor of a turn that never reached the provider.
const UNSENT_NOTICE: &str = "[Nessa restarted before this message reached you, so it is sent \
again now. Check the current state first: earlier work may have changed it.]\n\n";
/// Opens the successor of a turn the provider failed while working on it.
const FAILED_NOTICE: &str = "[Your last turn on this request ended early because the agent \
failed, so it is sent again now. Some of it may already be done: check the current state before \
repeating any step, then carry on. If the work is already finished, say so and stop.]\n\nThe \
request was:\n\n";
/// Opens the successor of a turn a failure kept from reaching the provider.
const HELD_NOTICE: &str = "[This message did not reach you because the agent failed before it \
could, so it is sent again now. Check the current state first: earlier work may have changed \
it.]\n\n";

/// The exact canonical successor already saved for `execution`, if any.
/// The SDK owner's saved resumption admission, forward queued admission,
/// a recorded owed stop, identity, caller,
/// initiation and the continuation request must agree. This
/// reads a relationship, not runtime completion or permission to resume; later
/// person input cannot erase an acknowledged successor. Use [`owed_turn_ids`]
/// for historical resumption eligibility and `State::unfinished`
/// for unfinished work admitted by a live Agent.
pub fn resumed_turn_id(
    history: &[InvocationRecord],
    execution: &ExecutionId,
) -> Option<ExecutionId> {
    let positions = positions(history);
    canonical_successor(history, *positions.get(execution)?, &positions)
        .map(|index| history[index].request.execution_id.clone())
}

/// For each turn of `history`, the place of its canonical successor.
pub(super) fn canonical_successors(history: &[InvocationRecord]) -> Vec<Option<usize>> {
    let positions = positions(history);
    (0..history.len())
        .map(|index| canonical_successor(history, index, &positions))
        .collect()
}

/// The id that the message of the turn `id` was sent under: what the first of its
/// turns has. `id` itself when `history` has no turn that `id` resumes.
pub fn message_id<'a>(history: &'a [InvocationRecord], id: &'a ExecutionId) -> &'a ExecutionId {
    let mut first = id;
    for record in history.iter().rev() {
        if &record.request.execution_id == first {
            first = record.resumed_from.as_ref().unwrap_or(first);
        }
    }
    first
}

fn positions(history: &[InvocationRecord]) -> HashMap<&ExecutionId, usize> {
    history
        .iter()
        .enumerate()
        .map(|(index, record)| (&record.request.execution_id, index))
        .collect()
}

/// The same saved relationship decides observation and owed supersession.
/// Inferring a cut-off is enough to propose a resume, never to prove that its
/// successor was admitted: resume records that stop before saving queued work.
fn canonical_successor(
    history: &[InvocationRecord],
    index: usize,
    positions: &HashMap<&ExecutionId, usize>,
) -> Option<usize> {
    let source = &history[index];
    let next = Resumption::of(&source.request.execution_id).successor()?;
    let successor = *positions.get(&next).filter(|&&place| place > index)?;
    let edge = source.scheduling.last()?;
    (ended_owed(source) && matches_resumption_admission(source, &history[successor], edge.cause))
        .then_some(successor)
}

fn matches_resumption_admission(
    source: &InvocationRecord,
    successor: &InvocationRecord,
    cause: SchedulingCause,
) -> bool {
    successor.resumed_from.as_ref() == Some(&source.request.execution_id)
        && successor.submission == SubmissionMode::Queued
        && successor.actor == source.actor
        && successor.initiation == source.initiation
        && Resumption::of(&source.request.execution_id)
            .successor()
            .is_some_and(|next| {
                successor_request(source, cause, next)
                    .is_ok_and(|request| request == successor.request)
            })
}

/// Validate the retained admission fact, independently of whether its source
/// is still owed today. The persistence owner supplies only a preceding source.
pub(crate) fn validate_saved_resumption(
    successor: &InvocationRecord,
    source: Option<&InvocationRecord>,
) -> Result<(), StorageError> {
    if successor.resumed_from.is_none() {
        return Ok(());
    }
    if source.is_some_and(|source| {
        source.scheduling.iter().enumerate().any(|(at, edge)| {
            stopped_owed(source, at) && matches_resumption_admission(source, successor, edge.cause)
        })
    }) {
        Ok(())
    } else {
        Err(StorageError::Corrupt(
            "resumption origin does not match a preceding resumable admission".into(),
        ))
    }
}

/// Exact saved turns whose work is owed when no local execution owns it.
/// This is the historical counterpart of `Recovery::list`, sharing its
/// supersession rules. It grants no permission or instruction to resume. An
/// exhausted chain remains owed until the host declines it; a running final
/// attempt is therefore still an exact Stop target. A turn that only lacks its
/// ending is here too, since opening the Agent has that to settle.
pub fn owed_turn_ids(snapshot: &SessionSnapshot) -> Vec<ExecutionId> {
    owed_ids(snapshot, |_| true)
}

/// What the saved history says will become of the words of turns that ended.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EndedTurns {
    /// Those of [`owed_turn_ids`] whose words are owed to the agent again. An
    /// exhausted chain is here until the host declines it.
    pub resumable: Vec<ExecutionId>,
    /// Those that will never be sent: the host stopped them before the agent was
    /// given the words, in this turn or an earlier one of its chain, and a newer
    /// message or a usage limit left them behind before anybody decided about
    /// them. Sending one again as a new message repeats nothing.
    pub unsent: Vec<ExecutionId>,
}

/// [`EndedTurns`] of a saved session, in one reading of its history.
pub fn ended_turns(snapshot: &SessionSnapshot) -> EndedTurns {
    let (owed, unsent) = saved_turns::left(snapshot);
    let id = |index: usize| snapshot.invocations[index].request.execution_id.clone();
    EndedTurns {
        resumable: owed
            .into_iter()
            .filter(|owed| matches!(owed.owing, Owing::Resume { .. }))
            .map(|owed| id(owed.index))
            .collect(),
        unsent: unsent.into_iter().map(id).collect(),
    }
}

/// Those of [`owed_turn_ids`] that had ended and do not go on: only their result
/// or ending is still to be saved (`Recovery::settle`).
pub fn finished_turn_ids(snapshot: &SessionSnapshot) -> Vec<ExecutionId> {
    owed_ids(snapshot, |owing| owing == Owing::Finish)
}

fn owed_ids(snapshot: &SessionSnapshot, wanted: impl Fn(Owing) -> bool) -> Vec<ExecutionId> {
    saved_turns::owed(snapshot, |_| false)
        .into_iter()
        .filter(|owed| wanted(owed.owing))
        .map(|owed| {
            snapshot.invocations[owed.index]
                .request
                .execution_id
                .clone()
        })
        .collect()
}

/// The notices a successor's text may open with, and whether each says the
/// provider had been given the request.
const NOTICES: [(&str, bool); 4] = [
    (CUT_OFF_NOTICE, true),
    (FAILED_NOTICE, true),
    (UNSENT_NOTICE, false),
    (HELD_NOTICE, false),
];

/// What a person asked for in `record`: its own text, or for a successor
/// turn, the original request without the notice written for the model.
/// A person's view shows this, so the notice never reads as their message
/// (`a_turn_the_provider_failed_is_sent_again_after_its_backoff`, and
/// `a_turn_owed_behind_a_pending_mode_change_is_resumed_once_it_settles` for
/// its queued preview). `None` when the turn is
/// not a successor: its text is the person's as it is.
pub fn resumed_request(record: &InvocationRecord) -> Option<&str> {
    if Resumption::of(&record.request.execution_id).attempt() == 0 {
        return None;
    }
    let mut request = record.request.user_message.text_str();
    while let Some(rest) = NOTICES
        .into_iter()
        .find_map(|(notice, _)| request.strip_prefix(notice))
    {
        request = rest;
    }
    Some(request)
}

/// The successor's request: a notice, then the original message. The images
/// of a turn the provider was given are left out, since the model has seen
/// them; a turn it never had is sent whole.
pub fn successor_request(
    record: &InvocationRecord,
    cause: SchedulingCause,
    successor: ExecutionId,
) -> Result<ExecutionRequest, AgentError> {
    let original = &record.request.user_message;
    let mut request = original.text_str();
    let mut dispatched = dispatched(record);
    while let Some((rest, reached)) = NOTICES
        .into_iter()
        .find_map(|(notice, reached)| request.strip_prefix(notice).map(|rest| (rest, reached)))
    {
        request = rest;
        dispatched |= reached;
    }
    let notice = match (dispatched, cause.stopped_by_failure()) {
        (true, false) => CUT_OFF_NOTICE,
        (false, false) => UNSENT_NOTICE,
        (true, true) => FAILED_NOTICE,
        (false, true) => HELD_NOTICE,
    };
    let room = ExecutionRequest::MAX_MESSAGE_BYTES - notice.len();
    let mut end = request.len().min(room);
    while !request.is_char_boundary(end) {
        end -= 1;
    }
    let text = PromptText::new(format!("{notice}{}", &request[..end]))
        .map_err(|error| AgentError::InvalidInput(error.to_string()))?;
    let images = if dispatched {
        Vec::new()
    } else {
        original.images().to_vec()
    };
    let message = UserMessage::new(
        Some(text),
        images,
        original.files().to_vec(),
        original.uploads().to_vec(),
    )
    .map_err(|error| AgentError::InvalidInput(error.to_string()))?
    .sent_by(original.sender().clone())
    .pressing(original.press().cloned())
    .answering(original.answered().cloned())
    .passing_on(original.person_words().to_vec())
    .map_err(|error| AgentError::InvalidInput(error.to_string()))?;
    Ok(ExecutionRequest {
        execution_id: successor,
        user_message: message,
        estimated_input_tokens: record.request.estimated_input_tokens,
        reserved_output_tokens: record.request.reserved_output_tokens,
    })
}

use super::super::{ConversationError, ConversationService, LiveConversation};
use super::host_notes::note_error;
use nessa_agent_domain::agent_execution::executions::{ExecutionId, Initiator};
use nessa_agent_ports::agent_execution::permissions::ActionContext;
use nessa_agent_ports::agent_execution::sessions::{
    HandoffKind, HostMark, NoteCandidates, NoteDelivery, NoteRecord, NoteRequest, NoteState,
    NoteText, SessionSnapshot,
};
use nessa_conversation_core::{
    step_agents::{must_leave, still_says},
    ConversationId,
};

const SURFACE: &str = "nessa";

pub(in crate::application::service) struct Telling {
    pub(in crate::application::service) key: &'static str,
    pub(in crate::application::service) current: Option<String>,
    pub(in crate::application::service) told: Option<String>,
}

fn tells(note: &NoteRecord, key: &str) -> bool {
    note.from_nessa()
        && note.mark.as_ref().is_some_and(|mark| {
            mark.key()
                .strip_prefix(key)
                .is_some_and(|rest| rest.starts_with(':'))
        })
}

fn turns_read(snapshot: &SessionSnapshot) -> Vec<&ExecutionId> {
    let opened_after = snapshot
        .handoffs
        .iter()
        .rev()
        .find(|handoff| !matches!(handoff.kind, HandoffKind::Fork { .. }))
        .and_then(|handoff| handoff.after_execution.as_ref());
    let turns = &snapshot.invocations;
    let first = opened_after
        .and_then(|last| {
            turns
                .iter()
                .position(|turn| turn.request.execution_id == *last)
        })
        .map_or(0, |at| at + 1);
    turns[first..]
        .iter()
        .filter(|turn| {
            turn.result.is_none() || turn.provider_report.is_some() || !turn.events.is_empty()
        })
        .map(|turn| &turn.request.execution_id)
        .collect()
}

pub(in crate::application::service) struct ToldNotes {
    pending: Vec<NoteRecord>,
    told: Vec<(&'static str, Option<String>)>,
}

impl ToldNotes {
    pub(in crate::application::service) fn told_before(&self, key: &str) -> Option<String> {
        self.told
            .iter()
            .find(|(entry, _)| *entry == key)
            .and_then(|(_, text)| text.clone())
    }
}

pub(in crate::application::service) fn read_notes(
    snapshot: &SessionSnapshot,
    keys: &[&'static str],
) -> (Vec<NoteRecord>, Vec<NoteRecord>, ToldNotes) {
    if snapshot.notes.is_empty() {
        return (
            Vec::new(),
            Vec::new(),
            ToldNotes {
                pending: Vec::new(),
                told: Vec::new(),
            },
        );
    }
    let states = snapshot.note_states();
    let mut marked = Vec::new();
    let mut waiting = Vec::new();
    let mut pending = Vec::new();
    for (note, state) in snapshot.notes.iter().zip(&states) {
        if *state != NoteState::Pending {
            continue;
        }
        if note.from_nessa() {
            pending.push(note.clone());
        } else if note.mark.is_some() {
            marked.push(note.clone());
        } else {
            waiting.push(note.clone());
        }
    }
    let told = if keys
        .iter()
        .any(|key| snapshot.notes.iter().any(|note| tells(note, key)))
    {
        let read = turns_read(snapshot);
        keys.iter()
            .map(|&key| {
                let text = snapshot
                    .notes
                    .iter()
                    .zip(&states)
                    .rev()
                    .find(|(note, state)| {
                        tells(note, key)
                            && matches!(state, NoteState::Assigned(turn) if read.contains(&turn))
                    })
                    .map(|(note, _)| note.text.as_str().to_owned());
                (key, text)
            })
            .collect()
    } else {
        Vec::new()
    };
    (marked, waiting, ToldNotes { pending, told })
}

impl ConversationService {
    pub(in crate::application::service) async fn tell_latest(
        &self,
        id: &ConversationId,
        live: &LiveConversation,
        told_notes: &ToldNotes,
        telling: Telling,
        candidates: &mut NoteCandidates,
    ) -> Result<(), ConversationError> {
        let Telling { key, current, told } = telling;
        let told = told.as_deref();
        let now_ms = self.inner.clock.unix_milliseconds();
        let mut waiting = Vec::new();
        let pending = told_notes.pending.iter().filter(|note| tells(note, key));
        for note in pending {
            let text = note.text.as_str();
            let says = current.as_deref().is_some_and(|current| {
                still_says(&text, &current, told.as_ref()) && !waiting.contains(&text)
            });
            if current.is_some() && note.overdue(now_ms) {
                continue;
            }
            if says {
                candidates.authorized.push(note.id.clone());
                waiting.push(text);
            } else {
                candidates.revoked.push(note.id.clone());
            }
        }
        let Some(current) = current else {
            return Ok(());
        };
        if !must_leave(&current.as_str(), told.as_ref(), &waiting) {
            return Ok(());
        }
        let request = format!("{key}:{}", uuid::Uuid::new_v4());
        let mark = HostMark::new(HostMark::NESSA, request.clone())
            .map_err(|_| ConversationError::InvalidInput)?;
        let record = super::super::load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        let owner = record.creation().creator();
        let note = live
            .agent
            .session()
            .record_note(NoteRequest {
                text: NoteText::new(current).map_err(|_| ConversationError::InvalidInput)?,
                delivery: NoteDelivery::NextTurn,
                actor: ActionContext::new(owner.as_str(), SURFACE, request)
                    .map_err(|_| ConversationError::InvalidInput)?,
                author: Initiator::Owner,
                mark: Some(mark),
            })
            .await
            .map_err(note_error)?;
        candidates.authorized.push(note.id);
        Ok(())
    }
}

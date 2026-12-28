use super::super::{conversation_session, load_conversation, ConversationService};
use crate::application::{ConversationCaller, ConversationError, ConversationFuture};
use nessa_agent_domain::agent_execution::executions::Initiator;
use nessa_agent_engine::agent_execution::sessions::{NoteRecordError, NoteWithdrawal};
use nessa_agent_ports::agent_execution::permissions::ActionContext;
use nessa_agent_ports::agent_execution::sessions::{
    CommittedSession, HostMark, NoteCandidates, NoteDelivery, NoteRecord, NoteRequest, NoteState,
    NoteText, StorageError,
};
use nessa_conversation_core::ConversationId;
use std::sync::Arc;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HostNoteVerdicts {
    pub allowed: Vec<HostMark>,
    pub withdrawn: Vec<HostMark>,
}

#[derive(Debug)]
pub enum HostNoteError {
    Full,
    Busy,
    RateLimited,
    Conversation(ConversationError),
}
impl From<ConversationError> for HostNoteError {
    fn from(error: ConversationError) -> Self {
        Self::Conversation(error)
    }
}

pub trait HostNoteGate: Send + Sync {
    fn check<'a>(
        &'a self,
        conversation: &'a ConversationId,
        marks: &'a [HostMark],
    ) -> ConversationFuture<'a, HostNoteVerdicts>;
}

impl ConversationService {
    pub fn bind_note_gate(&self, gate: Arc<dyn HostNoteGate>) {
        assert!(
            self.inner.sending.note_gate.set(gate).is_ok(),
            "note_gate wired once"
        );
    }

    pub(in crate::application::service) async fn host_note_candidates(
        &self,
        id: &ConversationId,
        waiting: &[NoteRecord],
        candidates: &mut NoteCandidates,
    ) {
        let marks: Vec<HostMark> = waiting
            .iter()
            .filter_map(|note| note.mark.clone())
            .collect();
        if marks.is_empty() {
            return;
        }
        let Some(gate) = self.inner.sending.note_gate.get() else {
            return;
        };
        let Ok(verdicts) = gate.check(id, &marks).await else {
            return;
        };
        for note in waiting {
            let Some(mark) = note.mark.as_ref() else {
                continue;
            };
            if verdicts.withdrawn.contains(mark) {
                candidates.revoked.push(note.id.clone());
            } else if verdicts.allowed.contains(mark) {
                candidates.authorized.push(note.id.clone());
            }
        }
    }

    pub async fn leave_host_note(
        &self,
        id: ConversationId,
        access: ConversationCaller,
        actor: ActionContext,
        mark: HostMark,
        text: String,
    ) -> Result<(NoteRecord, NoteState), HostNoteError> {
        let text = NoteText::new(text).map_err(|_| ConversationError::InvalidInput)?;
        let _admission = self.admit().await.map_err(ConversationError::from)?;
        let live = self.resolve(&id, &access).await?;
        let manager = live.agent.session();
        let record = manager
            .record_note(NoteRequest {
                text,
                delivery: NoteDelivery::NextTurn,
                actor,
                author: Initiator::Owner,
                mark: Some(mark),
            })
            .await
            .map_err(host_note_error)?;
        let state = manager
            .snapshot()
            .await
            .map(|snapshot| snapshot.note_state(&record))
            .ok_or(HostNoteError::Conversation(ConversationError::Unavailable))?;
        Ok((record, state))
    }

    pub async fn withdraw_host_note(
        &self,
        id: ConversationId,
        access: ConversationCaller,
        mark: HostMark,
    ) -> Result<NoteWithdrawal, ConversationError> {
        access.actor()?;
        let _admission = self.admit().await?;
        let live = self.resolve(&id, &access).await?;
        live.agent
            .session()
            .withdraw_note(&mark)
            .await
            .map_err(note_error)
    }

    pub async fn host_note_state(
        &self,
        id: ConversationId,
        access: ConversationCaller,
        mark: HostMark,
    ) -> Result<Option<NoteState>, ConversationError> {
        access.actor()?;
        let _admission = self.admit().await?;
        let record = load_conversation(self.inner.metadata.as_ref(), &id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.access().admit(&record, &access)?;
        let session_id = conversation_session(&id);
        let found = |committed: &Option<CommittedSession>| {
            committed
                .as_ref()
                .and_then(CommittedSession::snapshot)
                .and_then(|snapshot| {
                    snapshot
                        .note_marked(&mark)
                        .map(|note| snapshot.note_state(note))
                })
        };
        let mut downloaded = None;
        loop {
            let committed = self
                .inner
                .storage
                .read_committed(session_id.clone())
                .await?;
            let Some(read) = committed.as_ref() else {
                return Ok(None);
            };
            if read.id() != &session_id {
                return Err(ConversationError::Storage(StorageError::IdentityMismatch));
            }
            let state = found(&committed);
            if state.is_some()
                || read.downloaded() >= read.observed_head()
                || downloaded.is_some_and(|before| read.downloaded() <= before)
            {
                return Ok(state);
            }
            downloaded = Some(read.downloaded());
        }
    }
}

impl ConversationService {
    pub async fn conversation_gone(
        &self,
        id: ConversationId,
        access: ConversationCaller,
    ) -> Result<bool, ConversationError> {
        access.actor()?;
        let _admission = self.admit().await?;
        let Some(record) = load_conversation(self.inner.metadata.as_ref(), &id).await? else {
            return Ok(true);
        };
        if record.deletion().is_some() {
            return Ok(true);
        }
        match self
            .access()
            .admit(&record, &access)
            .map_err(ConversationError::from)
        {
            Ok(()) => Ok(false),
            Err(ConversationError::NotFound | ConversationError::Deleted) => Ok(true),
            Err(error) => Err(error),
        }
    }
}

fn host_note_error(error: NoteRecordError) -> HostNoteError {
    match error {
        NoteRecordError::Full => HostNoteError::Full,
        NoteRecordError::Busy => HostNoteError::Busy,
        NoteRecordError::RateLimited => HostNoteError::RateLimited,
        error => HostNoteError::Conversation(note_error(error)),
    }
}

pub(in crate::application::service) fn note_error(error: NoteRecordError) -> ConversationError {
    match error {
        NoteRecordError::Conflict => ConversationError::IdempotencyConflict,
        NoteRecordError::Full | NoteRecordError::Busy | NoteRecordError::RateLimited => {
            ConversationError::MessageQuotaExceeded
        }
        NoteRecordError::NotLoaded => ConversationError::Unavailable,
        NoteRecordError::Storage(error) => ConversationError::Storage(error),
    }
}

#[cfg(test)]
#[path = "../../../../tests/conversation/host_notes.rs"]
mod tests;

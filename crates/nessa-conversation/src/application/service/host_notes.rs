//! Notes the host itself leaves in a conversation, under a [`HostMark`]
//! (nessa-agent#1540): what a feature of the host, such as an issue's
//! comment relay, hands a thread with its next turn.
//!
//! ```text
//! leave_host_note(conversation, access, actor, mark, text)
//!   ──▶ the note saved under the mark, or the one already saved there
//! a turn's admission
//!   ──▶ HostNoteGate::check(conversation, marks)
//!         allowed ──▶ the turn may take it
//!         withdrawn ──▶ retired `withdrawn`
//!         neither ──▶ it waits
//! withdraw_host_note(conversation, access, mark)
//!   ──▶ withdrawn, taken by a turn, retired before, or missing
//! host_note_state(conversation, access, mark)
//!   ──▶ where the marked note stands in the committed records
//! ```
//!
//! No wire method reaches these: a client cannot set or forge a mark. This
//! module knows nothing of what a mark means; the host's gate decides that.
//! The conversation still decides, under its own lock, which notes a turn
//! takes, and a take and a withdraw are decided by that one writer.
//!
//! The statechart is `docs/state/services/gateway/issue-agent-delivery.md`.
use super::{conversation_session, load_conversation, ConversationService};
use crate::application::{ConversationCaller, ConversationError, ConversationFuture};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::permissions::ActionContext;
use nessa_sdk::application::agent_execution::sessions::{
    CommittedSession, HostMark, NoteCandidates, NoteDelivery, NoteRecord, NoteRecordError,
    NoteRequest, NoteState, NoteText, NoteWithdrawal, StorageError,
};
use nessa_sdk::domain::agent_execution::executions::Initiator;
use std::sync::Arc;

/// The host's verdict on the marked notes waiting in one conversation: which
/// a turn may take now, and which it withdrew. A mark in neither list could
/// not be decided now, and its note waits.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HostNoteVerdicts {
    /// Marks whose notes a turn may take.
    pub allowed: Vec<HostMark>,
    /// Marks whose notes are retired `withdrawn`.
    pub withdrawn: Vec<HostMark>,
}

/// Why the host's note was not left.
#[derive(Debug)]
pub enum HostNoteError {
    /// The conversation keeps its most notes, for good.
    Full,
    /// The author left its most notes for now; a later try may land.
    RateLimited,
    /// The conversation answered otherwise.
    Conversation(ConversationError),
}
impl From<ConversationError> for HostNoteError {
    fn from(error: ConversationError) -> Self {
        Self::Conversation(error)
    }
}

/// What the host says about the notes it marked, asked at each turn's
/// admission for the marked notes still pending there. It answers from its
/// own records only and never writes the conversation.
pub trait HostNoteGate: Send + Sync {
    /// The verdict on `marks`, the pending marked notes of `conversation`.
    fn check<'a>(
        &'a self,
        conversation: &'a ConversationId,
        marks: &'a [HostMark],
    ) -> ConversationFuture<'a, HostNoteVerdicts>;
}

impl ConversationService {
    /// Bind the gate a turn's admission asks about marked notes. Until one
    /// is bound, a marked note waits. A second bind is ignored.
    pub fn bind_note_gate(&self, gate: Arc<dyn HostNoteGate>) {
        let _ = self.inner.note_gate.set(gate);
    }

    /// The gate's verdict on the marked notes among `waiting`, folded into
    /// `candidates`. Without a gate, or when it cannot answer, they wait.
    pub(super) async fn host_note_candidates(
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
        let Some(gate) = self.inner.note_gate.get() else {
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

    /// Leave the host's note under `mark` in conversation `id`, opened as
    /// `access`, recording `actor` as the one whose words it carries. It
    /// waits for the next turn a person starts, under the owner's authority,
    /// and its taking is the host gate's to allow. The same mark again
    /// answers the note already saved there, whatever its text.
    ///
    /// # Errors
    /// `InvalidInput` for text outside [`NoteText`]'s bounds; `NotFound` or
    /// `Deleted` for a conversation that is not `access`'s or was deleted;
    /// [`HostNoteError::Full`] when the conversation is full;
    /// [`HostNoteError::RateLimited`] when the author is past its rate;
    /// whatever opening the conversation answers.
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
        let manager = live.agent.session_manager();
        let record = manager
            .record_note(NoteRequest {
                text,
                delivery: NoteDelivery::NextTurn,
                actor,
                author: Initiator::Owner,
                mark: Some(mark),
            })
            .await
            .map_err(|error| match error {
                NoteRecordError::Full => HostNoteError::Full,
                NoteRecordError::RateLimited => HostNoteError::RateLimited,
                error => HostNoteError::Conversation(note_error(error)),
            })?;
        let state = manager
            .snapshot()
            .await
            .map(|snapshot| snapshot.note_state(&record))
            .ok_or(HostNoteError::Conversation(ConversationError::Unavailable))?;
        Ok((record, state))
    }

    /// Ask back the host's note under `mark` in conversation `id`, decided
    /// under the lock a turn takes notes under: withdrawn if it still
    /// waited, otherwise where it already stands.
    ///
    /// # Errors
    /// As [`Self::leave_host_note`], less the text and quota.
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
            .session_manager()
            .withdraw_note(&mark)
            .await
            .map_err(note_error)
    }

    /// Where the host's note under `mark` stands in conversation `id`'s
    /// committed records, read on to their head; `None` when none is saved.
    /// Nothing is opened.
    ///
    /// # Errors
    /// `NotFound` or `Deleted` as for [`Self::leave_host_note`]; a storage
    /// failure reading the records.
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
        // As `note_status_of`: one read takes a bounded number of records,
        // so a long history is read on until the note or the head.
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
    /// Whether conversation `id` is gone for `access`: deleted, or not
    /// held. Nothing is opened.
    ///
    /// # Errors
    /// A storage failure reading the conversation's row.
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

fn note_error(error: NoteRecordError) -> ConversationError {
    match error {
        NoteRecordError::Conflict => ConversationError::IdempotencyConflict,
        NoteRecordError::Full | NoteRecordError::RateLimited => {
            ConversationError::MessageQuotaExceeded
        }
        NoteRecordError::NotLoaded => ConversationError::Unavailable,
        NoteRecordError::Storage(error) => ConversationError::Storage(error),
    }
}

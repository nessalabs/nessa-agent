use super::super::{
    conversation_session, load_conversation, ConversationService, LiveConversation,
};
use crate::application::{note_candidates, ConversationCaller, ConversationError, ShareGrants};
use nessa_agent_domain::agent_execution::executions::Initiator;
use nessa_agent_engine::agent_execution::sessions::NoteRecordError;
use nessa_agent_ports::agent_execution::permissions::ActionContext;
use nessa_agent_ports::agent_execution::sessions::{
    CommittedSession, NoteCandidates, NoteDelivery, NoteRecord, NoteRequest, NoteState, NoteText,
    StorageError,
};
use nessa_auth::domain::PrincipalId;
use nessa_conversation_core::ConversationId;
use std::sync::Arc;

impl ConversationService {
    pub fn bind_note_authors(&self, grants: Arc<dyn ShareGrants>) {
        assert!(
            self.inner.sending.note_authors.set(grants).is_ok(),
            "note_authors wired once"
        );
    }

    pub(in crate::application::service) async fn note_candidates(
        &self,
        id: &ConversationId,
        live: &LiveConversation,
    ) -> NoteCandidates {
        let Some(snapshot) = live.agent.session().snapshot().await else {
            return NoteCandidates::default();
        };
        let (marked, waiting): (Vec<NoteRecord>, Vec<NoteRecord>) = snapshot
            .notes
            .iter()
            .cloned()
            .zip(snapshot.note_states())
            .filter(|(note, state)| *state == NoteState::Pending && !note.from_nessa())
            .map(|(note, _)| note)
            .partition(|note| note.mark.is_some());
        let mut candidates = self.request_note_candidates(id, &waiting).await;
        self.host_note_candidates(id, &marked, &mut candidates)
            .await;
        self.tell_steps(id, live, &snapshot, &mut candidates).await;
        self.tell_lent_tools(id, live, &snapshot, &mut candidates)
            .await;
        candidates
    }

    async fn request_note_candidates(
        &self,
        id: &ConversationId,
        waiting: &[NoteRecord],
    ) -> NoteCandidates {
        let owners_only = || NoteCandidates {
            authorized: waiting
                .iter()
                .filter(|note| note.author == Initiator::Owner)
                .map(|note| note.id.clone())
                .collect(),
            revoked: Vec::new(),
        };
        let Some(grants) = self.inner.sending.note_authors.get() else {
            return owners_only();
        };
        note_candidates(
            self.inner.access_policy.as_ref(),
            self.inner.metadata.as_ref(),
            grants.as_ref(),
            id,
            waiting,
        )
        .await
    }

    pub async fn leave_note(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        author: Initiator,
        text: String,
        delivery: NoteDelivery,
    ) -> Result<(NoteRecord, NoteState), ConversationError> {
        let actor = caller.actor()?;
        self.leave_attributed_note(id, caller, actor, author, text, delivery)
            .await
    }

    pub async fn leave_attributed_note(
        &self,
        id: ConversationId,
        access: ConversationCaller,
        actor: ActionContext,
        author: Initiator,
        text: String,
        delivery: NoteDelivery,
    ) -> Result<(NoteRecord, NoteState), ConversationError> {
        let text = NoteText::new(text).map_err(|_| ConversationError::InvalidInput)?;
        let _admission = self.admit().await?;
        let live = self.resolve(&id, &access).await?;
        let manager = live.agent.session();
        let first = manager.snapshot().await.and_then(|snapshot| {
            snapshot
                .note(actor.principal_id(), actor.request_id())
                .map(|note| note.delivery)
        });
        let (_steady, delivery) = self.shared_note(&id, &author, delivery, first).await?;
        let record = manager
            .record_note(NoteRequest {
                text,
                delivery,
                actor,
                author,
                mark: None,
            })
            .await
            .map_err(|error| match error {
                NoteRecordError::Conflict => ConversationError::IdempotencyConflict,
                NoteRecordError::Full | NoteRecordError::Busy | NoteRecordError::RateLimited => {
                    ConversationError::MessageQuotaExceeded
                }
                NoteRecordError::NotLoaded => ConversationError::Unavailable,
                NoteRecordError::Storage(error) => ConversationError::Storage(error),
            })?;
        let state = manager
            .snapshot()
            .await
            .map(|snapshot| snapshot.note_state(&record))
            .ok_or(ConversationError::Unavailable)?;
        Ok((record, state))
    }

    pub async fn note_status(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
    ) -> Result<Option<(NoteRecord, NoteState)>, ConversationError> {
        let sender = caller.principal_id.clone();
        self.note_status_of(id, caller, &sender).await
    }

    pub async fn note_status_of(
        &self,
        id: ConversationId,
        access: ConversationCaller,
        sender: &PrincipalId,
    ) -> Result<Option<(NoteRecord, NoteState)>, ConversationError> {
        access.actor()?;
        let _admission = self.admit().await?;
        let record = load_conversation(self.inner.metadata.as_ref(), &id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.access().admit(&record, &access)?;
        let request_id = access.action_id.clone();
        let sender = sender.clone();
        let session_id = conversation_session(&id);
        let found = move |committed: &Option<CommittedSession>| {
            committed
                .as_ref()
                .and_then(CommittedSession::snapshot)
                .and_then(|snapshot| {
                    snapshot
                        .note(sender.as_str(), &request_id)
                        .map(|note| (note.clone(), snapshot.note_state(note)))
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
            let note = found(&committed);
            if note.is_some()
                || read.downloaded() >= read.observed_head()
                || downloaded.is_some_and(|before| read.downloaded() <= before)
            {
                return Ok(note);
            }
            downloaded = Some(read.downloaded());
        }
    }
}

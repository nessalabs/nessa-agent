use std::sync::Arc;

use async_trait::async_trait;
use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_agent_ports::agent_execution::commands::{
    CreationStage, CreationStorage, CreationStorageError, MutationFailure, MutationReceipt,
};
use nessa_agent_ports::agent_execution::sessions::{NoteDelivery, NoteRecord, NoteState};
use nessa_contract_sessions::methods::names;
use nessa_conversation::application::{
    ConversationCaller, ConversationError, ConversationService, RequestedConversation,
    SubmissionMode, SubmittedMessage,
};
use nessa_conversation::domain::{ChannelId, ProfileId};
use nessa_session_view::domain::ConversationApprovalMode;
use nessa_session_view::view::SubmissionReceipt;

use super::{not_answered, not_run};
use crate::door::{Commanded, Opened};
use crate::refusals::NotRun;
use crate::sending::{Fork, LeftNote, NewChats, Notes, Progress, SentTurn, Turns};

pub struct ServiceSending(pub ConversationService);

fn failure(failure: MutationFailure<ConversationError>) -> ConversationError {
    match failure {
        MutationFailure::Target(error) => error,
        MutationFailure::Conflict => ConversationError::Agent(AgentError::SubmissionConflict),
        MutationFailure::Interrupted(_) => {
            ConversationError::Agent(AgentError::SubmissionUnresolved)
        }
        MutationFailure::Storage(CreationStorageError::Storage(error)) => {
            ConversationError::Storage(error)
        }
        MutationFailure::Storage(_) | MutationFailure::TaskFault(_) => {
            ConversationError::Unavailable
        }
    }
}

fn progress(receipt: &MutationReceipt) -> Progress {
    Progress {
        stage: receipt.stage(),
        outcome: receipt.outcome(),
    }
}

fn note((note, state): (NoteRecord, NoteState)) -> LeftNote {
    LeftNote {
        id: note.id.as_str().to_owned(),
        accepted_at_ms: note.accepted_at_ms,
        state,
    }
}

fn submission(mode: SubmissionMode) -> &'static str {
    match mode {
        SubmissionMode::Queue => names::CONVERSATION_SEND,
        SubmissionMode::Steer => names::CONVERSATION_STEER,
    }
}

impl ServiceSending {
    fn commands(&self) -> Result<Arc<dyn CreationStorage>, ConversationError> {
        self.0.commands().ok_or(ConversationError::Unavailable)
    }

    async fn queue(
        &self,
        by: Commanded,
        turn: SentTurn,
    ) -> Result<SubmissionReceipt, ConversationError> {
        let Opened { chat, acting } = by.chat;
        let submitted = self
            .0
            .submit_command_for(
                self.commands()?,
                chat.clone(),
                acting.clone(),
                by.by,
                by.started,
                turn.offers_remember,
                turn.id.clone(),
                turn.message,
                turn.mode,
                turn.queued,
            )
            .await
            .map_err(failure)?;
        match submitted.delivery {
            Some(receipt) => Ok(receipt),
            None => self
                .0
                .current_submission(chat, acting, turn.id)
                .await
                .map_err(|error| ConversationError::AfterItBegan(Box::new(error))),
        }
    }

    async fn look_up(
        &self,
        by: Commanded,
        turn: String,
        said: Option<(SubmittedMessage, SubmissionMode)>,
    ) -> Result<Option<Progress>, ConversationError> {
        let Opened { chat, acting } = by.chat;
        let binding = match said {
            Some((message, mode)) => {
                ConversationService::submit_lookup(&chat, &by.by, &turn, &message, mode)?
            }
            None => ConversationService::stop_lookup(&chat, &by.by, &turn)?,
        };
        let receipt = self
            .0
            .lookup_command(self.commands()?, chat, acting, binding)
            .await
            .map_err(failure)?;
        Ok(receipt.as_ref().map(progress))
    }
}

#[async_trait]
impl NewChats for ServiceSending {
    async fn starts_in(
        &self,
        by: &ConversationCaller,
        project: Option<&ChannelId>,
    ) -> Result<ConversationApprovalMode, NotRun> {
        self.0
            .creation_default_mode(by, project)
            .await
            .map_err(not_run(names::CONVERSATION_CREATE))
    }

    async fn create(&self, chat: Opened, wanted: RequestedConversation) -> Result<(), NotRun> {
        let refused = not_run(names::CONVERSATION_CREATE);
        let commands = match self.commands() {
            Ok(commands) => commands,
            Err(error) => return Err(refused(error)),
        };
        self.0
            .create_command(commands, chat.chat, chat.acting, wanted)
            .await
            .map(|_| ())
            .map_err(|failure| refused(failure.into()))
    }

    async fn created(
        &self,
        chat: Opened,
        wanted: RequestedConversation,
    ) -> Result<Option<CreationStage>, NotRun> {
        let refused = not_answered(names::CONVERSATION_RECEIPT);
        let commands = match self.commands() {
            Ok(commands) => commands,
            Err(error) => return Err(refused(error)),
        };
        self.0
            .lookup_creation(commands, chat.chat, chat.acting, wanted)
            .await
            .map(|receipt| receipt.map(|receipt| receipt.stage()))
            .map_err(|failure| refused(failure.into()))
    }

    async fn fork(&self, chat: Opened, of: Fork) -> Result<(), NotRun> {
        let refused = not_run(names::CONVERSATION_FORK);
        let commands = match self.commands() {
            Ok(commands) => commands,
            Err(error) => return Err(refused(error)),
        };
        self.0
            .fork(
                commands,
                chat.chat,
                chat.acting,
                of.source,
                of.title,
                of.side,
            )
            .await
            .map(|_| ())
            .map_err(|failure| refused(failure.into()))
    }

    async fn set_profile(
        &self,
        chat: Opened,
        profile: ProfileId,
        if_unbound: bool,
    ) -> Result<bool, NotRun> {
        self.0
            .set_profile(chat.chat, chat.acting, profile, if_unbound)
            .await
            .map_err(not_run(names::CONVERSATION_SET_PROFILE))
    }
}

#[async_trait]
impl Turns for ServiceSending {
    async fn submit(&self, by: Commanded, turn: SentTurn) -> Result<SubmissionReceipt, NotRun> {
        let method = submission(turn.mode);
        self.queue(by, turn).await.map_err(not_run(method))
    }

    async fn submitted(
        &self,
        by: Commanded,
        turn: String,
        message: SubmittedMessage,
        mode: SubmissionMode,
    ) -> Result<Option<Progress>, NotRun> {
        self.look_up(by, turn, Some((message, mode)))
            .await
            .map_err(not_answered(names::CONVERSATION_RECEIPT))
    }

    async fn stop(&self, by: Commanded, turn: String) -> Result<Progress, NotRun> {
        let stopped = match self.commands() {
            Ok(commands) => self
                .0
                .stop_command_as(commands, by.chat.chat, by.chat.acting, by.by, turn)
                .await
                .map_err(failure),
            Err(error) => Err(error),
        };
        stopped
            .map(|receipt| progress(&receipt))
            .map_err(not_run(names::CONVERSATION_STOP))
    }

    async fn stopped(&self, by: Commanded, turn: String) -> Result<Option<Progress>, NotRun> {
        self.look_up(by, turn, None)
            .await
            .map_err(not_answered(names::CONVERSATION_RECEIPT))
    }
}

#[async_trait]
impl Notes for ServiceSending {
    async fn leave(
        &self,
        by: Commanded,
        text: String,
        delivery: NoteDelivery,
    ) -> Result<LeftNote, NotRun> {
        let left = match by.by.actor() {
            Ok(actor) => {
                let (chat, author) = (by.chat, by.started.initiator().clone());
                self.0
                    .leave_attributed_note(chat.chat, chat.acting, actor, author, text, delivery)
                    .await
            }
            Err(error) => Err(error),
        };
        left.map(note).map_err(not_run(names::CONVERSATION_MESSAGE))
    }

    async fn left(&self, by: Commanded) -> Result<Option<LeftNote>, NotRun> {
        self.0
            .note_status_of(by.chat.chat, by.chat.acting, &by.by.principal_id)
            .await
            .map(|left| left.map(note))
            .map_err(not_answered(names::CONVERSATION_MESSAGE_STATUS))
    }
}

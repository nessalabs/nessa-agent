use nessa_agent_domain::agent_execution::executions::SharedInitiator;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_gateway_frame::{AdmittedAs, Caller};
use nessa_session_view::domain::ConversationId;

use super::acting::ActsAs;
use super::artifacts::own_session;
use super::read_access::{admit_command_target, admit_conversation, peer_artifact_read};
use super::shared_chat::refuse_write;
use super::state::ProductRouteState;
use nessa_chat_artifacts::CommentReader;
use crate::conversation::application::{
    error_code, trace_refusal_causes, AccessAction, ConversationCaller,
    ConversationError,
};

pub struct ArtifactAccess(ProductRouteState);

fn code(method: &str, error: &ConversationError) -> &'static str {
    trace_refusal_causes(method, error);
    error_code(error).as_str()
}

pub(in crate::product) async fn reads_through(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    chat: &ConversationId,
) -> Result<CommentReader, &'static str> {
    admit_conversation(state, session, chat).await?;
    Ok(match peer_artifact_read(state, session, chat).await? {
        Some(()) => CommentReader::AdmittedByGrant,
        None => CommentReader::Checked,
    })
}

impl ArtifactAccess {
    pub fn over(state: ProductRouteState) -> Self {
        Self(state)
    }

    pub async fn without_a_chat(&self, caller: &Caller) -> Result<(), &'static str> {
        self.session_without_a_chat(caller.session()).await
    }

    pub async fn session_without_a_chat(
        &self,
        session: &AuthenticatedSession,
    ) -> Result<(), &'static str> {
        own_session(&self.0, session).await
    }

    pub async fn to_read(
        &self,
        caller: &Caller,
        chat: &ConversationId,
    ) -> Result<CommentReader, &'static str> {
        self.session_to_read(caller.session(), chat).await
    }

    pub async fn session_to_read(
        &self,
        session: &AuthenticatedSession,
        chat: &ConversationId,
    ) -> Result<CommentReader, &'static str> {
        reads_through(&self.0, session, chat).await
    }

    pub async fn to_change(
        &self,
        method: &str,
        caller: &Caller,
        chat: &ConversationId,
    ) -> Result<(), &'static str> {
        let session = caller.session();
        admit_command_target(&self.0, session, chat, AccessAction::Act).await?;
        refuse_write(&self.0, session, chat)
            .await
            .map_err(|error| code(method, &error))
    }

    pub async fn opens(
        &self,
        method: &str,
        caller: &Caller,
        chat: &ConversationId,
        themselves: ConversationCaller,
    ) -> Result<ConversationCaller, &'static str> {
        let acts_as = match caller.admitted_as() {
            AdmittedAs::Share { person } => {
                let service = self
                    .0
                    .conversation
                    .service
                    .as_deref()
                    .ok_or("unavailable")?;
                let person = SharedInitiator::new(person.clone()).map_err(|_| "not_allowed")?;
                ActsAs::through_a_share(service, chat, person)
                    .await
                    .map_err(|error| code(method, &error))?
            }
            AdmittedAs::Owner
            | AdmittedAs::Grant { .. }
            | AdmittedAs::Visitor { .. }
            | AdmittedAs::App { .. } => ActsAs::Themselves,
        };
        Ok(acts_as.opens(themselves))
    }
}

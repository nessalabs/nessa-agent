use super::access::{not_admitted, request_turn};
use crate::product::{
    artifact_access::reads_through, conversation::caller, state::ProductRouteState,
};
use async_trait::async_trait;
use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_chat_artifacts::{ArtifactIndexEntry, ArtifactReach, ChatArtifacts};
use nessa_chat_ports::{ChatCaller, ChatPortError};
use nessa_contract_work::shapes::ArtifactsFollowed;
use nessa_gateway_follows::{Followed, NotRead, Place, Read, Refusal, Then, Woken};
use nessa_product_values::limits::FOLLOW_ASK_AGAIN_MS;
use nessa_product_values::shapes::SessionErrorCode;
use nessa_product_values::SharedRefusal;
use nessa_session_view::domain::ConversationId;
use std::{sync::Arc, time::Duration};
use tokio::sync::watch;

const GATHERS: Duration = Duration::from_millis(250);
const ASKS_AGAIN: Duration = Duration::from_millis(FOLLOW_ASK_AGAIN_MS);

struct Kept {
    artifacts: Arc<ChatArtifacts>,
    changes: watch::Receiver<u64>,
}

pub(in crate::product) struct OneArtifact {
    state: ProductRouteState,
    kept: Option<Kept>,
    artifact: ArtifactId,
    chat: Option<ConversationId>,
}

impl OneArtifact {
    pub(in crate::product) fn new(
        state: &ProductRouteState,
        artifact: ArtifactId,
        chat: Option<ConversationId>,
    ) -> Self {
        Self {
            state: state.clone(),
            kept: kept(state),
            artifact,
            chat,
        }
    }

    async fn reach(&self, session: &AuthenticatedSession) -> Result<ArtifactReach, NotRead> {
        match &self.chat {
            Some(chat) => reach_through(&self.state, session, chat).await,
            None => Ok(ArtifactReach::Artifact),
        }
    }
}

pub(super) async fn reach_through(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    chat: &ConversationId,
) -> Result<ArtifactReach, NotRead> {
    match reads_through(state, session, chat).await {
        Ok(reader) => Ok(ArtifactReach::Chat(chat.clone(), reader)),
        Err(code) if no_such_chat(code) => Err(not_read(SessionErrorCode::SessionNotFound)),
        Err(code) => Err(not_admitted(code)),
    }
}

fn no_such_chat(code: &str) -> bool {
    [
        SessionErrorCode::SessionDeleted,
        SessionErrorCode::SessionNotFound,
    ]
    .iter()
    .any(|gone| gone.as_str() == code)
}

fn kept(state: &ProductRouteState) -> Option<Kept> {
    let artifacts = state.conversation.artifacts.clone()?;
    let changes = artifacts.artifact_store()?.changes();
    Some(Kept { artifacts, changes })
}

fn port_error_code(error: &ChatPortError) -> SessionErrorCode {
    match error {
        ChatPortError::NotFound
        | ChatPortError::ArtifactNotFound
        | ChatPortError::Unauthorized => SessionErrorCode::SessionNotFound,
        ChatPortError::Deleted => SessionErrorCode::SessionDeleted,
        ChatPortError::InvalidInput => SessionErrorCode::InvalidRequest,
        ChatPortError::MethodUnavailable => SessionErrorCode::NotSupported,
        _ => SessionErrorCode::Busy,
    }
}

#[async_trait]
impl Followed for OneArtifact {
    type Caller = AuthenticatedSession;
    type Change = ArtifactsFollowed;

    async fn changed(&mut self) -> Woken {
        let Some(kept) = &mut self.kept else {
            return Woken::Closed;
        };
        match kept.changes.changed().await {
            Ok(()) => Woken::Changed,
            Err(_) => Woken::Closed,
        }
    }

    async fn read(
        &mut self,
        session: &AuthenticatedSession,
        _: Option<&Place>,
    ) -> Result<Read<ArtifactsFollowed>, NotRead> {
        let never = NotRead::Refused(SharedRefusal::NotSupported.into());
        let kept = self.kept.as_ref().ok_or(never)?;
        let _turn = request_turn(&self.state).await?;
        let caller = caller(
            session,
            nessa_contract_work::methods::names::ARTIFACTS_FOLLOW.to_owned(),
        );
        let caller = ChatCaller::from(&caller);
        let reach = self.reach(session).await?;
        let read = kept
            .artifacts
            .artifact_through(&reach, &caller, self.artifact)
            .await;
        let newest = read.map(ArtifactIndexEntry::from);
        let newest = newest.map_err(|error| not_read(port_error_code(&error)))?;
        let shown = ArtifactsFollowed {
            version: u64::from(newest.version),
            revision: newest.change,
        };
        Ok(Read {
            then: Then::Rest {
                place: None,
                facts: Vec::new(),
                look_again: Some(ASKS_AGAIN),
            },
            ..Read::picture(shown)
        })
    }

    fn gathers(&self) -> Duration {
        GATHERS
    }
}

fn not_read(code: SessionErrorCode) -> NotRead {
    match code {
        SessionErrorCode::ArtifactNotFound
        | SessionErrorCode::SessionDeleted
        | SessionErrorCode::SessionNotFound => {
            NotRead::Refused(refusal(SessionErrorCode::ArtifactNotFound))
        }
        SessionErrorCode::InvalidRequest => NotRead::Refused(refusal(code)),
        _ => NotRead::Again(Some(refusal(code))),
    }
}

fn refusal(code: SessionErrorCode) -> Refusal {
    Refusal {
        code: code.as_str(),
        details: None,
    }
}

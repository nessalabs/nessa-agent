use std::{sync::Arc, time::Duration};

use async_trait::async_trait;
use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use nessa_auth_ports::application::session::AuthenticatedSession;
use nessa_chat_artifacts::{ArtifactIndexEntry, ArtifactReach, ChatArtifacts, CommentReader};
use nessa_chat_ports::{ChatCaller, ChatPortError};
use nessa_contract_work::shapes::ArtifactsFollowed;
use nessa_conversation::application::ConversationCaller;
use nessa_gateway_follows::{Followed, NotRead, Place, Read, Refusal, Then, Woken};
use nessa_gateway_frame::follows::Admitted;
use nessa_gateway_frame::{not_admitted, FollowCheck};
use nessa_product_values::limits::FOLLOW_ASK_AGAIN_MS;
use nessa_product_values::shapes::SessionErrorCode;
use nessa_product_values::{ErrorCode, SharedRefusal};
use nessa_session_view::domain::ConversationId;
use tokio::sync::watch;

use crate::artifacts::Closed;

const GATHERS: Duration = Duration::from_millis(250);
const ASKS_AGAIN: Duration = Duration::from_millis(FOLLOW_ASK_AGAIN_MS);

#[async_trait]
pub trait ArtifactFollowDoor: Send + Sync {
    async fn without_a_chat(&self, session: &AuthenticatedSession) -> Result<(), Closed>;

    async fn to_read(
        &self,
        session: &AuthenticatedSession,
        chat: &ConversationId,
    ) -> Result<CommentReader, Closed>;
}

pub struct ArtifactFollowCheck {
    door: Arc<dyn ArtifactFollowDoor>,
    chat: Option<ConversationId>,
}

impl ArtifactFollowCheck {
    pub fn new(door: Arc<dyn ArtifactFollowDoor>, chat: Option<ConversationId>) -> Self {
        Self { door, chat }
    }
}

#[async_trait]
impl FollowCheck for ArtifactFollowCheck {
    type Proof = ArtifactReach;

    async fn check(&self, session: &AuthenticatedSession) -> Result<ArtifactReach, NotRead> {
        match &self.chat {
            None => {
                self.door
                    .without_a_chat(session)
                    .await
                    .map_err(closed_to_not_read)?;
                Ok(ArtifactReach::Artifact)
            }
            Some(chat) => {
                let reader = self
                    .door
                    .to_read(session, chat)
                    .await
                    .map_err(closed_to_not_read)?;
                Ok(ArtifactReach::Chat(chat.clone(), reader))
            }
        }
    }
}

pub(super) fn closed_to_not_read(closed: Closed) -> NotRead {
    match closed {
        Closed::NoChat => not_read(SessionErrorCode::SessionNotFound),
        Closed::OthersChat => not_admitted(SessionErrorCode::CapabilitiesRefused.as_str()),
        Closed::Shared(refusal) => not_admitted(refusal.code()),
    }
}

struct Kept {
    artifacts: Arc<ChatArtifacts>,
    changes: watch::Receiver<u64>,
}

pub struct OneArtifact {
    kept: Option<Kept>,
    artifact: ArtifactId,
}

impl OneArtifact {
    pub fn new(artifacts: Option<Arc<ChatArtifacts>>, artifact: ArtifactId) -> Self {
        let kept = artifacts.and_then(|artifacts| {
            let changes = artifacts.artifact_store()?.changes();
            Some(Kept { artifacts, changes })
        });
        Self { kept, artifact }
    }
}

fn port_error_code(error: &ChatPortError) -> SessionErrorCode {
    match error {
        ChatPortError::NotFound | ChatPortError::ArtifactNotFound | ChatPortError::Unauthorized => {
            SessionErrorCode::SessionNotFound
        }
        ChatPortError::Deleted => SessionErrorCode::SessionDeleted,
        ChatPortError::InvalidInput => SessionErrorCode::InvalidRequest,
        ChatPortError::MethodUnavailable => SessionErrorCode::NotSupported,
        _ => SessionErrorCode::Busy,
    }
}

#[async_trait]
impl Followed for OneArtifact {
    type Caller = Admitted<ArtifactReach>;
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
        caller: &Admitted<ArtifactReach>,
        _: Option<&Place>,
    ) -> Result<Read<ArtifactsFollowed>, NotRead> {
        let never = NotRead::Refused(SharedRefusal::NotSupported.into());
        let kept = self.kept.as_ref().ok_or(never)?;
        let who = ConversationCaller::signed_in(
            &caller.session,
            nessa_contract_work::methods::names::ARTIFACTS_FOLLOW.to_owned(),
        );
        let who = ChatCaller::from(&who);
        let read = kept
            .artifacts
            .artifact_through(&caller.proof, &who, self.artifact)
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

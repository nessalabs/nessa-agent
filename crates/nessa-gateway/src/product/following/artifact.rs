use super::access::request_turn;
use crate::conversation::application::{
    error_code, ArtifactIndexEntry, ConversationError, ConversationService,
};
use crate::product::{conversation::caller, state::ProductRouteState};
use async_trait::async_trait;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_gateway_follows::{Followed, NotRead, Place, Read, Refusal, Woken};
use nessa_protocol::product::generated::{product_method, ArtifactFollowed};
use nessa_protocol::product_contract::generated::ConversationErrorCode;
use nessa_sdk::application::agent_execution::sessions::ArtifactId;
use std::{sync::Arc, time::Duration};
use tokio::sync::watch;

const GATHERS: Duration = Duration::from_millis(250);

struct Kept {
    service: Arc<ConversationService>,
    changes: watch::Receiver<u64>,
}

pub(in crate::product) struct OneArtifact {
    state: ProductRouteState,
    kept: Result<Kept, ConversationErrorCode>,
    artifact: ArtifactId,
}

impl OneArtifact {
    pub(in crate::product) fn new(state: &ProductRouteState, artifact: ArtifactId) -> Self {
        Self {
            state: state.clone(),
            kept: kept(state),
            artifact,
        }
    }
}

fn kept(state: &ProductRouteState) -> Result<Kept, ConversationErrorCode> {
    let service = state.conversation.service.clone();
    let service = service.ok_or(ConversationErrorCode::ConversationsNotConfigured)?;
    let store = service.artifact_store();
    let changes = store
        .ok_or_else(|| error_code(&ConversationError::Unavailable))?
        .changes();
    Ok(Kept { service, changes })
}

#[async_trait]
impl Followed for OneArtifact {
    type Caller = AuthenticatedSession;
    type Change = ArtifactFollowed;

    async fn changed(&mut self) -> Woken {
        let Ok(kept) = &mut self.kept else {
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
    ) -> Result<Read<ArtifactFollowed>, NotRead> {
        let kept = self.kept.as_ref();
        let kept = kept.map_err(|code| NotRead::Refused(refusal(*code)))?;
        let _turn = request_turn(&self.state).await?;
        let caller = caller(session, product_method::ARTIFACT_FOLLOW.to_owned());
        let read = kept.service.readable_artifact(&caller, self.artifact).await;
        let newest = read.map(ArtifactIndexEntry::from);
        let newest = newest.map_err(|error| not_read(error_code(&error)))?;
        Ok(Read::picture(ArtifactFollowed {
            version: u64::from(newest.version),
            change: newest.change,
        }))
    }

    fn gathers(&self) -> Duration {
        GATHERS
    }
}

fn not_read(code: ConversationErrorCode) -> NotRead {
    match code {
        ConversationErrorCode::ArtifactNotFound | ConversationErrorCode::InvalidRequest => {
            NotRead::Refused(refusal(code))
        }
        _ => NotRead::Again(Some(refusal(code))),
    }
}

fn refusal(code: ConversationErrorCode) -> Refusal {
    Refusal {
        code: code.as_str(),
        details: None,
    }
}

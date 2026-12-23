use super::access::request_turn;
use crate::conversation::application::{error_code, ArtifactIndexEntry, ConversationService};
use crate::product::{conversation::caller, state::ProductRouteState};
use async_trait::async_trait;
use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_contract_work::shapes::ArtifactFollowed;
use nessa_contract_work::shapes::ArtifactFollowed;
use nessa_gateway_follows::{Followed, NotRead, Place, Read, Refusal, Then, Woken};
use nessa_product_values::limits::FOLLOW_ASK_AGAIN_MS;
use nessa_product_values::limits::FOLLOW_ASK_AGAIN_MS;
use nessa_product_values::shapes::ConversationErrorCode;
use nessa_product_values::shapes::ConversationErrorCode;
use nessa_product_values::SharedRefusal;
use std::{sync::Arc, time::Duration};
use tokio::sync::watch;

const GATHERS: Duration = Duration::from_millis(250);
const ASKS_AGAIN: Duration = Duration::from_millis(FOLLOW_ASK_AGAIN_MS);

struct Kept {
    service: Arc<ConversationService>,
    changes: watch::Receiver<u64>,
}

pub(in crate::product) struct OneArtifact {
    state: ProductRouteState,
    kept: Option<Kept>,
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

fn kept(state: &ProductRouteState) -> Option<Kept> {
    let service = state.conversation.service.clone()?;
    let changes = service.artifact_store()?.changes();
    Some(Kept { service, changes })
}

#[async_trait]
impl Followed for OneArtifact {
    type Caller = AuthenticatedSession;
    type Change = ArtifactFollowed;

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
    ) -> Result<Read<ArtifactFollowed>, NotRead> {
        let never = NotRead::Refused(SharedRefusal::NotSupported.into());
        let kept = self.kept.as_ref().ok_or(never)?;
        let _turn = request_turn(&self.state).await?;
        let caller = caller(
            session,
            nessa_contract_work::methods::names::ARTIFACT_FOLLOW.to_owned(),
        );
        let read = kept.service.readable_artifact(&caller, self.artifact).await;
        let newest = read.map(ArtifactIndexEntry::from);
        let newest = newest.map_err(|error| not_read(error_code(&error)))?;
        let shown = ArtifactFollowed {
            version: u64::from(newest.version),
            change: newest.change,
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

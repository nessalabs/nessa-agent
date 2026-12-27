use super::{artifact::reach_through, asker::Asker, issues::Board, trying::retry_after};
use crate::conversation::application::ConversationError;
use crate::product::{artifacts::own_session, state::ProductRouteState};
use async_trait::async_trait;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_gateway_follows::{Access, Followed, NotRead, Place, Read, Refusal, Woken};
use nessa_gateway_frame::{FollowCaller, FollowGuard, FollowSource};
use nessa_product_values::SharedRefusal;
use nessa_session_view::domain::ConversationId;
use serde_json::Value;
use std::time::Duration;
use tokio::sync::SemaphorePermit;

pub(super) enum Also {
    Nothing,
    OwnSession,
    Chat(ConversationId),
    Board(Box<Board>),
}

pub(super) struct SessionAccess {
    pub state: ProductRouteState,
    pub asker: Asker,
    pub method: &'static str,
    pub also: Also,
}

#[async_trait]
impl Access for SessionAccess {
    type Caller = AuthenticatedSession;

    async fn admit(&self) -> Result<AuthenticatedSession, NotRead> {
        let _turn = request_turn(&self.state).await?;
        let session = self.asker.admit(&self.state, self.method).await?;
        match &self.also {
            Also::Nothing => {}
            Also::OwnSession => own_session(&self.state, &session)
                .await
                .map_err(not_admitted)?,
            Also::Chat(chat) => {
                reach_through(&self.state, &session, chat).await?;
            }
            Also::Board(board) => {
                board.access(&session).await?;
            }
        }
        Ok(session)
    }
}

pub(super) struct AreaFollowAccess {
    pub state: ProductRouteState,
    pub asker: Asker,
    pub method: &'static str,
    pub check: Option<FollowGuard>,
}

#[async_trait]
impl Access for AreaFollowAccess {
    type Caller = FollowCaller;

    async fn admit(&self) -> Result<FollowCaller, NotRead> {
        let _turn = request_turn(&self.state).await?;
        let session = self.asker.admit(&self.state, self.method).await?;
        match &self.check {
            Some(check) => check.admit(session).await,
            None => Ok(FollowCaller::unguarded(session)),
        }
    }
}

pub(super) struct MeteredFollowSource {
    pub state: ProductRouteState,
    pub source: FollowSource,
}

#[async_trait]
impl Followed for MeteredFollowSource {
    type Caller = FollowCaller;
    type Change = Value;

    async fn changed(&mut self) -> Woken {
        self.source.changed().await
    }

    async fn read(
        &mut self,
        caller: &FollowCaller,
        after: Option<&Place>,
    ) -> Result<Read<Value>, NotRead> {
        let _turn = request_turn(&self.state).await?;
        self.source.read(caller, after).await
    }

    fn gathers(&self) -> Duration {
        self.source.gathers()
    }
}

pub(super) async fn request_turn(
    state: &ProductRouteState,
) -> Result<SemaphorePermit<'_>, NotRead> {
    let requests = state.admission.requests().acquire().await;
    requests.map_err(|_| NotRead::Again(Some(SharedRefusal::Busy.into())))
}

pub(super) fn not_admitted(code: &'static str) -> NotRead {
    let refusal = Refusal {
        code,
        details: None,
    };
    if SharedRefusal::passes(code) {
        NotRead::Again(Some(refusal))
    } else {
        NotRead::Refused(refusal)
    }
}

#[derive(Default)]
pub(super) struct Patience {
    tries: u32,
}

impl Patience {
    pub(super) fn later(&mut self, error: &ConversationError) -> Option<NotRead> {
        let Some(wait) = retry_after(error, self.tries) else {
            self.over();
            return None;
        };
        self.tries += 1;
        Some(NotRead::Later(wait))
    }

    pub(super) fn over(&mut self) {
        self.tries = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_agent_ports::agent_execution::sessions::StorageError;

    #[test]
    fn a_follow_comes_back_later_until_its_patience_ends_and_then_starts_afresh() {
        let busy = ConversationError::Storage(StorageError::Busy);
        let mut patience = Patience::default();
        for _ in 0..2 {
            while let Some(later) = patience.later(&busy) {
                assert!(matches!(later, NotRead::Later(_)));
                assert!(patience.tries <= 6);
            }
            assert_eq!(patience.tries, 0);
        }
        assert!(patience.later(&ConversationError::NotFound).is_none());
        assert!(patience.later(&busy).is_some());
        patience.over();
        assert_eq!(patience.tries, 0);
    }
}

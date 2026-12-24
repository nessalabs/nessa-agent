use super::{artifact::reach_through, issues::Board, trying::retry_after};
use crate::conversation::application::ConversationError;
use crate::product::{artifacts::own_session, socket::admit_now, state::ProductRouteState};
use async_trait::async_trait;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_gateway_follows::{Access, NotRead, Refusal};
use nessa_product_values::{ErrorCode, SharedRefusal};
use nessa_session_view::domain::ConversationId;
use nessa_timer::clock;
use std::future::Future;
use tokio::sync::SemaphorePermit;

pub(super) enum Also {
    Nothing,
    OwnSession,
    Chat(ConversationId),
    Board(Box<Board>),
}

pub(super) struct SessionAccess {
    pub state: ProductRouteState,
    pub session: AuthenticatedSession,
    pub method: &'static str,
    pub also: Also,
}

#[async_trait]
impl Access for SessionAccess {
    type Caller = AuthenticatedSession;

    async fn admit(&self) -> Result<AuthenticatedSession, NotRead> {
        let _turn = request_turn(&self.state).await?;
        let session = admit_now(&self.state, &self.session, self.method)
            .await
            .map_err(not_admitted)?;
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
    if code == SharedRefusal::Unavailable.code() {
        NotRead::Again(Some(refusal))
    } else {
        NotRead::Refused(refusal)
    }
}

pub(super) async fn patiently<T, F>(read: impl Fn() -> F) -> Result<T, ConversationError>
where
    F: Future<Output = Result<T, ConversationError>>,
{
    let mut tries = 0;
    loop {
        let error = match read().await {
            Ok(found) => return Ok(found),
            Err(error) => error,
        };
        let Some(wait) = retry_after(&error, tries) else {
            return Err(error);
        };
        tries += 1;
        clock::sleep(wait).await;
    }
}

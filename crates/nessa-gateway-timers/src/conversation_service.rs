use async_trait::async_trait;
use nessa_contract_sessions::methods::TimersPressError;
use nessa_conversation::application::{
    error_code, ConversationCaller, ConversationService, TimerPressError,
};
use nessa_conversation::refused_command::{applied, ChatCommand};
use nessa_gateway_frame::Refused;
use nessa_product_values::{Applied, SharedRefusal};
use nessa_session_view::domain::ConversationId;

use crate::{maybe_done, not_done, ChatTimers, Press};

pub struct ServiceTimers(pub Option<ConversationService>);

#[async_trait]
impl ChatTimers for ServiceTimers {
    async fn press(
        &self,
        chat: ConversationId,
        by: ConversationCaller,
        Press {
            view,
            control,
            seen,
        }: Press,
    ) -> Result<(), Refused<TimersPressError>> {
        let service = self.0.as_ref();
        let service = service.ok_or(Refused::Shared(SharedRefusal::Unavailable))?;
        let pressed = service.press_view_timer(chat, by, view, control, seen);
        pressed.await.map_err(|error| match error {
            TimerPressError::Changed | TimerPressError::NotFound => {
                Refused::Shared(SharedRefusal::RevisionMoved { revision: None })
            }
            TimerPressError::RequestReused => Refused::Shared(SharedRefusal::RequestReused),
            TimerPressError::Chat(error) => {
                let code = error_code(&error);
                match applied(ChatCommand::Other, &error) {
                    Applied::No => not_done(code.as_str()),
                    Applied::Unknown => maybe_done(code.as_str()),
                }
            }
        })
    }
}

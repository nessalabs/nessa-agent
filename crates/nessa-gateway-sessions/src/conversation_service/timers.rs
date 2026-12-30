use async_trait::async_trait;
use nessa_contract_sessions::methods::names;
use nessa_conversation::application::{ConversationService, TimerPressError};
use nessa_conversation::refused_command::ChatCommand;
use nessa_view_timers::domain::Control;

use super::not_changed;
use crate::door::Opened;
use crate::timers::{ChatTimers, TimerNotPressed};

pub struct ServiceTimers(pub ConversationService);

#[async_trait]
impl ChatTimers for ServiceTimers {
    async fn press(
        &self,
        chat: Opened,
        view: String,
        control: Control,
        seen: u32,
    ) -> Result<(), TimerNotPressed> {
        let Opened { chat, acting } = chat;
        self.0
            .press_view_timer(chat, acting, view, control, seen)
            .await
            .map_err(|error| match error {
                TimerPressError::Changed | TimerPressError::NotFound => TimerNotPressed::Changed,
                TimerPressError::RequestReused => TimerNotPressed::RequestReused,
                TimerPressError::Chat(error) => TimerNotPressed::Chat(not_changed(
                    names::TIMERS_PRESS,
                    ChatCommand::Other,
                )(error)),
            })
    }
}

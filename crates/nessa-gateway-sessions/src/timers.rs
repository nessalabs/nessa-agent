use std::sync::Arc;

use async_trait::async_trait;
use nessa_contract_sessions::methods::{TimersPress, TimersPressError};
use nessa_contract_sessions::shapes::TimersPressParams;
use nessa_gateway_frame::{Caller, Handle, Refused, Routes};
use nessa_product_values::shapes::SessionMutationResult;
use nessa_product_values::SharedRefusal;
use nessa_view_timers::domain::Control;

use crate::door::{open, ChatDoor, NotOpened, Opened};
use crate::failed::{told, Failed};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimerNotPressed {
    Changed,
    RequestReused,
    Chat(Failed),
}

#[async_trait]
pub trait ChatTimers: Send + Sync {
    async fn press(
        &self,
        chat: Opened,
        view: String,
        control: Control,
        seen: u32,
    ) -> Result<(), TimerNotPressed>;
}

pub struct TimersArea {
    pub door: Arc<dyn ChatDoor>,
    pub timers: Arc<dyn ChatTimers>,
}

impl TimersArea {
    pub fn routes(self) -> Routes {
        Routes::new().on::<TimersPress, _>(&Arc::new(self))
    }
}

fn refused(problem: TimerNotPressed) -> Refused<TimersPressError> {
    match problem {
        TimerNotPressed::Changed => {
            Refused::Shared(SharedRefusal::RevisionMoved { revision: None })
        }
        TimerNotPressed::RequestReused => Refused::Shared(SharedRefusal::RequestReused),
        TimerNotPressed::Chat(Failed { code, applied }) => told(code.as_str(), None, applied),
    }
}

#[async_trait]
impl Handle<TimersPress> for TimersArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: TimersPressParams,
    ) -> Result<SessionMutationResult, Refused<TimersPressError>> {
        let invalid = || Refused::Shared(SharedRefusal::InvalidRequest);
        let control = Control::read(&params.control).ok_or_else(invalid)?;
        let seen = u32::try_from(params.if_revision).map_err(|_| invalid())?;
        let door = self.door.as_ref();
        let chat = open::<TimersPress>(door, caller, &params.session_id, &params.request_id)
            .await
            .map_err(NotOpened::told)?;
        self.timers
            .press(chat, params.view_id, control, seen)
            .await
            .map_err(refused)?;
        Ok(SessionMutationResult {
            request_id: params.request_id,
            applied: true,
        })
    }
}

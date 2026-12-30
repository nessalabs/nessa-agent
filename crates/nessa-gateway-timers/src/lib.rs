#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod conversation_service;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_contract_sessions::methods::{TimersPress, TimersPressError};
use nessa_contract_sessions::shapes::TimersPressParams;
use nessa_conversation::application::ConversationCaller;
use nessa_gateway_frame::{Caller, Handle, Refused, Routes};
use nessa_product_values::shapes::SessionMutationResult;
use nessa_product_values::{Method, ReadBack, SharedRefusal};
use nessa_session_view::domain::ConversationId;
use nessa_view_timers::domain::Control;

pub use conversation_service::ServiceTimers;

#[async_trait]
pub trait TimerDoor: Send + Sync {
    async fn open(
        &self,
        method: &'static str,
        caller: &Caller,
        chat: &ConversationId,
        request_id: String,
    ) -> Result<ConversationCaller, &'static str>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Press {
    pub view: String,
    pub control: Control,
    pub seen: u32,
}

#[async_trait]
pub trait ChatTimers: Send + Sync {
    async fn press(
        &self,
        chat: ConversationId,
        by: ConversationCaller,
        press: Press,
    ) -> Result<(), Refused<TimersPressError>>;
}

pub struct TimersArea {
    pub door: Arc<dyn TimerDoor>,
    pub timers: Arc<dyn ChatTimers>,
}

impl TimersArea {
    pub fn routes(self) -> Routes {
        Routes::new().on::<TimersPress, _>(&Arc::new(self))
    }
}

enum Why {
    Own(TimersPressError),
    Shared(SharedRefusal),
}

fn why(code: &str) -> Why {
    TimersPressError::from_wire(code, None).map_or_else(
        || Why::Shared(SharedRefusal::from_code(code).unwrap_or(SharedRefusal::Unavailable)),
        Why::Own,
    )
}

fn not_done(code: &str) -> Refused<TimersPressError> {
    match why(code) {
        Why::Own(own) => Refused::Because(own),
        Why::Shared(shared) => Refused::Shared(shared),
    }
}

fn maybe_done(code: &str) -> Refused<TimersPressError> {
    match why(code) {
        Why::Own(own) => Refused::Unknown(own),
        Why::Shared(shared) => Refused::UnknownShared(shared),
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
        let press = Press {
            view: params.view_id,
            control: Control::read(&params.control).ok_or_else(invalid)?,
            seen: u32::try_from(params.if_revision).map_err(|_| invalid())?,
        };
        let chat = ConversationId::new(&params.session_id).map_err(|_| invalid())?;
        let request_id = params.request_id;
        let by = self
            .door
            .open(TimersPress::NAME, caller, &chat, request_id.clone())
            .await
            .map_err(not_done)?;
        self.timers.press(chat, by, press).await?;
        Ok(SessionMutationResult {
            request_id,
            applied: true,
        })
    }
}

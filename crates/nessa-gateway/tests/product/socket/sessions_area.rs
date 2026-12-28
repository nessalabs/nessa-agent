use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_contract_people::methods::SharesListReceived;
use nessa_contract_people::methods::SharesListReceivedError;
use nessa_contract_people::shapes::{SharesListReceivedParams, SharesListReceivedResult};
use nessa_contract_sessions::methods::{SessionsAddNote, TurnsStop};
use nessa_contract_sessions::shapes::{
    SessionCommandReceipt, SessionCommandStage, SessionMessageReceipt, SessionMessageState,
    SessionsAddNoteParams, TurnsStopParams,
};
use nessa_gateway_frame::{AdmittedAs, Caller, Handle, Refused, Routes};
use nessa_product_values::{Method, SharedRefusal};
use serde_json::{json, Value};

pub(super) const STOP: &str = "turns.stop";

pub(super) fn stop(conversation: &str) -> Value {
    json!({ "sessionId": conversation, "requestId": "stop", "turnId": "run" })
}

#[derive(Clone, Copy)]
pub(super) enum Handler {
    Answers,
    Forbids,
    Breaks,
}

pub(super) struct SessionsArea {
    does: Handler,
    reached_by: Mutex<Vec<AdmittedAs>>,
}

impl SessionsArea {
    pub(super) fn routes(does: Handler) -> (Arc<Self>, Routes) {
        let area = Arc::new(Self {
            does,
            reached_by: Mutex::default(),
        });
        let routes = Routes::new()
            .on::<TurnsStop, _>(&area)
            .on::<SessionsAddNote, _>(&area)
            .on::<SharesListReceived, _>(&area);
        (area, routes)
    }

    pub(super) fn received() -> (Arc<Self>, Routes) {
        let area = Arc::new(Self {
            does: Handler::Answers,
            reached_by: Mutex::default(),
        });
        let routes = Routes::new().on::<SharesListReceived, _>(&area);
        (area, routes)
    }

    pub(super) fn reached_by(&self) -> Vec<AdmittedAs> {
        self.reached_by.lock().unwrap().clone()
    }

    fn reach<Answer, Error>(
        &self,
        caller: &Caller,
        answer: Answer,
    ) -> Result<Answer, Refused<Error>> {
        let admitted_as = caller.admitted_as().clone();
        self.reached_by.lock().unwrap().push(admitted_as);
        match self.does {
            Handler::Answers => Ok(answer),
            Handler::Forbids => Err(Refused::Shared(SharedRefusal::NotAllowed)),
            Handler::Breaks => panic!("a handler that breaks"),
        }
    }
}

#[async_trait]
impl Handle<TurnsStop> for SessionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: TurnsStopParams,
    ) -> Result<SessionCommandReceipt, Refused<<TurnsStop as Method>::Error>> {
        self.reach(
            caller,
            SessionCommandReceipt {
                request_id: params.request_id,
                stage: SessionCommandStage::Accepted,
                outcome: None,
            },
        )
    }
}

#[async_trait]
impl Handle<SharesListReceived> for SessionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: SharesListReceivedParams,
    ) -> Result<SharesListReceivedResult, Refused<SharesListReceivedError>> {
        self.reach(
            caller,
            SharesListReceivedResult {
                items: vec![],
                server_now_ms: 1,
                next: None,
            },
        )
    }
}

#[async_trait]
impl Handle<SessionsAddNote> for SessionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SessionsAddNoteParams,
    ) -> Result<SessionMessageReceipt, Refused<<SessionsAddNote as Method>::Error>> {
        self.reach(
            caller,
            SessionMessageReceipt {
                request_id: params.request_id,
                message_id: "message".to_owned(),
                accepted_at_ms: 1,
                delivery_state: SessionMessageState::Recorded,
                turn_id: None,
                retired_reason: None,
            },
        )
    }
}

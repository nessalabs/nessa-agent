use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_gateway_frame::{AdmittedAs, Caller, Handle, Refused, Routes};
use nessa_product_values::{Method, SharedRefusal};
use nessa_contract_people::shapes::{ShareReceivedParams, ShareReceivedResult};
use nessa_contract_sessions::shapes::{ConversationCommandReceipt, ConversationCommandStage, ConversationMessageParams, ConversationMessageReceipt, ConversationMessageState, ConversationStopParams};
use nessa_contract_people::methods::ShareReceived;
use nessa_contract_sessions::methods::{ConversationMessage, ConversationStop};
use nessa_contract_people::methods::ShareReceivedError;
use serde_json::{json, Value};

pub(super) const STOP: &str = "conversation.stop";

pub(super) fn stop(conversation: &str) -> Value {
    json!({ "conversationId": conversation, "requestId": "stop", "executionId": "run" })
}

pub(super) const MESSAGE: &str = "conversation.message";

pub(super) fn message(conversation: &str) -> Value {
    json!({
        "conversationId": conversation,
        "requestId": "message",
        "text": "hello",
        "delivery": "next_turn",
    })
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
            .on::<ConversationStop, _>(&area)
            .on::<ConversationMessage, _>(&area)
            .on::<ShareReceived, _>(&area);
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
impl Handle<ConversationStop> for SessionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationStopParams,
    ) -> Result<ConversationCommandReceipt, Refused<<ConversationStop as Method>::Error>> {
        self.reach(
            caller,
            ConversationCommandReceipt {
                request_id: params.request_id,
                stage: ConversationCommandStage::Accepted,
                outcome: None,
            },
        )
    }
}

#[async_trait]
impl Handle<ShareReceived> for SessionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: ShareReceivedParams,
    ) -> Result<ShareReceivedResult, Refused<ShareReceivedError>> {
        self.reach(
            caller,
            ShareReceivedResult {
                shares: vec![],
                server_now_ms: 1,
                next: None,
            },
        )
    }
}

#[async_trait]
impl Handle<ConversationMessage> for SessionsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationMessageParams,
    ) -> Result<ConversationMessageReceipt, Refused<<ConversationMessage as Method>::Error>> {
        self.reach(
            caller,
            ConversationMessageReceipt {
                request_id: params.request_id,
                message_id: "message".to_owned(),
                accepted_at_ms: 1,
                delivery_state: ConversationMessageState::Recorded,
                execution_id: None,
                retired_reason: None,
            },
        )
    }
}

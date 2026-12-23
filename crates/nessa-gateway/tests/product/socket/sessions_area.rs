use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_gateway_frame::{AdmittedAs, Caller, Handle, Refused, Routes};
use nessa_product_values::{Method, SharedRefusal};
use nessa_protocol::product::generated::{
    ConversationCommandReceipt, ConversationCommandStage, ConversationStopParams, ShareErrorCode,
    ShareReceivedParams, ShareReceivedResult,
};
use nessa_protocol::product::methods::{ConversationStop, ShareReceived};
use serde_json::{json, Value};

pub(super) const STOP: &str = "conversation.stop";

pub(super) fn stop(conversation: &str) -> Value {
    json!({ "conversationId": conversation, "requestId": "stop", "executionId": "run" })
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
    ) -> Result<ShareReceivedResult, Refused<ShareErrorCode>> {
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

use async_trait::async_trait;
use nessa_gateway_frame::Caller;
use nessa_session_view::domain::ConversationId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CameAt(pub u64);

#[async_trait]
pub trait SetAside: Send + Sync {
    async fn came(&self, caller: &Caller) -> Option<CameAt>;

    async fn answered(&self, caller: &Caller, chat: &ConversationId, request: &str, came: CameAt);

    async fn deleted(&self, caller: &Caller, chat: &ConversationId, request: &str);
}

pub struct NothingSetAside;

#[async_trait]
impl SetAside for NothingSetAside {
    async fn came(&self, _: &Caller) -> Option<CameAt> {
        None
    }

    async fn answered(&self, _: &Caller, _: &ConversationId, _: &str, _: CameAt) {}

    async fn deleted(&self, _: &Caller, _: &ConversationId, _: &str) {}
}

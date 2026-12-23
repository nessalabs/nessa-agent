use async_trait::async_trait;
use nessa_conversation::application::ConversationCaller;
use nessa_gateway_frame::{Caller, Refused};
use nessa_product_values::SharedRefusal;
use nessa_protocol::conversation::domain::ConversationId;
use nessa_protocol::product::methods::UnlistedCode;
use nessa_protocol::product_contract::generated::ConversationErrorCode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    Change,
    Erase,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opened {
    pub chat: ConversationId,
    pub acting: ConversationCaller,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shut {
    NotAllowed,
    NotSignedIn,
    Unavailable,
    Because(ConversationErrorCode),
}

#[async_trait]
pub trait ChatDoor: Send + Sync {
    async fn open(
        &self,
        caller: &Caller,
        chat: ConversationId,
        request_id: String,
        purpose: Purpose,
    ) -> Result<Opened, Shut>;
}

impl From<Shut> for Refused<UnlistedCode> {
    fn from(shut: Shut) -> Self {
        match shut {
            Shut::NotAllowed => Self::Shared(SharedRefusal::NotAllowed),
            Shut::NotSignedIn => Self::Shared(SharedRefusal::NotSignedIn),
            Shut::Unavailable => Self::Shared(SharedRefusal::Unavailable),
            Shut::Because(code) => Self::Because(UnlistedCode(code.as_str())),
        }
    }
}

pub(crate) async fn open(
    door: &dyn ChatDoor,
    caller: &Caller,
    chat: &str,
    request_id: &str,
    purpose: Purpose,
) -> Result<Opened, Refused<UnlistedCode>> {
    let chat =
        ConversationId::new(chat).map_err(|_| Refused::Shared(SharedRefusal::InvalidRequest))?;
    Ok(door
        .open(caller, chat, request_id.to_owned(), purpose)
        .await?)
}

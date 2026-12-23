use async_trait::async_trait;
use nessa_conversation::application::{AccessAction, ConversationCaller};
use nessa_gateway_frame::{Caller, Refused};
use nessa_product_values::{ErrorCode, Method, SharedRefusal};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_protocol::product::methods::UnlistedCode;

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
    Because(&'static str),
}

impl Shut {
    fn code(self) -> &'static str {
        match Refused::from(self) {
            Refused::Because(error) | Refused::Unknown(error) => error.code(),
            Refused::Shared(shared) | Refused::UnknownShared(shared) => shared.code(),
        }
    }

    pub fn told(code: &'static str) -> Self {
        [Self::NotAllowed, Self::NotSignedIn, Self::Unavailable]
            .into_iter()
            .find(|shut| shut.code() == code)
            .unwrap_or(Self::Because(code))
    }
}

#[async_trait]
pub trait ChatDoor: Send + Sync {
    async fn open(
        &self,
        method: &'static str,
        caller: &Caller,
        chat: ConversationId,
        request_id: String,
        when_deleted: AccessAction,
    ) -> Result<Opened, Shut>;
}

impl From<Shut> for Refused<UnlistedCode> {
    fn from(shut: Shut) -> Self {
        match shut {
            Shut::NotAllowed => Self::Shared(SharedRefusal::NotAllowed),
            Shut::NotSignedIn => Self::Shared(SharedRefusal::NotSignedIn),
            Shut::Unavailable => Self::Shared(SharedRefusal::Unavailable),
            Shut::Because(code) => Self::Because(UnlistedCode(code)),
        }
    }
}

pub(crate) fn themselves(caller: &Caller, action_id: String) -> ConversationCaller {
    ConversationCaller::signed_in(caller.session(), action_id)
}

pub(crate) async fn open<M: Method>(
    door: &dyn ChatDoor,
    caller: &Caller,
    chat: &str,
    request_id: &str,
    when_deleted: AccessAction,
) -> Result<Opened, Refused<UnlistedCode>> {
    let chat =
        ConversationId::new(chat).map_err(|_| Refused::Shared(SharedRefusal::InvalidRequest))?;
    Ok(door
        .open(M::NAME, caller, chat, request_id.to_owned(), when_deleted)
        .await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shut_door_is_told_by_the_code_it_was_shut_with() {
        for (shared, shut) in [
            (SharedRefusal::NotAllowed, Shut::NotAllowed),
            (SharedRefusal::NotSignedIn, Shut::NotSignedIn),
            (SharedRefusal::Unavailable, Shut::Unavailable),
        ] {
            assert_eq!(Shut::told(shared.code()), shut);
            assert_eq!(Refused::from(shut), Refused::Shared(shared));
        }
        assert_eq!(Shut::told("another_code"), Shut::Because("another_code"));
    }
}

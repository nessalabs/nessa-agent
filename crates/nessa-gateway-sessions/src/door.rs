use async_trait::async_trait;
use nessa_agent_domain::agent_execution::executions::{
    GrantInitiator, Initiation, SharedInitiator,
};
use nessa_conversation::application::{AccessAction, ConversationCaller};
use nessa_gateway_frame::{AdmittedAs, Caller, Refused};
use nessa_product_values::shapes::ConversationErrorCode;
use nessa_product_values::UnlistedCode;
use nessa_product_values::{ErrorCode, Method, ReadBack, SharedRefusal};
use nessa_session_view::domain::ConversationId;
use serde_json::Value;

use crate::refusals::shared;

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

    pub(crate) fn refused<E>(self, named: impl FnOnce(&'static str) -> Option<E>) -> Refused<E> {
        let shared = match self {
            Self::NotAllowed => SharedRefusal::NotAllowed,
            Self::NotSignedIn => SharedRefusal::NotSignedIn,
            Self::Unavailable => SharedRefusal::Unavailable,
            Self::Because(code) => {
                return named(code).map_or_else(
                    || Refused::Shared(shared(code).unwrap_or(SharedRefusal::Unavailable)),
                    Refused::Because,
                )
            }
        };
        Refused::Shared(shared)
    }

    pub(crate) fn among<E: ErrorCode, const N: usize>(self, known: [E; N]) -> Refused<E> {
        self.refused(|code| known.into_iter().find(|each| each.code() == code))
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

    async fn may_read(&self, caller: &Caller, chat: &ConversationId) -> Result<(), Shut>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Commanded {
    pub chat: Opened,
    pub by: ConversationCaller,
    pub started: Initiation,
}

impl From<Shut> for Refused<UnlistedCode> {
    fn from(shut: Shut) -> Self {
        shut.refused(|code| Some(UnlistedCode(code)))
    }
}

pub(crate) fn themselves(caller: &Caller, action_id: String) -> ConversationCaller {
    ConversationCaller::signed_in(caller.session(), action_id)
}

pub(crate) fn this_request(caller: &Caller) -> ConversationCaller {
    themselves(caller, caller.frame().to_owned())
}

pub(crate) enum NotOpened {
    BadId,
    Shut(Shut),
}

impl From<NotOpened> for Refused<UnlistedCode> {
    fn from(not_opened: NotOpened) -> Self {
        match not_opened {
            NotOpened::BadId => Refused::Shared(SharedRefusal::InvalidRequest),
            NotOpened::Shut(shut) => shut.into(),
        }
    }
}

impl From<NotOpened> for Refused<ConversationErrorCode> {
    fn from(not_opened: NotOpened) -> Self {
        match not_opened {
            NotOpened::BadId => Refused::Shared(SharedRefusal::InvalidRequest),
            NotOpened::Shut(shut) => {
                shut.refused(|code| serde_json::from_value(Value::from(code)).ok())
            }
        }
    }
}

impl NotOpened {
    pub(crate) fn told<E: ReadBack>(self) -> Refused<E> {
        match self {
            Self::BadId => Refused::Shared(SharedRefusal::InvalidRequest),
            Self::Shut(shut) => shut.refused(|code| E::from_wire(code, None)),
        }
    }
}

pub(crate) async fn open<M: Method>(
    door: &dyn ChatDoor,
    caller: &Caller,
    chat: &str,
    request_id: &str,
    when_deleted: AccessAction,
) -> Result<Opened, NotOpened> {
    let chat = ConversationId::new(chat).map_err(|_| NotOpened::BadId)?;
    door.open(M::NAME, caller, chat, request_id.to_owned(), when_deleted)
        .await
        .map_err(NotOpened::Shut)
}

fn started_by(caller: &Caller) -> Option<Initiation> {
    match caller.admitted_as() {
        AdmittedAs::Owner | AdmittedAs::App { .. } => Some(Initiation::owner()),
        AdmittedAs::Grant {
            receiver,
            policy_revision,
        } => GrantInitiator::new(receiver.as_str(), *policy_revision)
            .ok()
            .map(Initiation::grant),
        AdmittedAs::Share { person } => SharedInitiator::new(person.as_str())
            .ok()
            .map(Initiation::shared),
        AdmittedAs::Visitor { .. } => None,
    }
}

pub(crate) async fn command<M: Method>(
    door: &dyn ChatDoor,
    caller: &Caller,
    chat: &str,
    request_id: &str,
) -> Result<Commanded, NotOpened> {
    let chat = open::<M>(door, caller, chat, request_id, AccessAction::Act).await?;
    let started = started_by(caller).ok_or(NotOpened::Shut(Shut::NotAllowed))?;
    Ok(Commanded {
        chat,
        by: themselves(caller, request_id.to_owned()),
        started,
    })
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

    #[test]
    fn a_chat_that_is_not_there_keeps_its_own_code() {
        assert_eq!(
            Refused::from(NotOpened::Shut(Shut::told("conversation_not_found"))),
            Refused::Because(ConversationErrorCode::ConversationNotFound)
        );
    }
}

use nessa_contract_machines::methods::{
    MessagesFindPeopleError, MessagesGetAccessError, MessagesGetPersonError, MessagesListError,
    MessagesListTalksError, MessagesSendError,
};
use nessa_contract_machines::shapes::{
    MessagesFailedDetails, MessagesNotReadyDetails, MessagesNotSentDetails, MessagesNotSentWhy,
};
use nessa_gateway_frame::Refused;
use nessa_messages::{NotSent, Refused as Why};
use nessa_product_values::SharedRefusal;

use super::told::{cut, missing};

const LONGEST_REASON: usize = 600;

pub(super) struct Odd;

pub(super) struct Failed(pub(super) Why);

impl From<Failed> for Refused<MessagesGetAccessError> {
    fn from(_: Failed) -> Self {
        Self::Shared(SharedRefusal::Unavailable)
    }
}

macro_rules! refuses {
    ($($error:ident { $($nobody:ident)? } odd { $($odd:pat_param)|+ };)*) => {$(
        impl From<Odd> for Refused<$error> {
            fn from(Odd: Odd) -> Self {
                Self::Shared(SharedRefusal::InvalidRequest)
            }
        }

        impl From<Failed> for Refused<$error> {
            fn from(Failed(why): Failed) -> Self {
                match why {
                    Why::NotReady(part) => {
                        let details = MessagesNotReadyDetails { missing: missing(part) };
                        Self::Because($error::MessagesNotReady(details))
                    }
                    Why::Failed(words) => {
                        let details = MessagesFailedDetails { reason: cut(words, LONGEST_REASON) };
                        Self::Because($error::MessagesFailed(details))
                    }
                    $(Why::NobodyFound => Self::Because($error::$nobody),)?
                    $($odd)|+ => Odd.into(),
                }
            }
        }
    )*};
}

refuses! {
    MessagesFindPeopleError {} odd { Why::NobodyFound | Why::NoSuchMessage };
    MessagesGetPersonError {} odd { Why::NobodyFound | Why::NoSuchMessage };
    MessagesListTalksError {} odd { Why::NobodyFound | Why::NoSuchMessage };
    MessagesListError { MessagesNobodyFound } odd { Why::NoSuchMessage };
}

pub enum NotAsked {
    Shared(SharedRefusal),
    Because(NotSent),
}

impl From<Odd> for Refused<MessagesSendError> {
    fn from(Odd: Odd) -> Self {
        Self::Shared(SharedRefusal::InvalidRequest)
    }
}

impl From<NotAsked> for Refused<MessagesSendError> {
    fn from(not: NotAsked) -> Self {
        let (why, reason) = match not {
            NotAsked::Shared(refusal) => return Self::Shared(refusal),
            NotAsked::Because(NotSent::NotOnThisComputer) => {
                (MessagesNotSentWhy::NotOnThisComputer, None)
            }
            NotAsked::Because(NotSent::WaitsForTheirYes) => {
                (MessagesNotSentWhy::WaitsForTheirYes, None)
            }
            NotAsked::Because(NotSent::NotAllowed) => (MessagesNotSentWhy::NotAllowed, None),
            NotAsked::Because(NotSent::Failed(words)) => {
                (MessagesNotSentWhy::Failed, Some(cut(words, LONGEST_REASON)))
            }
        };
        let details = MessagesNotSentDetails { why, reason };
        Self::Because(MessagesSendError::MessagesNotSent(details))
    }
}

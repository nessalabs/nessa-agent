use nessa_contract_machines::methods::{
    MessagesFindPeopleError, MessagesGetAccessError, MessagesGetPersonError, MessagesListError,
    MessagesListTalksError,
};
use nessa_contract_machines::shapes::{MessagesFailedDetails, MessagesNotReadyDetails};
use nessa_gateway_frame::Refused;
use nessa_messages::Refused as Why;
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

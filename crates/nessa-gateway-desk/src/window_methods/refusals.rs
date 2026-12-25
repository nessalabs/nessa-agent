use nessa_contract_desk::methods::{WindowArrangeError, WindowClosePaneError};
use nessa_gateway_frame::Refused;
use nessa_product_values::SharedRefusal;
use nessa_workspace_windows::WindowCannot;

use super::{NotChanged, NotRead, WhyNot};

pub(super) fn not_read<E>(why: NotRead) -> Refused<E> {
    Refused::Shared(match why {
        NotRead::NoChatsHere => SharedRefusal::NotSupported,
        NotRead::NotAllowed => SharedRefusal::NotAllowed,
        NotRead::Unavailable => SharedRefusal::Unavailable,
    })
}

enum Said<E> {
    Own(E),
    Shared(SharedRefusal),
}

fn refused<E>(why: NotChanged, said: impl FnOnce(WhyNot) -> Said<E>) -> Refused<E> {
    match why {
        NotChanged::No(why) => match said(why) {
            Said::Own(error) => Refused::Because(error),
            Said::Shared(error) => Refused::Shared(error),
        },
        NotChanged::Unsure(why) => match said(why) {
            Said::Own(error) => Refused::Unknown(error),
            Said::Shared(error) => Refused::UnknownShared(error),
        },
    }
}

pub(super) fn not_arranged(why: NotChanged) -> Refused<WindowArrangeError> {
    use WindowArrangeError as Error;
    refused(why, |why| {
        Said::Own(match why {
            WhyNot::NoChatsHere => return Said::Shared(SharedRefusal::NotSupported),
            WhyNot::NotAllowed => return Said::Shared(SharedRefusal::NotAllowed),
            WhyNot::Unavailable => return Said::Shared(SharedRefusal::Unavailable),
            WhyNot::NotWrittenDown => Error::AuditUnavailable,
            WhyNot::ChatNotFound => Error::SessionNotFound,
            WhyNot::NoWindow => Error::WindowUnavailable,
            WhyNot::Busy => Error::WindowBusy,
            WhyNot::NotAnswering => Error::WindowNotAnswering,
            WhyNot::Window(WindowCannot::ConversationNotListed) => Error::SessionNotListed,
            WhyNot::Window(WindowCannot::NotOnScreen) => Error::NotOnScreen,
            WhyNot::Window(WindowCannot::TabNotFound) => Error::TabNotFound,
            WhyNot::Window(WindowCannot::NoSessionList) => Error::NoSessionList,
            WhyNot::Window(WindowCannot::NoChatFocused) => Error::NoSessionFocused,
            WhyNot::Window(WindowCannot::NoRoom) => Error::NoRoom,
            WhyNot::Window(WindowCannot::Covered) => Error::Covered,
        })
    })
}

pub(super) fn not_closed(why: NotChanged) -> Refused<WindowClosePaneError> {
    use WindowClosePaneError as Error;
    refused(why, |why| {
        Said::Own(match why {
            WhyNot::NoChatsHere => return Said::Shared(SharedRefusal::NotSupported),
            WhyNot::NotAllowed => return Said::Shared(SharedRefusal::NotAllowed),
            WhyNot::Unavailable => return Said::Shared(SharedRefusal::Unavailable),
            WhyNot::NotWrittenDown => Error::AuditUnavailable,
            WhyNot::ChatNotFound => Error::SessionNotFound,
            WhyNot::NoWindow => Error::WindowUnavailable,
            WhyNot::Busy => Error::WindowBusy,
            WhyNot::NotAnswering => Error::WindowNotAnswering,
            WhyNot::Window(WindowCannot::ConversationNotListed) => Error::SessionNotListed,
            WhyNot::Window(WindowCannot::NotOnScreen) => Error::NotOnScreen,
            WhyNot::Window(WindowCannot::TabNotFound) => Error::TabNotFound,
            WhyNot::Window(WindowCannot::NoSessionList) => Error::NoSessionList,
            WhyNot::Window(WindowCannot::NoChatFocused) => Error::NoSessionFocused,
            WhyNot::Window(WindowCannot::NoRoom) => Error::NoRoom,
            WhyNot::Window(WindowCannot::Covered) => Error::Covered,
        })
    })
}

use nessa_gateway_frame::Refused;
use nessa_product_values::SharedRefusal;
use nessa_protocol::product::generated::{TerminalResumeRuleDetails, TerminalResumeRulePart};
use nessa_protocol::product::methods::{
    TerminalAttachError, TerminalCloseError, TerminalDetachError, TerminalFitError,
    TerminalFocusError, TerminalForgetSavedError, TerminalHistoryError, TerminalInputError,
    TerminalOpenError, TerminalRenameError, TerminalSetResumeSettingsError,
};

use crate::terminal::{ResumeSettingsError, RuleError, RulePart, TerminalError};

fn unreadable<E>() -> Refused<E> {
    Refused::Shared(SharedRefusal::InvalidRequest)
}

pub(super) fn not_opened(error: TerminalError) -> Refused<TerminalOpenError> {
    use TerminalOpenError as Code;
    match error {
        TerminalError::Unavailable => Refused::Because(Code::TerminalUnavailable),
        TerminalError::NotFound => Refused::Because(Code::TerminalNotFound),
        TerminalError::Limit => Refused::Because(Code::TerminalLimit),
        TerminalError::Invalid => unreadable(),
        TerminalError::Spawn(reason) => {
            tracing::warn!(target: "nessa::terminal", %reason, "terminal did not start");
            Refused::Because(Code::TerminalStartFailed)
        }
        TerminalError::StartUnanswered => {
            tracing::warn!(
                target: "nessa::terminal",
                "terminal helper did not say in time whether the terminal started"
            );
            Refused::Unknown(Code::TerminalStartFailed)
        }
        TerminalError::Unknown
        | TerminalError::Refused
        | TerminalError::Closing
        | TerminalError::Storage(_) => Refused::Unknown(Code::TerminalUnavailable),
    }
}

pub(super) trait OfAView: Sized {
    const UNAVAILABLE: Self;
    const NOT_FOUND: Self;
    const LIMIT: Self;

    fn refused(error: TerminalError) -> Refused<Self> {
        match error {
            TerminalError::NotFound => Refused::Because(Self::NOT_FOUND),
            TerminalError::Limit => Refused::Because(Self::LIMIT),
            TerminalError::Invalid => unreadable(),
            TerminalError::Unavailable
            | TerminalError::Unknown
            | TerminalError::Refused
            | TerminalError::Closing
            | TerminalError::StartUnanswered
            | TerminalError::Spawn(_)
            | TerminalError::Storage(_) => Refused::Unknown(Self::UNAVAILABLE),
        }
    }
}

macro_rules! of_a_view {
    ($($error:ident $limit:ident)*) => {$(
        impl OfAView for $error {
            const UNAVAILABLE: Self = Self::TerminalUnavailable;
            const NOT_FOUND: Self = Self::TerminalNotFound;
            const LIMIT: Self = Self::$limit;
        }
    )*};
}

of_a_view! {
    TerminalAttachError TerminalLimit
    TerminalFocusError TerminalUnavailable
    TerminalFitError TerminalUnavailable
    TerminalDetachError TerminalUnavailable
    TerminalInputError TerminalUnavailable
    TerminalHistoryError TerminalUnavailable
}

fn not_kept(reason: &str) {
    tracing::warn!(target: "nessa::terminal", %reason, "kept program not changed");
}

pub(super) fn not_closed(error: TerminalError) -> Refused<TerminalCloseError> {
    use TerminalCloseError as Code;
    match error {
        TerminalError::NotFound => Refused::Because(Code::TerminalNotFound),
        TerminalError::Refused => Refused::Because(Code::TerminalUnavailable),
        TerminalError::Invalid => unreadable(),
        TerminalError::Storage(reason) => {
            not_kept(&reason);
            Refused::Unknown(Code::TerminalResumeStorageUnavailable)
        }
        TerminalError::Unavailable
        | TerminalError::Unknown
        | TerminalError::Limit
        | TerminalError::Closing
        | TerminalError::StartUnanswered
        | TerminalError::Spawn(_) => Refused::Unknown(Code::TerminalUnavailable),
    }
}

pub(super) fn not_renamed(error: TerminalError) -> Refused<TerminalRenameError> {
    use TerminalRenameError as Code;
    match error {
        TerminalError::NotFound => Refused::Because(Code::TerminalNotFound),
        TerminalError::Closing => Refused::Because(Code::TerminalClosing),
        TerminalError::Invalid => unreadable(),
        TerminalError::Storage(reason) => {
            not_kept(&reason);
            Refused::Unknown(Code::TerminalResumeStorageUnavailable)
        }
        TerminalError::Unavailable
        | TerminalError::Unknown
        | TerminalError::Refused
        | TerminalError::Limit
        | TerminalError::StartUnanswered
        | TerminalError::Spawn(_) => Refused::Unknown(Code::TerminalUnavailable),
    }
}

pub(super) fn not_forgotten(error: TerminalError) -> Refused<TerminalForgetSavedError> {
    use TerminalForgetSavedError as Code;
    match error {
        TerminalError::NotFound => Refused::Because(Code::TerminalNotFound),
        TerminalError::Unavailable => Refused::Because(Code::TerminalUnavailable),
        TerminalError::Invalid => unreadable(),
        TerminalError::Storage(reason) => {
            not_kept(&reason);
            Refused::Unknown(Code::TerminalResumeStorageUnavailable)
        }
        TerminalError::Unknown
        | TerminalError::Refused
        | TerminalError::Closing
        | TerminalError::Limit
        | TerminalError::StartUnanswered
        | TerminalError::Spawn(_) => Refused::Unknown(Code::TerminalUnavailable),
    }
}

pub(super) fn not_set(error: ResumeSettingsError) -> Refused<TerminalSetResumeSettingsError> {
    use TerminalSetResumeSettingsError as Code;
    match error {
        ResumeSettingsError::Unavailable => Refused::Because(Code::TerminalUnavailable),
        ResumeSettingsError::Invalid(RuleError::TooMany) => {
            Refused::Because(Code::TerminalResumeRulesLimit)
        }
        ResumeSettingsError::Invalid(RuleError::Invalid(part)) => {
            let field = match part {
                RulePart::Program => TerminalResumeRulePart::Program,
                RulePart::Folder => TerminalResumeRulePart::Folder,
                RulePart::Args => TerminalResumeRulePart::Args,
            };
            Refused::Because(Code::TerminalResumeRuleInvalid(TerminalResumeRuleDetails {
                field,
            }))
        }
        ResumeSettingsError::Storage(reason) => {
            tracing::warn!(target: "nessa::terminal", %reason, "terminal resume settings not kept");
            Refused::Unknown(Code::TerminalResumeStorageUnavailable)
        }
    }
}

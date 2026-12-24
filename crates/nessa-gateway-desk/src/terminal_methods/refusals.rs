use nessa_contract_desk::methods::{
    TerminalsAttachError, TerminalsCloseError, TerminalsDeleteSavedError, TerminalsDetachError,
    TerminalsFitError, TerminalsFocusError, TerminalsGetHistoryError, TerminalsGetTextError,
    TerminalsOpenError, TerminalsRenameError, TerminalsSetResumeSettingsError, TerminalsWriteError,
};
use nessa_contract_desk::shapes::{TerminalResumeRuleDetails, TerminalResumeRulePart};
use nessa_gateway_frame::Refused;
use nessa_product_values::SharedRefusal;

use crate::terminal::{ResumeSettingsError, RuleError, RulePart, TerminalError};

fn unreadable<E>() -> Refused<E> {
    Refused::Shared(SharedRefusal::InvalidRequest)
}

pub(super) fn not_opened(error: TerminalError) -> Refused<TerminalsOpenError> {
    use TerminalsOpenError as Code;
    match error {
        TerminalError::Unavailable => Refused::Because(Code::Unavailable),
        TerminalError::NotFound => Refused::Unknown(Code::TerminalNotFound),
        TerminalError::Limit => Refused::Because(Code::TerminalLimitReached),
        TerminalError::Invalid => unreadable(),
        TerminalError::Spawn(reason) => {
            tracing::warn!(%reason, "terminal did not start");
            Refused::Because(Code::TerminalStartFailed)
        }
        TerminalError::StartUnsure(reason) => {
            tracing::warn!(%reason, "terminal may have started");
            Refused::Unknown(Code::TerminalStartFailed)
        }
        TerminalError::Unknown
        | TerminalError::Refused
        | TerminalError::Closing
        | TerminalError::Storage(_) => Refused::Unknown(Code::Unavailable),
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
            | TerminalError::StartUnsure(_)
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
    TerminalsAttachError TerminalLimitReached
    TerminalsGetTextError TerminalLimitReached
    TerminalsFocusError Unavailable
    TerminalsFitError Unavailable
    TerminalsDetachError Unavailable
    TerminalsWriteError Unavailable
    TerminalsGetHistoryError Unavailable
}

fn not_kept(reason: &str) {
    tracing::warn!(%reason, "kept program not changed");
}

pub(super) fn not_closed(error: TerminalError) -> Refused<TerminalsCloseError> {
    use TerminalsCloseError as Code;
    match error {
        TerminalError::NotFound => Refused::Because(Code::TerminalNotFound),
        TerminalError::Refused => Refused::Because(Code::Unavailable),
        TerminalError::Invalid => unreadable(),
        TerminalError::Storage(reason) => {
            not_kept(&reason);
            Refused::Unknown(Code::TerminalResumeUnavailable)
        }
        TerminalError::Unavailable
        | TerminalError::Unknown
        | TerminalError::Limit
        | TerminalError::Closing
        | TerminalError::StartUnsure(_)
        | TerminalError::Spawn(_) => Refused::Unknown(Code::Unavailable),
    }
}

pub(super) fn not_renamed(error: TerminalError) -> Refused<TerminalsRenameError> {
    use TerminalsRenameError as Code;
    match error {
        TerminalError::NotFound => Refused::Because(Code::TerminalNotFound),
        TerminalError::Closing => Refused::Because(Code::TerminalClosing),
        TerminalError::Invalid => unreadable(),
        TerminalError::Storage(reason) => {
            not_kept(&reason);
            Refused::Unknown(Code::TerminalResumeUnavailable)
        }
        TerminalError::Unavailable
        | TerminalError::Unknown
        | TerminalError::Refused
        | TerminalError::Limit
        | TerminalError::StartUnsure(_)
        | TerminalError::Spawn(_) => Refused::Unknown(Code::Unavailable),
    }
}

pub(super) fn not_forgotten(error: TerminalError) -> Refused<TerminalsDeleteSavedError> {
    use TerminalsDeleteSavedError as Code;
    match error {
        TerminalError::NotFound => Refused::Because(Code::TerminalNotFound),
        TerminalError::Unavailable => Refused::Because(Code::Unavailable),
        TerminalError::Invalid => unreadable(),
        TerminalError::Storage(reason) => {
            not_kept(&reason);
            Refused::Unknown(Code::TerminalResumeUnavailable)
        }
        TerminalError::Unknown
        | TerminalError::Refused
        | TerminalError::Closing
        | TerminalError::Limit
        | TerminalError::StartUnsure(_)
        | TerminalError::Spawn(_) => Refused::Unknown(Code::Unavailable),
    }
}

pub(super) fn not_set(error: ResumeSettingsError) -> Refused<TerminalsSetResumeSettingsError> {
    use TerminalsSetResumeSettingsError as Code;
    match error {
        ResumeSettingsError::Unavailable => Refused::Because(Code::Unavailable),
        ResumeSettingsError::Invalid(RuleError::TooMany) => {
            Refused::Because(Code::TerminalResumeRuleLimitReached)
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
            tracing::warn!(%reason, "terminal resume settings not kept");
            Refused::Unknown(Code::TerminalResumeUnavailable)
        }
    }
}

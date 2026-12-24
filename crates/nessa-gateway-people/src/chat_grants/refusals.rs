use nessa_contract_people::methods::{GrantsListError, GrantsRevokeError, GrantsSetError};
use nessa_contract_people::shapes::SessionCapabilitiesRefusedDetails;
use nessa_conversation::application::ConversationError;
use nessa_gateway_frame::Refused;

use super::invalid;

pub(super) trait FromGrants: Sized {
    const NOT_CONFIGURED: Self;
    const UNAVAILABLE: Self;

    fn told(error: ConversationError) -> Option<Self>;

    fn asked(error: ConversationError) -> Refused<Self> {
        match error {
            ConversationError::InvalidInput => invalid(),
            error => {
                Self::told(error).map_or(Refused::Unknown(Self::UNAVAILABLE), Refused::Because)
            }
        }
    }

    fn before(error: ConversationError) -> Refused<Self> {
        match Self::asked(error) {
            Refused::Unknown(code) => Refused::Because(code),
            refused => refused,
        }
    }
}

impl FromGrants for GrantsSetError {
    const NOT_CONFIGURED: Self = Self::NotSupported;
    const UNAVAILABLE: Self = Self::Unavailable;

    fn told(error: ConversationError) -> Option<Self> {
        Some(match error {
            ConversationError::NotFound => Self::SessionNotFound,
            ConversationError::Deleted => Self::SessionDeleted,
            ConversationError::ShareTargetNotPaired => Self::DeviceNotPaired,
            ConversationError::ShareGrantChanged => Self::RevisionMoved,
            ConversationError::CapabilitiesRefused { policies } => {
                Self::CapabilitiesRefused(SessionCapabilitiesRefusedDetails { policies })
            }
            _ => return None,
        })
    }
}

impl FromGrants for GrantsRevokeError {
    const NOT_CONFIGURED: Self = Self::NotSupported;
    const UNAVAILABLE: Self = Self::Unavailable;

    fn told(error: ConversationError) -> Option<Self> {
        match error {
            ConversationError::NotFound => Some(Self::SessionNotFound),
            ConversationError::Deleted => Some(Self::SessionDeleted),
            ConversationError::ShareGrantChanged => Some(Self::RevisionMoved),
            _ => None,
        }
    }
}

impl FromGrants for GrantsListError {
    const NOT_CONFIGURED: Self = Self::NotSupported;
    const UNAVAILABLE: Self = Self::Unavailable;

    fn told(error: ConversationError) -> Option<Self> {
        match error {
            ConversationError::NotFound => Some(Self::SessionNotFound),
            ConversationError::Deleted => Some(Self::SessionDeleted),
            _ => None,
        }
    }
}

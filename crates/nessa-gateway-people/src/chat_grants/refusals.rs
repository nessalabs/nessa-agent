use nessa_conversation::application::ConversationError;
use nessa_gateway_frame::Refused;
use nessa_protocol::product::generated::ConversationCapabilitiesRefusedDetails;
use nessa_protocol::product::methods::{
    ConversationShareError, ConversationSharesError, ConversationUnshareError,
};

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

impl FromGrants for ConversationShareError {
    const NOT_CONFIGURED: Self = Self::ConversationsNotConfigured;
    const UNAVAILABLE: Self = Self::ConversationStorageUnavailable;

    fn told(error: ConversationError) -> Option<Self> {
        Some(match error {
            ConversationError::NotFound => Self::ConversationNotFound,
            ConversationError::Deleted => Self::ConversationDeleted,
            ConversationError::ShareTargetNotPaired => Self::ShareTargetNotPaired,
            ConversationError::ShareGrantChanged => Self::ShareGrantChanged,
            ConversationError::CapabilitiesRefused { policies } => {
                Self::CapabilitiesRefused(ConversationCapabilitiesRefusedDetails { policies })
            }
            _ => return None,
        })
    }
}

impl FromGrants for ConversationUnshareError {
    const NOT_CONFIGURED: Self = Self::ConversationsNotConfigured;
    const UNAVAILABLE: Self = Self::ConversationStorageUnavailable;

    fn told(error: ConversationError) -> Option<Self> {
        match error {
            ConversationError::NotFound => Some(Self::ConversationNotFound),
            ConversationError::Deleted => Some(Self::ConversationDeleted),
            ConversationError::ShareGrantChanged => Some(Self::ShareGrantChanged),
            _ => None,
        }
    }
}

impl FromGrants for ConversationSharesError {
    const NOT_CONFIGURED: Self = Self::ConversationsNotConfigured;
    const UNAVAILABLE: Self = Self::ConversationStorageUnavailable;

    fn told(error: ConversationError) -> Option<Self> {
        match error {
            ConversationError::NotFound => Some(Self::ConversationNotFound),
            ConversationError::Deleted => Some(Self::ConversationDeleted),
            _ => None,
        }
    }
}

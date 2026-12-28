use nessa_contract_people::methods::{GrantsListError, GrantsRevokeError, GrantsSetError};
use nessa_contract_people::shapes::SessionCapabilitiesRefusedDetails;
use nessa_conversation::application::ConversationError;
use nessa_gateway_frame::{reason, Reason, Refused};
use nessa_product_values::SharedRefusal;

use super::invalid;

pub(super) trait FromGrants: Sized {
    fn told(error: ConversationError) -> Option<Reason<Self>>;

    fn asked(error: ConversationError) -> Refused<Self> {
        match error {
            ConversationError::InvalidInput => invalid(),
            error => Self::told(error).map_or(
                Refused::UnknownShared(SharedRefusal::Unavailable),
                Refused::nothing_done,
            ),
        }
    }

    fn before(error: ConversationError) -> Refused<Self> {
        match Self::asked(error) {
            Refused::Unknown(code) => Refused::Because(code),
            Refused::UnknownShared(shared) => Refused::Shared(shared),
            refused => refused,
        }
    }
}

impl FromGrants for GrantsSetError {
    fn told(error: ConversationError) -> Option<Reason<Self>> {
        Some(match error {
            ConversationError::NotFound => reason!(Self, SessionNotFound),
            ConversationError::Deleted => reason!(Self, SessionDeleted),
            ConversationError::ShareTargetNotPaired => reason!(Self, DeviceNotPaired),
            ConversationError::ShareGrantChanged => reason!(Self, RevisionMoved),
            ConversationError::CapabilitiesRefused { policies } => Reason::Own(
                Self::CapabilitiesRefused(SessionCapabilitiesRefusedDetails { policies }),
            ),
            _ => return None,
        })
    }
}

impl FromGrants for GrantsRevokeError {
    fn told(error: ConversationError) -> Option<Reason<Self>> {
        match error {
            ConversationError::NotFound => Some(reason!(Self, SessionNotFound)),
            ConversationError::Deleted => Some(reason!(Self, SessionDeleted)),
            ConversationError::ShareGrantChanged => Some(reason!(Self, RevisionMoved)),
            _ => None,
        }
    }
}

impl FromGrants for GrantsListError {
    fn told(error: ConversationError) -> Option<Reason<Self>> {
        match error {
            ConversationError::NotFound => Some(reason!(Self, SessionNotFound)),
            ConversationError::Deleted => Some(reason!(Self, SessionDeleted)),
            _ => None,
        }
    }
}

use crate::domain::{AwayError, ChatCard};
use nessa_away_core::{ChatCopy, CopyStands};
use nessa_contract_machines::shapes::{self, SessionCopyErrorCode, SessionCopyStands};
use nessa_conversation_core::approval_mode::ApprovalMode as Preset;
use nessa_product_values::shapes::ApprovalMode;

pub(crate) fn told(copy: Option<ChatCopy>, agents: Option<Vec<String>>) -> shapes::SessionCopy {
    shapes::SessionCopy {
        stands: match copy.map(|copy| copy.stands()) {
            None => SessionCopyStands::None,
            Some(CopyStands::Held) => SessionCopyStands::Held,
            Some(CopyStands::Open) => SessionCopyStands::Open,
        },
        trip: copy.map(|copy| copy.trip().into()),
        agents,
    }
}

pub(super) fn heard(copy: &shapes::SessionCopy) -> Result<Option<ChatCopy>, AwayError> {
    let odd = || AwayError::Unreadable("a copy that contradicts itself".into());
    let (stands, trip) = match (copy.stands, copy.trip) {
        (SessionCopyStands::None, None) => return Ok(None),
        (SessionCopyStands::Held, Some(trip)) => (CopyStands::Held, trip),
        (SessionCopyStands::Open, Some(trip)) => (CopyStands::Open, trip),
        _ => return Err(odd()),
    };
    let trip = u32::try_from(trip).map_err(|_| odd())?;
    ChatCopy::restored(stands, trip).map(Some).ok_or_else(odd)
}

pub(super) fn refused(error: AwayError) -> AwayError {
    let AwayError::Refused(code) = &error else {
        return error;
    };
    if *code == SessionCopyErrorCode::CopyAtWork.as_str() {
        AwayError::AtWork
    } else if *code == SessionCopyErrorCode::CopyUnfit.as_str() {
        AwayError::History("it can't be read, or doesn't begin with what is there".into())
    } else if *code == SessionCopyErrorCode::Unavailable.as_str()
        || *code == SessionCopyErrorCode::AuditUnavailable.as_str()
    {
        AwayError::Machine("it can't do this now".into())
    } else {
        error
    }
}

impl From<ChatCard> for shapes::SessionCard {
    fn from(card: ChatCard) -> Self {
        Self {
            agent: card.agent,
            model: card.model,
            approval_mode: match card.approval_mode {
                Preset::Ask => ApprovalMode::Ask,
                Preset::Auto => ApprovalMode::Auto,
                Preset::Full => ApprovalMode::Full,
            },
        }
    }
}

impl From<shapes::SessionCard> for ChatCard {
    fn from(card: shapes::SessionCard) -> Self {
        Self {
            agent: card.agent,
            model: card.model,
            approval_mode: match card.approval_mode {
                ApprovalMode::Ask => Preset::Ask,
                ApprovalMode::Auto => Preset::Auto,
                ApprovalMode::Full => Preset::Full,
            },
        }
    }
}

use nessa_contract_machines::methods::{
    ModelAccountClearKeyError, ModelAccountGetError, ModelAccountSetKeyError,
};
use nessa_deployment::application::Revision;
use nessa_gateway_frame::Refused;
use nessa_mcp_authorization::application::team_connectors::TeamStoreError;
use nessa_product_values::SharedRefusal;

pub(super) enum NotRead {
    NoSuchGroup,
    Unavailable,
}

pub(super) enum NotChanged {
    Unread(NotRead),
    Stale(Revision),
    Reused,
    Unsaved,
}

impl From<NotRead> for NotChanged {
    fn from(why: NotRead) -> Self {
        Self::Unread(why)
    }
}

pub(super) fn unread(error: TeamStoreError) -> NotRead {
    tracing::warn!(%error, "model accounts could not be read");
    NotRead::Unavailable
}

impl From<NotRead> for Refused<ModelAccountGetError> {
    fn from(why: NotRead) -> Self {
        Self::Because(match why {
            NotRead::NoSuchGroup => ModelAccountGetError::GroupNotFound,
            NotRead::Unavailable => ModelAccountGetError::ModelAccountStoreUnavailable,
        })
    }
}

impl From<NotRead> for Refused<ModelAccountSetKeyError> {
    fn from(why: NotRead) -> Self {
        Self::Because(match why {
            NotRead::NoSuchGroup => ModelAccountSetKeyError::GroupNotFound,
            NotRead::Unavailable => ModelAccountSetKeyError::ModelAccountStoreUnavailable,
        })
    }
}

impl From<NotRead> for Refused<ModelAccountClearKeyError> {
    fn from(why: NotRead) -> Self {
        match why {
            NotRead::Unavailable => {
                Self::Because(ModelAccountClearKeyError::ModelAccountStoreUnavailable)
            }
            NotRead::NoSuchGroup => Self::UnknownShared(SharedRefusal::Unavailable),
        }
    }
}

macro_rules! from_not_changed {
    ($($error:ident)*) => {$(
        impl From<NotChanged> for Refused<$error> {
            fn from(why: NotChanged) -> Self {
                match why {
                    NotChanged::Unread(why) => why.into(),
                    NotChanged::Stale(revision) => Self::Shared(SharedRefusal::RevisionMoved {
                        revision: revision.get(),
                    }),
                    NotChanged::Reused => Self::Shared(SharedRefusal::RequestReused),
                    NotChanged::Unsaved => Self::Unknown($error::ModelAccountStoreUnavailable),
                }
            }
        }
    )*};
}

from_not_changed! {
    ModelAccountSetKeyError ModelAccountClearKeyError
}

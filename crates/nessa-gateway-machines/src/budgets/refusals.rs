use nessa_contract_machines::methods::{
    BudgetsDeleteError, BudgetsListError, BudgetsSetError, UsageListModelRequestsError,
};
use nessa_gateway_frame::Refused;

pub(super) struct Unread;

pub(super) struct Unsaved;

macro_rules! from_the_ledger {
    ($($error:ident)*) => {$(
        impl From<Unread> for Refused<$error> {
            fn from(_: Unread) -> Self {
                Self::Because($error::BudgetStoreUnavailable)
            }
        }
    )*};
}

from_the_ledger! {
    BudgetsListError BudgetsSetError BudgetsDeleteError UsageListModelRequestsError
}

impl From<Unsaved> for Refused<BudgetsSetError> {
    fn from(_: Unsaved) -> Self {
        Self::Unknown(BudgetsSetError::Unavailable)
    }
}

impl From<Unsaved> for Refused<BudgetsDeleteError> {
    fn from(_: Unsaved) -> Self {
        Self::Unknown(BudgetsDeleteError::Unavailable)
    }
}

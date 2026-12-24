use nessa_contract_machines::methods::{
    BudgetListError, BudgetRemoveError, BudgetSetError, ModelUsageListError,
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
    BudgetListError BudgetSetError BudgetRemoveError ModelUsageListError
}

impl From<Unsaved> for Refused<BudgetSetError> {
    fn from(_: Unsaved) -> Self {
        Self::Unknown(BudgetSetError::BudgetStoreUnavailable)
    }
}

impl From<Unsaved> for Refused<BudgetRemoveError> {
    fn from(_: Unsaved) -> Self {
        Self::Unknown(BudgetRemoveError::BudgetStoreUnavailable)
    }
}

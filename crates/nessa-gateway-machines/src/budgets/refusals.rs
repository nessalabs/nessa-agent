use nessa_contract_machines::methods::{
    BudgetsDeleteError, BudgetsListError, BudgetsSetError, UsageListModelRequestsError,
};
use nessa_gateway_frame::Refused;
use nessa_product_values::SharedRefusal;

pub(super) struct Unread;

pub(super) struct Unsaved;

macro_rules! from_the_ledger {
    ($($error:ident)*) => {$(
        impl From<Unread> for Refused<$error> {
            fn from(_: Unread) -> Self {
                Refused::Shared(SharedRefusal::Unavailable)
            }
        }
    )*};
}

from_the_ledger! {
    BudgetsListError BudgetsSetError BudgetsDeleteError UsageListModelRequestsError
}

impl From<Unsaved> for Refused<BudgetsSetError> {
    fn from(_: Unsaved) -> Self {
        Refused::UnknownShared(SharedRefusal::Unavailable)
    }
}

impl From<Unsaved> for Refused<BudgetsDeleteError> {
    fn from(_: Unsaved) -> Self {
        Refused::UnknownShared(SharedRefusal::Unavailable)
    }
}

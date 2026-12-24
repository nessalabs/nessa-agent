use std::sync::Arc;

use nessa_contract_machines::methods::{
    ComputeAccountsConnect, ComputeAccountsDisconnect, ComputeAccountsList, ComputeGroupsGet,
    ComputeGroupsList, ComputeGroupsListAddresses, ComputeGroupsRunScript, ComputeGroupsStart,
    ComputeGroupsStop, ComputeJobsGet, ComputeJobsStart, ComputeJobsStop, ComputeOffersList,
    ComputePricesList,
};
use nessa_gateway_frame::{Caller, Routes};

use crate::compute::application::{ComputeDesk, Initiator};

mod accounts;
mod commands;
mod groups;
mod params;
mod refusals;
mod told;

pub struct RentedMachinesArea {
    pub desk: Arc<ComputeDesk>,
}

impl RentedMachinesArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<ComputeAccountsList, _>(&area)
            .on::<ComputeAccountsConnect, _>(&area)
            .on::<ComputeAccountsDisconnect, _>(&area)
            .on::<ComputeOffersList, _>(&area)
            .on::<ComputePricesList, _>(&area)
            .on::<ComputeGroupsList, _>(&area)
            .on::<ComputeGroupsGet, _>(&area)
            .on::<ComputeGroupsStart, _>(&area)
            .on::<ComputeGroupsStop, _>(&area)
            .on::<ComputeGroupsListAddresses, _>(&area)
            .on::<ComputeGroupsRunScript, _>(&area)
            .on::<ComputeJobsStart, _>(&area)
            .on::<ComputeJobsGet, _>(&area)
            .on::<ComputeJobsStop, _>(&area)
    }
}

fn person(caller: &Caller) -> Initiator {
    Initiator::Person(caller.principal().as_str().to_owned())
}

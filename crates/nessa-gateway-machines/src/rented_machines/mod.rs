use std::sync::Arc;

use nessa_contract_machines::methods::{
    ComputeAccounts, ComputeAddresses, ComputeConnect, ComputeDisconnect, ComputeGroup,
    ComputeGroups, ComputeOffers, ComputePrices, ComputeReadJob, ComputeRun, ComputeStart,
    ComputeStartJob, ComputeStop, ComputeStopJob,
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
            .on::<ComputeAccounts, _>(&area)
            .on::<ComputeConnect, _>(&area)
            .on::<ComputeDisconnect, _>(&area)
            .on::<ComputeOffers, _>(&area)
            .on::<ComputePrices, _>(&area)
            .on::<ComputeGroups, _>(&area)
            .on::<ComputeGroup, _>(&area)
            .on::<ComputeStart, _>(&area)
            .on::<ComputeStop, _>(&area)
            .on::<ComputeAddresses, _>(&area)
            .on::<ComputeRun, _>(&area)
            .on::<ComputeStartJob, _>(&area)
            .on::<ComputeReadJob, _>(&area)
            .on::<ComputeStopJob, _>(&area)
    }
}

fn person(caller: &Caller) -> Initiator {
    Initiator::Person(caller.principal().as_str().to_owned())
}

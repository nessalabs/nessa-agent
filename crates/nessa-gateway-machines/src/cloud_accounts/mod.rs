use std::sync::Arc;

use nessa_contract_machines::methods::{
    Agent37Connect, Agent37Disconnect, Agent37GetStatus, BoatCancelSignIn, BoatConnect,
    BoatDisconnect, BoatGetStatus, BoatSignIn, BoxesGetProvider, BoxesSetProvider,
};
use nessa_gateway_frame::Routes;

use crate::workspaces::application::Workspaces;

mod agent37;
mod boat;
mod choice;
mod refusals;

pub struct CloudAccountsArea {
    pub workspaces: Workspaces,
}

impl CloudAccountsArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<BoatGetStatus, _>(&area)
            .on::<BoatConnect, _>(&area)
            .on::<BoatSignIn, _>(&area)
            .on::<BoatCancelSignIn, _>(&area)
            .on::<BoatDisconnect, _>(&area)
            .on::<Agent37GetStatus, _>(&area)
            .on::<Agent37Connect, _>(&area)
            .on::<Agent37Disconnect, _>(&area)
            .on::<BoxesGetProvider, _>(&area)
            .on::<BoxesSetProvider, _>(&area)
    }
}

use std::sync::Arc;

use nessa_gateway_frame::Routes;
use nessa_protocol::product::methods::{
    Agent37Disconnect, Agent37Save, Agent37Status, BoatCancelSignIn, BoatDisconnect, BoatSave,
    BoatSignIn, BoatStatus, CloudChoose, CloudRead,
};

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
            .on::<BoatStatus, _>(&area)
            .on::<BoatSave, _>(&area)
            .on::<BoatSignIn, _>(&area)
            .on::<BoatCancelSignIn, _>(&area)
            .on::<BoatDisconnect, _>(&area)
            .on::<Agent37Status, _>(&area)
            .on::<Agent37Save, _>(&area)
            .on::<Agent37Disconnect, _>(&area)
            .on::<CloudRead, _>(&area)
            .on::<CloudChoose, _>(&area)
    }
}

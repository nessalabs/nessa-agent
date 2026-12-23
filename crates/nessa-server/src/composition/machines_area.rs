use std::sync::Arc;

use nessa_aws_setup::application::Desk;
use nessa_gateway_frame::Routes;
use nessa_gateway_machines::{
    compute::application::ComputeDesk, RentedMachinesArea, TeamSetupArea,
};
#[cfg(unix)]
use nessa_gateway_machines::{workspaces::application::Workspaces, CloudAccountsArea};

#[cfg(unix)]
pub(super) fn cloud_accounts(workspaces: &Workspaces) -> Routes {
    let workspaces = workspaces.clone();
    CloudAccountsArea { workspaces }.routes()
}

pub(super) fn aws_setup(desk: Option<Arc<Desk>>) -> Routes {
    TeamSetupArea { desk }.routes()
}

pub(super) fn rented_machines(desk: Arc<ComputeDesk>) -> Routes {
    RentedMachinesArea { desk }.routes()
}

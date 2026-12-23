use std::sync::Arc;

use nessa_aws_setup::application::Desk;
#[cfg(unix)]
use nessa_gateway::core::self_restart::{RestartEnd, Scheduled, SelfRestart};
use nessa_gateway::product::ProductRouteState;
use nessa_gateway_frame::Routes;
use nessa_gateway_machines::{
    agent_programs::GatewayRestart,
    agents::application::{AgentAccounts, CallerKindSource, EnablementCommands, StandardSignIns},
    compute::application::ComputeDesk,
    devices::application::Devices,
    AgentAccountsArea, AgentProgramsArea, AgentProgramsParts, RentedMachinesArea, TeamSetupArea,
    ThisComputerArea,
};
#[cfg(unix)]
use nessa_gateway_machines::{
    agent_programs::{RestartEnded, RestartHold},
    agents::application::LaunchSourceRestartPhase,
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

pub(super) fn this_computer(devices: Arc<Devices>) -> Routes {
    ThisComputerArea { devices }.routes()
}

pub(super) fn agent_accounts(
    product: &ProductRouteState,
    accounts: Option<Arc<AgentAccounts>>,
) -> Routes {
    AgentAccountsArea {
        accounts,
        access: product.access.clone(),
        clock: product.clock.clone(),
    }
    .routes()
}

pub(super) fn agent_programs(
    product: &ProductRouteState,
    standard_sign_ins: Option<Arc<StandardSignIns>>,
    enablements: Option<Arc<EnablementCommands>>,
    restart: Option<Arc<dyn GatewayRestart>>,
    caller_kinds: Arc<dyn CallerKindSource>,
) -> Routes {
    AgentProgramsArea::new(AgentProgramsParts {
        shown: product.agents.clone(),
        readiness: product.agent_readiness.clone(),
        standard_sign_ins,
        enablements,
        restart,
        caller_kinds,
    })
    .routes()
}

#[cfg(unix)]
pub(super) fn run_restart(run: Arc<SelfRestart>) -> Arc<dyn GatewayRestart> {
    Arc::new(RunRestart(run))
}

#[cfg(unix)]
struct RunRestart(Arc<SelfRestart>);

#[cfg(unix)]
impl GatewayRestart for RunRestart {
    fn holds(&self, command: &str) -> bool {
        self.0.holds(command)
    }

    fn hold(&self, command: &str, ended: RestartEnded) -> RestartHold {
        let told = Box::new(move |end| {
            ended(match end {
                RestartEnd::Exec => LaunchSourceRestartPhase::Exec,
                RestartEnd::ExecFailed => LaunchSourceRestartPhase::ExecFailed,
                RestartEnd::Cancelled => LaunchSourceRestartPhase::Cancelled,
            });
        });
        match self.0.schedule_for(command, told) {
            Scheduled::Held => RestartHold::Held,
            Scheduled::AlreadyHeld => RestartHold::AlreadyHeld,
            Scheduled::Refused => RestartHold::Refused,
        }
    }

    fn begin(&self) {
        self.0.request();
    }
}

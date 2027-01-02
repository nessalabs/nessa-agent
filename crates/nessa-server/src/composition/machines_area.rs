use std::sync::Arc;

use nessa_auth::application::group_admin::GroupAdmin;
use nessa_auth_pairing::application::pairing::CredentialDeviceSource;
use nessa_aws_setup::application::{Desk, SignIn};
use nessa_device_pairing::{
    alerts::application::PhoneAlerts,
    application::{LinkingSwitch, NativeLinking},
    tunnel::application::TunnelView,
};
use nessa_gateway::product::ProductRouteState;
use nessa_gateway_frame::Routes;
#[cfg(unix)]
use nessa_gateway_host::core::self_restart::{RestartEnd, Scheduled, SelfRestart};
use nessa_gateway_machines::{
    agent_programs::GatewayRestart,
    agents::application::{
        AgentAccounts, CallerKindSource, EnablementCommands, StandardSignIns, UpdateCommands,
    },
    compute::application::ComputeDesk,
    devices::application::Devices,
    machine_folders::infrastructure::LocalMachineFiles,
    AgentAccountsArea, AgentProgramsArea, AgentProgramsParts, AwsSignInArea, BudgetsArea,
    DeviceLinkingArea, Ledger, MachineFoldersArea, ModelAccountsArea, ModelKeys, OwnersPairing,
    OwnersPeers, PeersArea, PhoneAlertsArea, RentedMachinesArea, TeamSetupArea, ThisComputerArea,
    UsageSummaryArea, WorkedOn,
};
#[cfg(unix)]
use nessa_gateway_machines::{
    agent_programs::{RestartEnded, RestartHold},
    agents::application::LaunchSourceRestartPhase,
};
#[cfg(unix)]
use nessa_gateway_machines::{
    workspaces::application::{CloudBoxes, Workspaces},
    CloudAccountsArea, CloudBoxesArea,
};
use nessa_gateway_simulators::SimulatorsArea;
use nessa_protocol::relay::RelayAddress;

use super::shown_agents::GatewayAgents;

pub(super) fn of_this_mac(
    product: ProductRouteState,
    simulators: Arc<nessa_simulators::application::Simulators>,
) -> ProductRouteState {
    let feeds = product.feeds.clone();
    product.with_areas(SimulatorsArea { simulators, feeds }.routes())
}

#[cfg(unix)]
pub(super) fn cloud_accounts(workspaces: &Workspaces) -> Routes {
    let workspaces = workspaces.clone();
    CloudAccountsArea { workspaces }.routes()
}

#[cfg(unix)]
pub(super) fn cloud_boxes(boxes: Arc<CloudBoxes>) -> Routes {
    CloudBoxesArea { boxes }.routes()
}

pub(super) fn linked_devices(
    product: &ProductRouteState,
    linking: Option<Arc<dyn NativeLinking>>,
    (served, tunnel, relay): (LinkingSwitch, Option<TunnelView>, Option<RelayAddress>),
) -> Routes {
    let (pairing, peers) = (
        product.linking.commands.clone(),
        product.linking.peers.clone(),
    );
    let devices = DeviceLinkingArea {
        gateway: product.gateway.clone(),
        pairing: pairing.map(|commands| commands as Arc<dyn OwnersPairing>),
        linking,
        served: served.clone(),
        tunnel,
        relay,
    };
    let peers = PeersArea {
        peers: peers.map(|commands| commands as Arc<dyn OwnersPeers>),
        served,
    };
    devices.routes().join(peers.routes())
}

pub(super) fn phone_alerts(
    product: &ProductRouteState,
    devices: Arc<dyn CredentialDeviceSource>,
    alerts: Option<Arc<dyn PhoneAlerts>>,
) -> Routes {
    let access = product.access.clone();
    PhoneAlertsArea {
        alerts,
        devices,
        access,
    }
    .routes()
}

pub(super) fn model_spending(
    product: &ProductRouteState,
    groups: Option<Arc<dyn GroupAdmin>>,
    ledger: Option<Ledger>,
    worked_on: Option<WorkedOn>,
    kept: Option<ModelKeys>,
) -> Routes {
    let budgets = BudgetsArea {
        ledger,
        groups: groups.clone(),
    };
    let usage = UsageSummaryArea {
        worked_on,
        groups: groups.clone(),
    };
    let keys = ModelAccountsArea::new(kept, groups, product.accounts.group_admission.clone());
    budgets.routes().join(usage.routes()).join(keys.routes())
}

pub(super) fn aws_setup(desk: Option<Arc<Desk>>, sign_in: Option<Arc<SignIn>>) -> Routes {
    TeamSetupArea { desk }
        .routes()
        .join(AwsSignInArea { sign_in }.routes())
}

pub(super) fn rented_machines(desk: Arc<ComputeDesk>) -> Routes {
    RentedMachinesArea { desk }.routes()
}

pub(super) fn this_computer(devices: Arc<Devices>) -> Routes {
    let folders = MachineFoldersArea::new(Arc::new(LocalMachineFiles));
    ThisComputerArea { devices }.routes().join(folders.routes())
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
    agents: GatewayAgents,
    standard_sign_ins: Option<Arc<StandardSignIns>>,
    enablements: Option<Arc<EnablementCommands>>,
    updates: Option<Arc<UpdateCommands>>,
    restart: Option<Arc<dyn GatewayRestart>>,
    caller_kinds: Arc<dyn CallerKindSource>,
) -> Routes {
    AgentProgramsArea::new(AgentProgramsParts {
        shown: agents.shown,
        readiness: agents.readiness,
        standard_sign_ins,
        enablements,
        updates,
        restart,
        caller_kinds,
    })
    .routes()
}

#[cfg(unix)]
pub(super) fn agent_updates(
    namespace: &std::path::Path,
) -> Result<Arc<UpdateCommands>, nessa_gateway_machines::agents::application::UpdateAuditFailed> {
    use nessa_gateway_machines::agents::{
        application::HostRuntimeSettings,
        infrastructure::{DurableUpdateAudit, LocalRuntimeUpdater},
    };
    let home = HostRuntimeSettings::of_this_process(Default::default()).home;
    let audit = DurableUpdateAudit::new(namespace, Arc::new(super::local_auth::SystemClock))?;
    let updater = LocalRuntimeUpdater::new(home, Arc::new(super::agent::process_environment));
    Ok(Arc::new(UpdateCommands::new(
        Arc::new(updater),
        Arc::new(audit),
    )))
}

pub(super) fn caller_kinds(
    store: Arc<nessa_auth_adapters::local::SignInStore>,
) -> Arc<dyn CallerKindSource> {
    Arc::new(RegistryCallerKinds(store))
}

struct RegistryCallerKinds(Arc<nessa_auth_adapters::local::SignInStore>);

impl CallerKindSource for RegistryCallerKinds {
    fn caller_kind(&self, principal_id: &str) -> &'static str {
        match self.0.principal_kind(principal_id) {
            Ok(Some(nessa_auth::domain::PrincipalKind::Human)) => "person",
            Ok(Some(nessa_auth::domain::PrincipalKind::Agent)) => "agent",
            Ok(Some(nessa_auth::domain::PrincipalKind::Integration)) => "integration",
            Ok(Some(nessa_auth::domain::PrincipalKind::Gateway)) => "gateway",
            _ => "unknown",
        }
    }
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

#[cfg(all(test, unix))]
mod tests {
    use std::sync::Mutex;

    use super::*;

    #[test]
    fn a_restart_of_the_run_is_held_once_and_told_as_it_ended() {
        for (end, phase) in [
            (RestartEnd::Exec, LaunchSourceRestartPhase::Exec),
            (RestartEnd::ExecFailed, LaunchSourceRestartPhase::ExecFailed),
            (RestartEnd::Cancelled, LaunchSourceRestartPhase::Cancelled),
        ] {
            let run = Arc::new(SelfRestart::default());
            let restart = run_restart(run.clone());
            let told = Arc::new(Mutex::new(Vec::new()));
            let seen = told.clone();
            let ended = Box::new(move |phase| seen.lock().unwrap().push(phase));
            assert!(!restart.holds("r1"));
            assert_eq!(restart.hold("r1", ended), RestartHold::Held);
            assert!(restart.holds("r1"));
            assert_eq!(
                restart.hold("r1", Box::new(|_| ())),
                RestartHold::AlreadyHeld
            );
            assert_eq!(restart.hold("r2", Box::new(|_| ())), RestartHold::Refused);
            restart.begin();
            assert!(run.restarts());
            run.finish(end);
            assert_eq!(*told.lock().unwrap(), [phase]);
        }
    }
}

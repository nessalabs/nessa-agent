use std::sync::Arc;

use nessa_copies::{
    application::CopyPorts,
    infrastructure::{CloudCopies, SqlCopies},
};
use nessa_data::SqlStore;
use nessa_deployment::application::each_run;
use nessa_gateway_cloud::nessa_cloud::{
    application::{CloudConnectionWatcher, CloudDeparture, NessaCloudConnections},
    copies::{
        application::CopyKeeper,
        infrastructure::{CopySignIns, StoredArtifacts},
    },
};
use nessa_timer::SystemWallClock;

use super::cloud_account::CloudAccount;

pub(super) struct Inputs<'a> {
    pub(super) store: SqlStore,
    pub(super) connections: &'a NessaCloudConnections,
    pub(super) account: &'a CloudAccount,
    pub(super) artifacts: Arc<StoredArtifacts>,
    pub(super) scheduler: &'a dyn nessa_deployment::application::Scheduler,
}

pub(super) fn compose(inputs: Inputs<'_>) -> Arc<CopyKeeper> {
    let Inputs {
        store,
        connections,
        account,
        artifacts,
        scheduler,
    } = inputs;
    let ports = CopyPorts {
        sign_ins: Arc::new(CopySignIns {
            signed_in: account.signed_in.clone(),
            calls: account.calls.clone(),
        }),
        service: Arc::new(CloudCopies),
        source: artifacts.clone(),
        store: Arc::new(SqlCopies::new(store)),
        clock: Arc::new(SystemWallClock),
        entropy: account.entropy.clone(),
    };
    let devices = account.devices.devices.clone();
    let signed_in = account.signed_in.clone();
    let keeper = Arc::new(CopyKeeper::new(ports, devices, signed_in));
    artifacts.wake_on_bind(Arc::downgrade(&keeper.copies));
    let departure: Arc<dyn CloudDeparture> = keeper.clone();
    connections.add_departure(Arc::downgrade(&departure));
    let watcher: Arc<dyn CloudConnectionWatcher> = keeper.clone();
    connections.add_watcher(Arc::downgrade(&watcher));
    scheduler.keep("cloud_copies", each_run(keeper.clone(), CopyKeeper::run));
    keeper
}

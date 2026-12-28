use std::sync::Arc;

use nessa_account_key::infrastructure::os::OsEntropy;
use nessa_copies::{
    application::CopyPorts,
    infrastructure::{CloudCopies, SqlCopies, WallClock},
};
use nessa_data::SqlStore;
use nessa_gateway_cloud::nessa_cloud::{
    application::{CloudConnectionWatcher, CloudDeparture, NessaCloudConnections},
    copies::{
        application::CopyKeeper,
        infrastructure::{AccountCopyKeys, CloudCopyLocks, CopySignIns, StoredArtifacts},
    },
};

use super::account_key::AccountKey;

pub(super) struct Inputs<'a> {
    pub(super) store: SqlStore,
    pub(super) connections: &'a NessaCloudConnections,
    pub(super) account: &'a AccountKey,
    pub(super) locks: &'a CloudCopyLocks,
    pub(super) artifacts: Arc<StoredArtifacts>,
    pub(super) scheduler: &'a dyn nessa_deployment::application::Scheduler,
}

pub(super) fn compose(inputs: Inputs<'_>) -> Arc<CopyKeeper> {
    let Inputs {
        store,
        connections,
        account,
        locks,
        artifacts,
        scheduler,
    } = inputs;
    let ports = CopyPorts {
        sign_ins: Arc::new(CopySignIns {
            signed_in: account.signed_in.clone(),
            calls: account.calls.clone(),
        }),
        service: Arc::new(CloudCopies),
        keys: Arc::new(AccountCopyKeys::new(account.parts.keeper.clone())),
        source: artifacts,
        store: Arc::new(SqlCopies::new(store)),
        clock: Arc::new(WallClock),
        entropy: Arc::new(OsEntropy),
    };
    let devices = account.parts.devices.clone();
    let signed_in = account.signed_in.clone();
    let keeper = Arc::new(CopyKeeper::new(ports, devices, signed_in));
    locks.bind(&keeper.copies);
    let departure: Arc<dyn CloudDeparture> = keeper.clone();
    connections.add_departure(Arc::downgrade(&departure));
    let watcher: Arc<dyn CloudConnectionWatcher> = keeper.clone();
    connections.add_watcher(Arc::downgrade(&watcher));
    scheduler.spawn(
        "cloud_copies",
        Box::pin(
            keeper
                .clone()
                .run(account.keys.ready(), account.keys.keys_replaced()),
        ),
    );
    keeper
}

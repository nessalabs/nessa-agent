use std::sync::Arc;

use nessa_account_key::infrastructure::os::OsEntropy;
use nessa_copies::{
    application::CopyPorts,
    infrastructure::{HttpCopyService, SqlCopies, WallClock},
};
use nessa_gateway::nessa_cloud::{
    application::{CloudConnectionWatcher, CloudDeparture, NessaCloudConnections},
    copies::{
        application::CopyKeeper,
        infrastructure::{
            AccountCopyKeys, CloudCopyLocks, CopySignIns, StoredArtifacts, WhileSignedIn,
        },
    },
    infrastructure::NessaCloudConfig,
};
use nessa_sql::SqlStore;

use super::account_key::AccountKey;

pub(super) struct Inputs<'a> {
    pub(super) store: SqlStore,
    pub(super) connections: &'a NessaCloudConnections,
    pub(super) account: &'a AccountKey,
    pub(super) locks: &'a CloudCopyLocks,
    pub(super) artifacts: Arc<StoredArtifacts>,
    pub(super) config: &'a NessaCloudConfig,
}

pub(super) fn compose(inputs: Inputs<'_>) -> Option<Arc<CopyKeeper>> {
    let Inputs {
        store,
        connections,
        account,
        locks,
        artifacts,
        config,
    } = inputs;
    let service = match HttpCopyService::new() {
        Ok(service) => service,
        Err(problem) => {
            tracing::error!(
                cause = problem.cause(),
                "cloud copies are off this run: their HTTP client could not be built"
            );
            return None;
        }
    };
    let ports = CopyPorts {
        sign_ins: Arc::new(CopySignIns {
            signed_in: account.signed_in.clone(),
            base: config.pages_url.clone(),
        }),
        service: Arc::new(WhileSignedIn {
            service: Arc::new(service),
            signed_in: account.signed_in.clone(),
        }),
        keys: Arc::new(AccountCopyKeys::new(account.routes.keeper.clone())),
        source: artifacts,
        store: Arc::new(SqlCopies::new(store)),
        clock: Arc::new(WallClock),
        entropy: Arc::new(OsEntropy),
    };
    let devices = account.routes.devices.clone();
    let signed_in = account.signed_in.clone();
    let base = config.pages_url.clone();
    let keeper = Arc::new(CopyKeeper::new(ports, devices, signed_in, base));
    locks.bind(&keeper.copies);
    let departure: Arc<dyn CloudDeparture> = keeper.clone();
    connections.add_departure(Arc::downgrade(&departure));
    let watcher: Arc<dyn CloudConnectionWatcher> = keeper.clone();
    connections.add_watcher(Arc::downgrade(&watcher));
    tokio::spawn(
        keeper
            .clone()
            .run(account.keys.ready(), account.keys.keys_replaced()),
    );
    Some(keeper)
}

use std::{path::Path, sync::Arc};

use nessa_account_key::infrastructure::os::OsEntropy;
use nessa_copies::{
    application::CopyPorts,
    infrastructure::{HttpCopyService, SqlCopies, WallClock, SCHEMA},
};
use nessa_gateway::nessa_cloud::{
    application::{CloudConnectionWatcher, CloudDeparture, NessaCloudConnections},
    copies::{
        application::CopyKeeper,
        infrastructure::{AccountCopyKeys, CloudCopyLocks, CopySignIns, StoredArtifacts},
    },
    infrastructure::NessaCloudConfig,
};
use nessa_local_storage::create_directory;
use nessa_sql::{Epoch, SqlStore};

use super::account_key::Composed;

pub(super) struct Inputs<'a> {
    pub(super) namespace: &'a Path,
    pub(super) epoch: Epoch,
    pub(super) connections: &'a NessaCloudConnections,
    pub(super) account: &'a Composed,
    pub(super) locks: &'a CloudCopyLocks,
    pub(super) artifacts: Arc<StoredArtifacts>,
    pub(super) config: &'a NessaCloudConfig,
}

pub(super) fn compose(inputs: Inputs<'_>) -> Option<Arc<CopyKeeper>> {
    let Inputs {
        namespace,
        epoch,
        connections,
        account,
        locks,
        artifacts,
        config,
    } = inputs;
    let store = match open(&namespace.join("nessa-cloud"), epoch) {
        Ok(store) => store,
        Err(error) => {
            tracing::error!(%error, "cloud copies are off this run: their store could not be opened");
            return None;
        }
    };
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
        service: Arc::new(service),
        keys: Arc::new(AccountCopyKeys(account.routes.keeper.clone())),
        source: artifacts,
        store: Arc::new(SqlCopies::new(store)),
        clock: Arc::new(WallClock),
        entropy: Arc::new(OsEntropy),
    };
    let devices = account.routes.devices.clone();
    let keeper = Arc::new(CopyKeeper::new(ports, devices, config.pages_url.clone()));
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

fn open(directory: &Path, epoch: Epoch) -> Result<SqlStore, String> {
    create_directory(directory).map_err(|error| error.to_string())?;
    SqlStore::sqlite(&directory.join("copies.sqlite3"), SCHEMA, epoch)
        .map_err(|error| error.to_string())
}

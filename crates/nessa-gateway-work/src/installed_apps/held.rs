use std::sync::{Arc, Mutex, PoisonError};

use nessa_gateway_frame::{ConnectionId, OnConnection, Opened, PerConnection, UntilItEnds};
use nessa_installed_apps::application::InstalledApps;
use nessa_installed_apps::transfer::{TransferError, Transfers};

#[derive(Clone, Default)]
pub struct HeldTransfers {
    apps: Option<Arc<InstalledApps>>,
    kept: Arc<PerConnection<Mutex<Transfers>>>,
}

impl HeldTransfers {
    pub fn new(
        apps: Option<Arc<InstalledApps>>,
        kept: Arc<PerConnection<Mutex<Transfers>>>,
    ) -> Self {
        Self { apps, kept }
    }

    pub(super) fn step<T>(
        &self,
        connection: ConnectionId,
        step: impl FnOnce(&mut Transfers) -> Result<T, TransferError>,
    ) -> Result<T, TransferError> {
        let transfers = self.kept.find(connection).ok_or(TransferError::NotFound)?;
        let mut transfers = transfers.lock().unwrap_or_else(PoisonError::into_inner);
        step(&mut transfers)
    }
}

impl OnConnection for HeldTransfers {
    fn opened(&self, connection: Opened) -> UntilItEnds {
        match &self.apps {
            Some(apps) => self
                .kept
                .keep(connection.id, Mutex::new(apps.connection_transfers())),
            None => Box::new(()),
        }
    }
}

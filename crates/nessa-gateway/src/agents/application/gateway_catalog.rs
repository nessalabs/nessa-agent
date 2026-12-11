use nessa_catalog::application::CatalogReader;
use nessa_catalog::application::CatalogSnapshot;
use nessa_types::agents::runtimes::{GatewayEpoch, SnapshotId};
use std::sync::Arc;
use tokio::sync::watch;

#[derive(Clone)]
pub struct GatewayCatalog {
    epoch: GatewayEpoch,
    reader: Arc<dyn CatalogReader>,
}

impl GatewayCatalog {
    pub fn new(epoch: GatewayEpoch, reader: Arc<dyn CatalogReader>) -> Self {
        Self { epoch, reader }
    }

    pub fn start(reader: Arc<dyn CatalogReader>) -> Self {
        let mut bytes = [0u8; 16];
        getrandom::fill(&mut bytes).expect("the operating system supplies random bytes");
        Self::new(GatewayEpoch::from_bytes(bytes), reader)
    }

    pub fn epoch(&self) -> GatewayEpoch {
        self.epoch
    }

    pub fn reader(&self) -> &Arc<dyn CatalogReader> {
        &self.reader
    }

    pub fn current(&self) -> Arc<CatalogSnapshot> {
        self.reader.current()
    }

    pub fn changes(&self) -> watch::Receiver<SnapshotId> {
        self.reader.changes()
    }

    pub fn wire(&self) -> CatalogWire {
        self.wire_of(&self.reader.current())
    }

    pub fn wire_of(&self, snapshot: &CatalogSnapshot) -> CatalogWire {
        CatalogWire {
            snapshot_id: snapshot.id().get(),
            gateway_epoch: self.epoch.hex(),
            revision: snapshot.revision().get(),
            source: snapshot.source().as_str(),
            override_state: snapshot.override_state().name(),
            override_problem: snapshot.override_state().problem().map(str::to_owned),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogWire {
    pub snapshot_id: u64,
    pub gateway_epoch: String,
    pub revision: u64,
    pub source: &'static str,
    pub override_state: &'static str,
    pub override_problem: Option<String>,
}

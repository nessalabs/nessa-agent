use nessa_catalog::application::CatalogReader;
use nessa_types::agents::runtimes::GatewayEpoch;
use std::sync::Arc;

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

    pub fn wire(&self) -> CatalogWire {
        let snapshot = self.reader.current();
        CatalogWire {
            snapshot_id: snapshot.id().get(),
            gateway_epoch: self.epoch.hex(),
            revision: snapshot.revision().get(),
            source: snapshot.source().as_str(),
            override_state: "none",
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
}

impl CatalogWire {
    pub fn status(&self) -> nessa_protocol::product::generated::AgentCatalogStatus {
        nessa_protocol::product::generated::AgentCatalogStatus {
            revision: self.revision,
            source: self.source.into(),
            override_state: self.override_state.into(),
            override_problem: None,
        }
    }
}

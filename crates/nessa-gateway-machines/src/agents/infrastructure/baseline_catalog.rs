use crate::agents::application::GatewayCatalog;
use nessa_catalog::infrastructure::baseline;
use std::sync::Arc;

impl Default for GatewayCatalog {
    fn default() -> Self {
        Self::start(Arc::new(
            baseline().expect("the compiled catalog baseline is valid"),
        ))
    }
}

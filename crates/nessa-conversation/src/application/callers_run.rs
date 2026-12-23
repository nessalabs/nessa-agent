use nessa_agent_ports::host_context::{CarriedContext, HostContext};
use nessa_telemetry::Held;
use std::sync::Arc;

pub(super) struct CallersRun;

impl HostContext for CallersRun {
    fn current(&self) -> Arc<dyn CarriedContext> {
        Arc::new(OfOneCaller(Held::now()))
    }
}

struct OfOneCaller(Held);

impl CarriedContext for OfOneCaller {
    fn enter(&self, step: &mut dyn FnMut()) {
        self.0.within(step);
    }
}

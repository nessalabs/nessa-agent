use std::{path::Path, sync::Arc};

use nessa_gateway_machines::agents::application::HostEnvironment;
use nessa_gateway_simulators::DurableSimulatorAudit;
use nessa_https_archives::{application::ArchiveSource, infrastructure::HttpsArchives};
use nessa_simulators::application::Simulators;
use nessa_simulators_apple::OnThisMac;

use super::{
    compute::{program, program_env},
    local_auth::{conversation_root, SystemClock},
};

pub(super) fn compose(namespace: &Path, host: Arc<dyn HostEnvironment>) -> Arc<Simulators> {
    let instead = |name| std::env::var_os(name).map(Into::into);
    let records = conversation_root(namespace).join("audit");
    OnThisMac {
        xcrun: instead("NESSA_SIMULATORS_XCRUN"),
        xcode: instead("NESSA_SIMULATORS_XCODE"),
        node: program("NESSA_SIMULATORS_NODE", "node"),
        serve_sim: instead("NESSA_SIMULATORS_SERVE_SIM"),
        folder: namespace.join("simulators"),
        env: program_env(host),
        archives: Arc::new(|| {
            let archives = HttpsArchives::new().ok()?;
            Some(Box::new(archives) as Box<dyn ArchiveSource>)
        }),
        audit: Arc::new(DurableSimulatorAudit::new(
            records.join("simulators"),
            Arc::new(SystemClock),
        )),
    }
    .simulators()
}

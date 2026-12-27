use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use nessa_gateway_machines::agents::application::HostEnvironment;
use nessa_gateway_simulators::DurableSimulatorAudit;
use nessa_simulators::application::Simulators;
use nessa_simulators_apple::{NodeHelpers, Xcrun, POWER_TIME, SERVE_SIM_VERSION};

use super::{
    compute::{program, program_env},
    local_auth::{conversation_root, SystemClock},
};

const XCRUN_OVERRIDE: &str = "NESSA_SIMULATORS_XCRUN";
const NODE_OVERRIDE: &str = "NESSA_SIMULATORS_NODE";
const SERVE_SIM_OVERRIDE: &str = "NESSA_SIMULATORS_SERVE_SIM";

fn xcrun() -> Option<PathBuf> {
    std::env::var_os(XCRUN_OVERRIDE)
        .map(PathBuf::from)
        .or_else(|| cfg!(target_os = "macos").then(|| "/usr/bin/xcrun".into()))
}

pub(super) fn compose(namespace: &Path, host: Arc<dyn HostEnvironment>) -> Arc<Simulators> {
    let folder = namespace.join("simulators");
    let env = program_env(host);
    let serve_sim = std::env::var_os(SERVE_SIM_OVERRIDE).map_or_else(
        || folder.join(format!("serve-sim-{SERVE_SIM_VERSION}")),
        PathBuf::from,
    );
    Simulators::new(
        Arc::new(Xcrun {
            program: xcrun(),
            env: env.clone(),
            power_time: POWER_TIME,
        }),
        Arc::new(NodeHelpers {
            node: program(NODE_OVERRIDE, "node"),
            serve_sim,
            folder: folder.join("helper"),
            env,
        }),
        Arc::new(DurableSimulatorAudit::new(
            conversation_root(namespace)
                .join("audit")
                .join("simulators"),
            Arc::new(SystemClock),
        )),
    )
}

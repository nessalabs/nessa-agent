use std::sync::Arc;

use nessa_gateway_host::env::BoatCompute;
use nessa_sandbox::{
    application::SandboxSecrets,
    infrastructure::{boat::default_sizes, BoatConfig, BoatSandboxProvider, StoredBoatKey},
};

use super::{offered, Compute, Parts, AWS_CALL, SNAPSHOT_MAX_BYTES};

pub(super) fn compute(
    settings: &BoatCompute,
    secrets: Arc<dyn SandboxSecrets>,
    parts: Parts,
) -> Result<Compute, String> {
    let sizes = offered(default_sizes(), &settings.machine_types, |size| {
        &size.machine_type
    })?;
    let smallest = sizes
        .iter()
        .map(|size| (size.vcpu_milli, size.memory_mib))
        .min_by_key(|(vcpu, memory)| (*memory, *vcpu))
        .ok_or("no size is offered")?;
    let mut config = BoatConfig {
        sizes,
        snapshot_max_bytes: SNAPSHOT_MAX_BYTES,
        call_timeout: AWS_CALL,
        ..BoatConfig::default()
    };
    if let Some(endpoint) = &settings.endpoint {
        config.base_url.clone_from(endpoint);
    }
    let provider = BoatSandboxProvider::new(
        config,
        Arc::new(StoredBoatKey(secrets)),
        parts.secrets,
        parts.blobs,
        parts.archives,
    );
    Ok(Compute {
        provider: Arc::new(provider),
        smallest,
    })
}

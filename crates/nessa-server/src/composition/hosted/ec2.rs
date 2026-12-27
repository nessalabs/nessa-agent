use std::sync::Arc;

use nessa_aws::AwsCredentials;
use nessa_gateway_host::env::Ec2Compute;
use nessa_sandbox::infrastructure::{ec2::default_sizes, Ec2Config, Ec2SandboxProvider};

use super::{offered, Compute, Parts, AWS_CALL, SNAPSHOT_MAX_BYTES};

pub(super) fn config(settings: &Ec2Compute) -> Result<(Ec2Config, (u32, u32)), String> {
    let sizes = offered(default_sizes(), &settings.instance_types, |size| {
        &size.instance_type
    })?;
    let smallest = sizes
        .iter()
        .map(|size| (size.vcpu_milli, size.memory_mib))
        .min_by_key(|(vcpu, memory)| (*memory, *vcpu))
        .ok_or("no size is offered")?;
    let mut launch = Ec2Config::new(settings.region.clone(), settings.launch_template.clone());
    if let Some(endpoint) = settings.endpoint.url() {
        launch.endpoint = endpoint.to_owned();
    }
    if let Some(version) = &settings.launch_template_version {
        launch.launch_template_version.clone_from(version);
    }
    launch.subnets.clone_from(&settings.subnets);
    launch.sizes = sizes;
    launch.call_timeout = AWS_CALL;
    launch.snapshot_max_bytes = SNAPSHOT_MAX_BYTES;
    Ok((launch, smallest))
}

pub(super) fn compute(
    settings: &Ec2Compute,
    keys: Arc<dyn AwsCredentials>,
    parts: Parts,
) -> Result<Compute, String> {
    let (launch, smallest) = config(settings)?;
    let provider =
        Ec2SandboxProvider::new(launch, keys, parts.secrets, parts.blobs, parts.archives)
            .map_err(|error| format!("{error:?}"))?;
    Ok(Compute {
        provider: Arc::new(provider),
        smallest,
    })
}

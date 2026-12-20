use std::fmt;

use nessa_deployment_core::{DeploymentId, StoreIncarnation};
use nessa_sandbox_core::InstanceKeyCore;
pub use nessa_sandbox_core::{
    parse_hex, Generation, InstanceNonce, ProviderInstanceId, RunId, SandboxId, SnapshotRef,
};

use super::SandboxIdError;

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct InstanceKey {
    pub sandbox: SandboxId,
    pub store: StoreIncarnation,
    pub generation: Generation,
}

impl InstanceKey {
    pub const MAX_NAME_BYTES: usize = 63;

    pub fn name(&self) -> String {
        format!(
            "{}-{}-g{}",
            self.sandbox,
            self.store.prefix8(),
            self.generation
        )
    }

    pub fn workload_name(&self, deployment: &DeploymentId) -> String {
        deployment.sandbox_name(&self.name())
    }

    pub fn next_generation(&self) -> Result<Self, SandboxIdError> {
        Ok(Self {
            generation: self.generation.next()?,
            ..self.clone()
        })
    }

    pub(crate) fn to_core(&self) -> InstanceKeyCore<SandboxId, StoreIncarnation> {
        InstanceKeyCore {
            sandbox: self.sandbox.clone(),
            store: self.store,
            generation: self.generation,
        }
    }
}

impl From<InstanceKeyCore<SandboxId, StoreIncarnation>> for InstanceKey {
    fn from(core: InstanceKeyCore<SandboxId, StoreIncarnation>) -> Self {
        Self {
            sandbox: core.sandbox,
            store: core.store,
            generation: core.generation,
        }
    }
}

impl fmt::Display for InstanceKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.name())
    }
}

pub fn egress_name(deployment: &DeploymentId) -> String {
    deployment.egress_name()
}

pub use nessa_sandbox_core::{InstanceState, ProviderKind};

use super::{InstanceKey, ProviderInstanceId};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Listed {
    pub key: InstanceKey,
    pub instance: ProviderInstanceId,
    pub state: InstanceState,
}

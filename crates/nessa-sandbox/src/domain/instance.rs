use super::{InstanceKey, ProviderInstanceId};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ProviderKind {
    Memory,
    LocalProcess,
    Cloudflare,
    FlyMachines,
    Ec2,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum InstanceState {
    Absent,
    Starting,
    Running,
    Stopping,
    Stopped,
    Gone,
}

impl InstanceState {
    pub fn at_rest(self) -> bool {
        matches!(self, Self::Absent | Self::Stopped | Self::Gone)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Listed {
    pub key: InstanceKey,
    pub instance: ProviderInstanceId,
    pub state: InstanceState,
}

use crate::ids::{InstanceKeyCore, ProviderInstanceId, SandboxId};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum ProviderKind {
    Memory,
    LocalProcess,
    Cloudflare,
    FlyMachines,
    Ec2,
    Boat,
}

impl ProviderKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Memory => "memory",
            Self::LocalProcess => "local-process",
            Self::Cloudflare => "cloudflare",
            Self::FlyMachines => "fly",
            Self::Ec2 => "ec2",
            Self::Boat => "boat",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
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
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct ListedCore<S = SandboxId, St = [u8; 16], P = ProviderInstanceId> {
    pub key: InstanceKeyCore<S, St>,
    pub instance: P,
    pub state: InstanceState,
}

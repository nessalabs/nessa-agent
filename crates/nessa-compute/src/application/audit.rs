use async_trait::async_trait;

use crate::domain::{ComputeCloud, ComputeError, GroupName, MachineId};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Initiator(pub String);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Cause {
    Asked,
    TimeUp,
    StartFailed,
    Duplicate,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Action {
    StartAsked {
        size: u16,
        shape: String,
        until: u64,
    },
    Started,
    StartFailed(ComputeError),
    Stopped,
    StopFailed(ComputeError),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ComputeEvent {
    pub cloud: ComputeCloud,
    pub group: GroupName,
    pub action: Action,
    pub cause: Cause,
    pub by: Initiator,
    pub machines: Vec<MachineId>,
}

#[async_trait]
pub trait ComputeAudit: Send + Sync + 'static {
    async fn record(&self, event: ComputeEvent) -> Result<(), String>;
}

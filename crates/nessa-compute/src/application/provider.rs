use std::{net::IpAddr, time::Duration};

use async_trait::async_trait;

use crate::domain::{
    Command, CommandEnd, ComputeCloud, ComputeError, GroupName, Machine, MachineId, MachineSpec,
    Offer,
};

#[async_trait]
pub trait ComputeProvider: Send + Sync + 'static {
    fn cloud(&self) -> ComputeCloud;
    fn longest_time(&self) -> Duration;
    async fn offers(&self) -> Result<Vec<Offer>, ComputeError>;
    async fn list(&self, group: Option<&GroupName>) -> Result<Vec<Machine>, ComputeError>;
    async fn start(&self, spec: &MachineSpec) -> Result<Machine, ComputeError>;
    async fn stop(&self, machines: &[MachineId]) -> Result<(), ComputeError>;
    async fn run(&self, machine: &Machine, command: &Command) -> Result<CommandEnd, ComputeError>;
    async fn private_address(&self, machine: &Machine) -> Result<Option<IpAddr>, ComputeError>;
}

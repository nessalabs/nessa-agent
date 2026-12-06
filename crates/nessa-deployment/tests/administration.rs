use async_trait::async_trait;
use nessa_deployment::application::contract_tests::{
    administration_contract, AdministrationHarness,
};
use nessa_deployment::application::{
    DeploymentAdministration, DeploymentLease, LeaderRoute, RestoreSource,
};
use nessa_deployment::infrastructure::{MemoryDeployment, MemoryLease};
use nessa_deployment::{DeploymentId, Epoch, Fenced, LeaseTerm};
use std::{sync::Arc, time::Duration};

const TTL: Duration = Duration::from_millis(600);

struct Memory {
    cell: MemoryDeployment,
    neighbour: MemoryDeployment,
}

#[async_trait]
impl AdministrationHarness for Memory {
    fn deployment(&self) -> DeploymentId {
        DeploymentId::new("acme").unwrap()
    }
    fn administration(&self) -> &dyn DeploymentAdministration {
        &self.cell
    }
    fn lease(&self) -> &dyn DeploymentLease {
        self.cell.lease().as_ref()
    }
    fn route(&self) -> &dyn LeaderRoute {
        self.cell.lease().as_ref()
    }
    fn stores(&self) -> Vec<String> {
        self.cell.stores()
    }
    async fn term(&self) -> Option<LeaseTerm> {
        self.cell.lease().term()
    }
    async fn write(&self, store: &str, epoch: Epoch, row: &str) -> Fenced {
        self.cell.write(store, epoch, row)
    }
    async fn rows(&self, store: &str) -> Vec<String> {
        self.cell.rows(store)
    }
    async fn snapshot(&self) -> RestoreSource {
        self.cell.snapshot()
    }
    async fn snapshot_of_another_version(&self) -> RestoreSource {
        self.cell.snapshot_of_another_version()
    }
    async fn neighbour_rows(&self) -> Vec<String> {
        self.neighbour.rows("records")
    }
    async fn open(&self, _epoch: Epoch) {}
}

#[tokio::test(start_paused = true)]
async fn spec_dadm_001_memory_contract() {
    let deployment = |name: &str| {
        MemoryDeployment::new(
            DeploymentId::new(name).unwrap(),
            Arc::new(MemoryLease::new(TTL)),
            &["records", "registry", "sessions"],
        )
    };
    let harness = Memory {
        cell: deployment("acme"),
        neighbour: deployment("globex"),
    };
    harness.neighbour.write("records", Epoch::FIRST, "theirs");
    administration_contract(&harness, TTL).await;
}

use async_trait::async_trait;
use serde_json::Value;
use tokio::sync::watch;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkflowsOwner {
    pub organization: String,
    pub person: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorkflowsPicture {
    List,
    RunsOf(String),
    Run(String),
}

#[async_trait]
pub trait ShownWorkflows: Send + Sync {
    fn changes(&self) -> watch::Receiver<u64>;
    async fn shown(
        &self,
        owner: &WorkflowsOwner,
        what: &WorkflowsPicture,
    ) -> Result<Value, &'static str>;
}

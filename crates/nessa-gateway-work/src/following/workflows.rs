use std::{sync::Arc, time::Duration};

use async_trait::async_trait;
use nessa_auth_ports::application::session::AuthenticatedSession;
use nessa_gateway_follows::{Followed, NotRead, Place, Read, Woken};
use nessa_gateway_frame::not_admitted;
use nessa_product_values::SharedRefusal;
pub use nessa_workflows::domain::Owner as WorkflowsOwner;
use serde_json::Value;
use tokio::sync::watch;

use crate::workflows::ShownWorkflows;

const GATHERS: Duration = Duration::from_millis(50);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorkflowsPicture {
    List,
    RunsOf(String),
    Run(String),
}

#[async_trait]
pub trait WorkflowsView: Send + Sync {
    fn changes(&self) -> watch::Receiver<u64>;

    async fn shown(
        &self,
        owner: &WorkflowsOwner,
        what: &WorkflowsPicture,
    ) -> Result<Value, &'static str>;
}

#[async_trait]
impl WorkflowsView for ShownWorkflows {
    fn changes(&self) -> watch::Receiver<u64> {
        ShownWorkflows::changes(self)
    }

    async fn shown(
        &self,
        owner: &WorkflowsOwner,
        what: &WorkflowsPicture,
    ) -> Result<Value, &'static str> {
        match what {
            WorkflowsPicture::List => self.list(owner).await,
            WorkflowsPicture::RunsOf(workflow) => self.runs(owner, workflow).await,
            WorkflowsPicture::Run(run) => self.run(owner, run).await,
        }
    }
}

struct Kept {
    workflows: Arc<dyn WorkflowsView>,
    changes: watch::Receiver<u64>,
}

pub struct Workflows {
    kept: Option<Kept>,
    owner: WorkflowsOwner,
    what: WorkflowsPicture,
}

impl Workflows {
    pub fn new(
        workflows: Option<Arc<dyn WorkflowsView>>,
        owner: WorkflowsOwner,
        what: WorkflowsPicture,
    ) -> Self {
        let kept = workflows.map(|workflows| Kept {
            changes: workflows.changes(),
            workflows,
        });
        Self { kept, owner, what }
    }
}

#[async_trait]
impl Followed for Workflows {
    type Caller = AuthenticatedSession;
    type Change = Value;

    async fn changed(&mut self) -> Woken {
        let Some(kept) = &mut self.kept else {
            return Woken::Closed;
        };
        match kept.changes.changed().await {
            Ok(()) => Woken::Changed,
            Err(_) => Woken::Closed,
        }
    }

    async fn read(
        &mut self,
        _: &AuthenticatedSession,
        _: Option<&Place>,
    ) -> Result<Read<Value>, NotRead> {
        let never = || NotRead::Refused(SharedRefusal::NotSupported.into());
        let kept = self.kept.as_ref().ok_or_else(never)?;
        let shown = kept.workflows.shown(&self.owner, &self.what).await;
        shown.map(Read::picture).map_err(not_admitted)
    }

    fn gathers(&self) -> Duration {
        GATHERS
    }
}

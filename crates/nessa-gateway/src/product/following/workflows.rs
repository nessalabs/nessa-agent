use super::access::{not_admitted, request_turn};
use super::asker::Asker;
use crate::product::shown_workflows::{ShownWorkflows, WorkflowsOwner, WorkflowsPicture};
use crate::product::state::ProductRouteState;
use async_trait::async_trait;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_gateway_follows::{Followed, NotRead, Place, Read, Woken};
use nessa_product_values::SharedRefusal;
use serde_json::Value;
use std::{sync::Arc, time::Duration};
use tokio::sync::watch;

const GATHERS: Duration = Duration::from_millis(50);

struct Kept {
    workflows: Arc<dyn ShownWorkflows>,
    changes: watch::Receiver<u64>,
}

pub(in crate::product) struct Workflows {
    state: ProductRouteState,
    kept: Option<Kept>,
    owner: WorkflowsOwner,
    what: WorkflowsPicture,
}

impl Workflows {
    pub(in crate::product) fn new(
        state: &ProductRouteState,
        asker: &Asker,
        what: WorkflowsPicture,
    ) -> Self {
        let kept = state.workflows.clone().map(|workflows| Kept {
            changes: workflows.changes(),
            workflows,
        });
        let organization = asker.session().context().organization_id();
        Self {
            state: state.clone(),
            kept,
            owner: WorkflowsOwner {
                organization: organization.as_str().into(),
                person: asker.person().as_str().into(),
            },
            what,
        }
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
        let _turn = request_turn(&self.state).await?;
        let shown = kept.workflows.shown(&self.owner, &self.what).await;
        shown.map(Read::picture).map_err(not_admitted)
    }

    fn gathers(&self) -> Duration {
        GATHERS
    }
}

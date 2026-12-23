use super::access::request_turn;
use crate::product::state::ProductRouteState;
use async_trait::async_trait;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_gateway_follows::{Followed, NotRead, Place, Read, Woken};
use nessa_product_values::SharedRefusal;
use nessa_types::agents::runtimes::SnapshotId;
use serde_json::Value;
use tokio::sync::watch;

pub(in crate::product) struct Agents {
    state: ProductRouteState,
    choices: Vec<watch::Receiver<u64>>,
    runtimes: watch::Receiver<()>,
    catalog: watch::Receiver<SnapshotId>,
}

impl Agents {
    pub(in crate::product) fn new(state: &ProductRouteState) -> Self {
        Self {
            choices: state.agent_choice_changes(),
            runtimes: state.runtime_status_changes(),
            catalog: state.agents.gateway_catalog.changes(),
            state: state.clone(),
        }
    }
}

#[async_trait]
impl Followed for Agents {
    type Caller = AuthenticatedSession;
    type Change = Value;

    async fn changed(&mut self) -> Woken {
        let choices = async {
            if self.choices.is_empty() {
                return std::future::pending().await;
            }
            let waits = self.choices.iter_mut();
            let waits = waits.map(|choice| Box::pin(choice.changed()));
            futures_util::future::select_all(waits).await.0
        };
        let changed = tokio::select! {
            changed = choices => changed,
            changed = self.runtimes.changed() => changed,
            changed = self.catalog.changed() => changed,
        };
        match changed {
            Ok(()) => Woken::Changed,
            Err(_) => Woken::Closed,
        }
    }

    async fn read(
        &mut self,
        _: &AuthenticatedSession,
        _: Option<&Place>,
    ) -> Result<Read<Value>, NotRead> {
        if !self.state.lists_agents() {
            return Err(NotRead::Refused(SharedRefusal::NotSupported.into()));
        }
        let _turn = request_turn(&self.state).await?;
        let listed = self.state.agents_catalog_now().map(Read::picture);
        listed.ok_or_else(|| NotRead::Again(Some(SharedRefusal::Unavailable.into())))
    }
}

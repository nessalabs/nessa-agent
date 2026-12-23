use super::access::request_turn;
use crate::product::state::ProductRouteState;
use async_trait::async_trait;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_gateway_follows::{Followed, NotRead, Place, Read, Woken};
use nessa_gateway_machines::agent_programs::NotListed;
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
            choices: state.agents.choice_changes(),
            runtimes: state.agents.runtimes.0.changes(),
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
        let _turn = request_turn(&self.state).await?;
        match self.state.agents.now() {
            Ok(listed) => Ok(Read::picture(
                serde_json::to_value(listed).expect("generated catalog serializes"),
            )),
            Err(NotListed::NoneConfigured) => {
                Err(NotRead::Refused(SharedRefusal::NotSupported.into()))
            }
            Err(NotListed::NotNow) => Err(NotRead::Again(Some(SharedRefusal::Unavailable.into()))),
        }
    }
}

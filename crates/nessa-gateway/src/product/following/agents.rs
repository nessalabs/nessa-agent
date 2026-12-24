use super::access::request_turn;
use crate::product::shown_agents::{AgentChanges, NotListed};
use crate::product::state::ProductRouteState;
use async_trait::async_trait;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_gateway_follows::{Followed, NotRead, Place, Read, Woken};
use nessa_product_values::SharedRefusal;
use serde_json::Value;

pub(in crate::product) struct Agents {
    state: ProductRouteState,
    changes: Box<dyn AgentChanges>,
}

impl Agents {
    pub(in crate::product) fn new(state: &ProductRouteState) -> Self {
        Self {
            changes: state.agents.changes(),
            state: state.clone(),
        }
    }
}

#[async_trait]
impl Followed for Agents {
    type Caller = AuthenticatedSession;
    type Change = Value;

    async fn changed(&mut self) -> Woken {
        self.changes.changed().await
    }

    async fn read(
        &mut self,
        _: &AuthenticatedSession,
        _: Option<&Place>,
    ) -> Result<Read<Value>, NotRead> {
        let _turn = request_turn(&self.state).await?;
        match self.state.agents.listed() {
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

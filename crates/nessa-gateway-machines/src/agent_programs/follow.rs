use async_trait::async_trait;
use nessa_auth_ports::application::session::AuthenticatedSession;
use nessa_contract_machines::methods::names::AGENTS_FOLLOW;
use nessa_contract_machines::shapes::{AgentsFollowParams, AgentsListResult};
use nessa_gateway_follows::{Followed, NotRead, Place, Read, Woken};
use nessa_gateway_frame::{FollowAsk, OpensFollows, ReadyFollow};
use nessa_product_values::{ErrorCode, SharedRefusal};

use super::{ListingChanges, NotListed, ShownAgents};

pub struct AgentsFollow {
    shown: ShownAgents,
}

impl AgentsFollow {
    pub fn new(shown: ShownAgents) -> Self {
        Self { shown }
    }
}

pub struct Agents {
    shown: ShownAgents,
    changes: ListingChanges,
}

impl Agents {
    pub fn new(shown: ShownAgents) -> Self {
        let changes = shown.changes();
        Self { shown, changes }
    }
}

#[async_trait]
impl Followed for Agents {
    type Caller = AuthenticatedSession;
    type Change = AgentsListResult;

    async fn changed(&mut self) -> Woken {
        match self.changes.changed().await {
            Ok(()) => Woken::Changed,
            Err(_) => Woken::Closed,
        }
    }

    async fn read(
        &mut self,
        _: &AuthenticatedSession,
        _: Option<&Place>,
    ) -> Result<Read<AgentsListResult>, NotRead> {
        match self.shown.now() {
            Ok(listed) => Ok(Read::picture(listed)),
            Err(NotListed::NoneConfigured) => {
                Err(NotRead::Refused(SharedRefusal::NotSupported.into()))
            }
            Err(NotListed::NotNow) => Err(NotRead::Again(Some(SharedRefusal::Unavailable.into()))),
        }
    }
}

impl OpensFollows for AgentsFollow {
    fn methods(&self) -> &'static [&'static str] {
        &[AGENTS_FOLLOW]
    }

    fn open(&self, ask: FollowAsk) -> Result<ReadyFollow, &'static str> {
        if ask.method != AGENTS_FOLLOW {
            return Err(SharedRefusal::NotSupported.code());
        }
        let follow: AgentsFollowParams =
            serde_json::from_value(ask.params).map_err(|_| SharedRefusal::InvalidRequest.code())?;
        Ok(ReadyFollow::new(
            follow.follow_id,
            None,
            Agents::new(self.shown.clone()),
        ))
    }
}

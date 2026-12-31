use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth_ports::application::session::AuthenticatedSession;
use nessa_contract_desk::methods::names::WINDOW_FOLLOW_AGENT_TABS;
use nessa_contract_desk::shapes::{AgentTabsFollowed, WindowFollowAgentTabsParams};
use nessa_gateway_follows::{Followed, NotRead, Place, Read, Woken};
use nessa_gateway_frame::{FollowAsk, OpensFollows, ReadyFollow};
use nessa_product_values::{ErrorCode, SharedRefusal};

#[async_trait]
pub trait AgentTabsFeed: Send {
    async fn changed(&mut self) -> Woken;
    fn active_tabs(&self) -> Vec<String>;
}

pub trait AgentTabActivity: Send + Sync {
    fn watch(&self) -> Option<Box<dyn AgentTabsFeed>>;
}

pub struct AgentTabsFollow {
    activity: Option<Arc<dyn AgentTabActivity>>,
}

impl AgentTabsFollow {
    pub fn new(activity: Option<Arc<dyn AgentTabActivity>>) -> Self {
        Self { activity }
    }
}

impl OpensFollows for AgentTabsFollow {
    fn methods(&self) -> &'static [&'static str] {
        &[WINDOW_FOLLOW_AGENT_TABS]
    }

    fn open(&self, ask: FollowAsk) -> Result<ReadyFollow, &'static str> {
        if ask.method != WINDOW_FOLLOW_AGENT_TABS {
            return Err(SharedRefusal::NotSupported.code());
        }
        let follow: WindowFollowAgentTabsParams =
            serde_json::from_value(ask.params).map_err(|_| SharedRefusal::InvalidRequest.code())?;
        let feed = self.activity.as_ref().and_then(|activity| activity.watch());
        Ok(ReadyFollow::new(follow.follow_id, None, Following { feed }))
    }
}

struct Following {
    feed: Option<Box<dyn AgentTabsFeed>>,
}

#[async_trait]
impl Followed for Following {
    type Caller = AuthenticatedSession;
    type Change = AgentTabsFollowed;

    async fn changed(&mut self) -> Woken {
        match self.feed.as_mut() {
            Some(feed) => feed.changed().await,
            None => Woken::Closed,
        }
    }

    async fn read(
        &mut self,
        _: &AuthenticatedSession,
        _: Option<&Place>,
    ) -> Result<Read<AgentTabsFollowed>, NotRead> {
        let Some(feed) = self.feed.as_ref() else {
            return Err(NotRead::Refused(SharedRefusal::NotSupported.into()));
        };
        let mut tabs = feed.active_tabs();
        tabs.sort();
        Ok(Read::picture(AgentTabsFollowed { tabs }))
    }
}

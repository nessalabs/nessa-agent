use std::sync::Arc;

#[cfg(unix)]
use nessa_conversation::application::AgentPages;
#[cfg(unix)]
use nessa_gateway_cloud::nessa_cloud::publish::PagesFollow;
use nessa_gateway_cloud::PageBuilding;
use nessa_publish::application::Pages;

#[cfg(unix)]
mod composing;

#[cfg(unix)]
pub(super) use composing::{compose, Inputs};

pub(super) struct Composed {
    pub(super) pages: Arc<Pages>,
    pub(super) builders: Option<Arc<dyn PageBuilding>>,
    #[cfg(unix)]
    pub(super) agent_pages: Arc<dyn AgentPages>,
    #[cfg(unix)]
    pub(super) follow: Option<PagesFollow>,
}

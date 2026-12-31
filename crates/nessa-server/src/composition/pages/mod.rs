use std::{path::PathBuf, sync::Arc};

#[cfg(unix)]
use nessa_conversation::application::AgentPages;
use nessa_data::SqlStore;
#[cfg(unix)]
use nessa_gateway_cloud::nessa_cloud::publish::PagesFollow;
use nessa_gateway_cloud::PageBuilding;
use nessa_publish::application::Pages;

#[cfg(unix)]
mod composing;

#[cfg(unix)]
pub(super) use composing::{compose, Inputs};

#[cfg_attr(not(unix), allow(dead_code))]
pub(super) struct Stores {
    pub(super) pages: Option<(SqlStore, PathBuf)>,
    pub(super) builders: Option<SqlStore>,
}

impl Stores {
    pub(super) fn from_leader(leader: &super::leader::Leader) -> Self {
        Self {
            pages: leader
                .sql(&super::leader::PAGES)
                .map(|opened| (opened.store, opened.place)),
            builders: leader
                .sql(&super::leader::PAGE_BUILDERS)
                .map(|opened| opened.store),
        }
    }
}

pub(super) struct Composed {
    pub(super) pages: Arc<Pages>,
    pub(super) builders: Option<Arc<dyn PageBuilding>>,
    #[cfg(unix)]
    pub(super) agent_pages: Arc<dyn AgentPages>,
    #[cfg(unix)]
    pub(super) follow: Option<PagesFollow>,
}

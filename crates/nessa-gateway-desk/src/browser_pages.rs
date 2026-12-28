mod shown;

use std::cmp::Reverse;
use std::collections::HashSet;
use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use nessa_contract_desk::limits::MAX_BROWSER_PAGES;
use nessa_contract_desk::methods::{
    BrowserPagesList, BrowserPagesListError, WindowPublishBrowserPages,
    WindowPublishBrowserPagesError,
};
use nessa_contract_desk::shapes::{
    BrowserPage, BrowserPagesListParams, BrowserPagesListResult, WindowPublishBrowserPagesParams,
};
use nessa_gateway_frame::{
    fit, Caller, Handle, OnConnection, Opened, Refused, Routes, UntilItEnds,
};
use nessa_product_values::{shapes::EmptyResult, SharedRefusal, MAX_REQUEST_ID_BYTES};
use nessa_protocol::protocol::LISTED_ROOM_BYTES;

use shown::{is_shown, Shown};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoProject {
    NotFound,
    Unavailable,
}

#[async_trait]
pub trait SeesProjects: Send + Sync {
    async fn may_see(&self, caller: &Caller, project: &str) -> Result<(), NoProject>;
}

pub struct BrowserPagesArea {
    projects: Arc<dyn SeesProjects>,
    shown: Shown,
}

impl BrowserPagesArea {
    pub fn new(projects: Arc<dyn SeesProjects>) -> Arc<Self> {
        Arc::new(Self {
            projects,
            shown: Shown::default(),
        })
    }

    pub fn routes(self: &Arc<Self>) -> Routes {
        Routes::new()
            .on::<WindowPublishBrowserPages, _>(self)
            .on::<BrowserPagesList, _>(self)
    }

    fn pages(
        &self,
        person: (&OrganizationId, &PrincipalId),
        project: &str,
    ) -> (Vec<BrowserPage>, bool) {
        let (mut pages, mut visited, mut complete) = (Vec::new(), Vec::new(), true);
        for told in self.shown.of(person) {
            complete &= told.complete;
            let here = told.tabs.iter().filter(|tab| tab.project_id == project);
            pages.extend(here.map(|tab| BrowserPage {
                page_id: tab.page_id.clone(),
                title: tab.title.clone(),
                address: tab.address.clone(),
                open: true,
                visited_at_ms: tab.visited_at_ms,
            }));
            visited.extend(told.visits.iter().map(|visit| BrowserPage {
                page_id: visit.page_id.clone(),
                title: visit.title.clone(),
                address: visit.address.clone(),
                open: false,
                visited_at_ms: visit.visited_at_ms,
            }));
        }
        let latest_first = |page: &BrowserPage| Reverse(page.visited_at_ms);
        pages.sort_by_key(latest_first);
        visited.sort_by_key(latest_first);
        let mut listed: HashSet<String> = pages.iter().map(|page| page.address.clone()).collect();
        visited.retain(|page| listed.insert(page.address.clone()));
        pages.append(&mut visited);
        let (pages, all) = fit(pages, MAX_BROWSER_PAGES, LISTED_ROOM_BYTES);
        (pages, complete && all)
    }
}

impl OnConnection for BrowserPagesArea {
    fn opened(&self, connection: Opened) -> UntilItEnds {
        self.shown.keep(connection)
    }
}

#[async_trait]
impl Handle<WindowPublishBrowserPages> for BrowserPagesArea {
    async fn handle(
        &self,
        caller: &Caller,
        told: WindowPublishBrowserPagesParams,
    ) -> Result<EmptyResult, Refused<WindowPublishBrowserPagesError>> {
        let named = (1..=MAX_REQUEST_ID_BYTES).contains(&told.request_id.len());
        if !named || !is_shown(&told) {
            return Err(Refused::Shared(SharedRefusal::InvalidRequest));
        }
        match self.shown.replace(caller.connection(), told) {
            true => Ok(EmptyResult {}),
            false => Err(Refused::Shared(SharedRefusal::NotSupported)),
        }
    }
}

#[async_trait]
impl Handle<BrowserPagesList> for BrowserPagesArea {
    async fn handle(
        &self,
        caller: &Caller,
        BrowserPagesListParams { project_id }: BrowserPagesListParams,
    ) -> Result<BrowserPagesListResult, Refused<BrowserPagesListError>> {
        let seen = self.projects.may_see(caller, &project_id).await;
        seen.map_err(|why| match why {
            NoProject::NotFound => Refused::Because(BrowserPagesListError::ProjectNotFound),
            NoProject::Unavailable => Refused::Shared(SharedRefusal::Unavailable),
        })?;
        let person = (caller.organization(), caller.principal());
        let (items, complete) = self.pages(person, &project_id);
        Ok(BrowserPagesListResult { items, complete })
    }
}

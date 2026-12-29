use async_trait::async_trait;
use nessa_account_sign_in::infrastructure::cloud::CallsWithPass;
use nessa_cloud_client::{
    Applied, CallError, CallProblem, CloudRequest, Method, RequestProblem, SignedCalls, Target,
};
use nessa_cloud_contract::{
    ChangePageOptionsRequest, ChangePageReachRequest, CreatePageRequest, DeletePageRequest,
    LivePage, LiveSettingsRequest, PageLink, PageVisits, Refusal, Release, ReleaseSummaryPage,
    ReplaceLinkRequest, StartReleaseRequest, SwitchPageRequest, TakeDownPageRequest,
};
use serde::{de::DeserializeOwned, Serialize};

use crate::application::{Listed, PagesService};
use crate::domain::{Page, Refused, ServiceProblem};

const PAGES_AT_ONCE: u32 = 20;
const ROWS_AT_ONCE: u32 = 40;

#[derive(Clone)]
pub struct CloudPages {
    calls: CallsWithPass,
}

impl CloudPages {
    #[must_use]
    pub fn new(calls: CallsWithPass) -> Self {
        Self { calls }
    }

    async fn get<Found: DeserializeOwned>(&self, path: &[&str]) -> Result<Found, ServiceProblem> {
        self.calls.read(Target::of(path)).await.map_err(unanswered)
    }

    async fn rows<Found: DeserializeOwned>(
        &self,
        path: &[&str],
        limit: u32,
        after: Option<&str>,
    ) -> Result<Found, ServiceProblem> {
        let limit = limit.to_string();
        let mut query = vec![("limit", limit.as_str())];
        query.extend(after.map(|after| ("after", after)));
        let target = Target::with_query(path, &query);
        self.calls.read(target).await.map_err(unanswered)
    }

    async fn post<Body: Serialize + Sync, Found: DeserializeOwned>(
        &self,
        path: &[&str],
        body: &Body,
    ) -> Result<Found, ServiceProblem> {
        self.calls
            .change(Method::Post, Target::of(path), body)
            .await
            .map_err(unanswered)
    }
}

fn unanswered(error: CallError) -> ServiceProblem {
    let maybe_done = error.applied() == Applied::Unknown;
    let refusal = match error.into_problem() {
        CallProblem::Refused(refusal) => refusal,
        CallProblem::RefusedWithUnknownCode(_) => Box::new(Refusal::Unknown),
        CallProblem::SignInRequired => Box::new(Refusal::SignInRequired {
            message: String::new(),
        }),
        _ if maybe_done => return ServiceProblem::Lost,
        _ => return ServiceProblem::NotSent,
    };
    ServiceProblem::Refused(Refused {
        refusal,
        maybe_done,
    })
}

fn not_sent(_: RequestProblem) -> ServiceProblem {
    ServiceProblem::NotSent
}

#[async_trait]
impl PagesService for CloudPages {
    async fn create_page(&self, request: &CreatePageRequest) -> Result<Page, ServiceProblem> {
        self.post(&["pages"], request).await
    }

    async fn list_pages(&self, after: Option<&str>) -> Result<Listed, ServiceProblem> {
        self.rows(&["pages"], PAGES_AT_ONCE, after).await
    }

    async fn read_page(&self, page: &str) -> Result<Page, ServiceProblem> {
        self.get(&["pages", page]).await
    }

    async fn switch_page(
        &self,
        page: &str,
        request: &SwitchPageRequest,
    ) -> Result<Page, ServiceProblem> {
        self.post(&["pages", page, "switch"], request).await
    }

    async fn take_down_page(
        &self,
        page: &str,
        request: &TakeDownPageRequest,
    ) -> Result<Page, ServiceProblem> {
        self.post(&["pages", page, "take-down"], request).await
    }

    async fn change_page_reach(
        &self,
        page: &str,
        request: &ChangePageReachRequest,
    ) -> Result<Page, ServiceProblem> {
        self.post(&["pages", page, "reach"], request).await
    }

    async fn page_link(&self, page: &str) -> Result<PageLink, ServiceProblem> {
        self.get(&["pages", page, "link"]).await
    }

    async fn replace_link(
        &self,
        page: &str,
        request: &ReplaceLinkRequest,
    ) -> Result<PageLink, ServiceProblem> {
        self.post(&["pages", page, "link", "replace"], request)
            .await
    }

    async fn change_page_options(
        &self,
        page: &str,
        request: &ChangePageOptionsRequest,
    ) -> Result<Page, ServiceProblem> {
        self.post(&["pages", page, "options"], request).await
    }

    async fn delete_page(
        &self,
        page: &str,
        request: &DeletePageRequest,
    ) -> Result<(), ServiceProblem> {
        self.post(&["pages", page, "delete"], request).await
    }

    async fn start_release(
        &self,
        page: &str,
        request: &StartReleaseRequest,
    ) -> Result<Release, ServiceProblem> {
        self.post(&["pages", page, "releases"], request).await
    }

    async fn upload_file(
        &self,
        page: &str,
        release: &str,
        digest: &str,
        bytes: &[u8],
    ) -> Result<(), ServiceProblem> {
        let path = ["pages", page, "releases", release, "files", digest];
        let target = Target::of(&path).map_err(not_sent)?;
        let request = CloudRequest::put_bytes(target, bytes.to_vec());
        self.calls.send(&request).await.map_err(unanswered)?;
        Ok(())
    }

    async fn list_releases(
        &self,
        page: &str,
        after: Option<&str>,
    ) -> Result<ReleaseSummaryPage, ServiceProblem> {
        self.rows(&["pages", page, "releases"], ROWS_AT_ONCE, after)
            .await
    }

    async fn visits(&self, page: &str) -> Result<PageVisits, ServiceProblem> {
        self.get(&["pages", page, "visits"]).await
    }

    async fn live_page(&self, page: &str) -> Result<LivePage, ServiceProblem> {
        self.get(&["live", "pages", page]).await
    }

    async fn change_live_settings(
        &self,
        page: &str,
        request: &LiveSettingsRequest,
    ) -> Result<LivePage, ServiceProblem> {
        self.post(&["live", "pages", page, "settings"], request)
            .await
    }
}

use std::time::Duration;

use async_trait::async_trait;
use nessa_cloud_contract::{
    ChangePageModeRequest, ChangePageOptionsRequest, CreatePageRequest, DeletePageRequest,
    LivePage, LiveSettingsRequest, MemberPage, Page, PagePage, PageVisits, Refused, Release,
    ReleaseSummaryPage, StartReleaseRequest, SwitchPageRequest, TakeDownPageRequest,
};
use reqwest::{header::CONTENT_TYPE, Client, Method, RequestBuilder};
use serde::{de::DeserializeOwned, Serialize};
use url::Url;
use zeroize::Zeroizing;

use crate::application::PagesService;
use crate::domain::ServiceProblem;

const MOST_ANSWER_BYTES: usize = 4 * 1024 * 1024;
const ANSWERS_WITHIN: Duration = Duration::from_secs(20);
const SLOWEST_BYTES_A_SECOND: usize = 32 * 1024;
const PAGES_AT_ONCE: u32 = 20;
const ROWS_AT_ONCE: u32 = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClientUnavailable;

pub fn pages_client() -> Result<Client, ClientUnavailable> {
    let _ = rustls::crypto::ring::default_provider().install_default();
    Client::builder()
        .user_agent("Nessa-Pages")
        .connect_timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| ClientUnavailable)
}

pub struct HttpPages {
    http: Client,
    base: Url,
    token: Zeroizing<String>,
}

pub struct Answer {
    pub status: u16,
    pub body: Vec<u8>,
}

impl HttpPages {
    pub fn new(http: Client, base: Url, token: Zeroizing<String>) -> Self {
        Self { http, base, token }
    }

    fn address(&self, path: &[&str]) -> Result<Url, ServiceProblem> {
        let mut url = self.base.clone();
        {
            let mut parts = url
                .path_segments_mut()
                .map_err(|()| ServiceProblem::NotSent)?;
            parts.pop_if_empty().extend(["_api", "v1"]);
            for part in path {
                if part.is_empty() || part.bytes().all(|byte| byte == b'.') {
                    return Err(ServiceProblem::NotSent);
                }
                parts.push(part);
            }
        }
        Ok(url)
    }

    async fn finish(
        &self,
        request: RequestBuilder,
        sending: usize,
    ) -> Result<Answer, ServiceProblem> {
        let mut response = request
            .timeout(within(sending))
            .bearer_auth(self.token.as_str())
            .send()
            .await
            .map_err(|problem| {
                if problem.is_connect() || problem.is_builder() {
                    ServiceProblem::NotSent
                } else {
                    ServiceProblem::Lost
                }
            })?;
        let status = response.status().as_u16();
        let mut body = Vec::new();
        while let Some(part) = response.chunk().await.map_err(|_| ServiceProblem::Lost)? {
            if part.len() > MOST_ANSWER_BYTES - body.len() {
                return Err(ServiceProblem::Lost);
            }
            body.extend_from_slice(&part);
        }
        Ok(Answer { status, body })
    }

    pub async fn send(
        &self,
        method: Method,
        path: &[&str],
        body: Option<Vec<u8>>,
    ) -> Result<Answer, ServiceProblem> {
        let sending = body.as_ref().map_or(0, Vec::len);
        let mut request = self.http.request(method, self.address(path)?);
        if let Some(body) = body {
            request = request.header(CONTENT_TYPE, "application/json").body(body);
        }
        self.finish(request, sending).await
    }

    async fn get<Found: DeserializeOwned>(&self, path: &[&str]) -> Result<Found, ServiceProblem> {
        read(self.send(Method::GET, path, None).await?)
    }

    async fn rows<Found: DeserializeOwned>(
        &self,
        path: &[&str],
        limit: u32,
        after: Option<&str>,
    ) -> Result<Found, ServiceProblem> {
        let mut url = self.address(path)?;
        url.query_pairs_mut()
            .append_pair("limit", &limit.to_string());
        if let Some(after) = after {
            url.query_pairs_mut().append_pair("after", after);
        }
        read(self.finish(self.http.get(url), 0).await?)
    }

    async fn post<Body: Serialize + Sync, Found: DeserializeOwned>(
        &self,
        path: &[&str],
        body: &Body,
    ) -> Result<Found, ServiceProblem> {
        read(self.send(Method::POST, path, Some(json(body)?)).await?)
    }
}

fn within(sending: usize) -> Duration {
    ANSWERS_WITHIN + Duration::from_secs((sending / SLOWEST_BYTES_A_SECOND) as u64)
}

fn json<Body: Serialize>(body: &Body) -> Result<Vec<u8>, ServiceProblem> {
    serde_json::to_vec(body).map_err(|_| ServiceProblem::NotSent)
}

fn good(answer: Answer) -> Result<Vec<u8>, ServiceProblem> {
    if (200..300).contains(&answer.status) {
        return Ok(answer.body);
    }
    match serde_json::from_slice::<Refused>(&answer.body) {
        Ok(Refused { error }) if (400..500).contains(&answer.status) => {
            Err(ServiceProblem::Refused(Box::new(error)))
        }
        _ => Err(ServiceProblem::Lost),
    }
}

fn read<Found: DeserializeOwned>(answer: Answer) -> Result<Found, ServiceProblem> {
    serde_json::from_slice(&good(answer)?).map_err(|_| ServiceProblem::Lost)
}

#[async_trait]
impl PagesService for HttpPages {
    async fn create_page(&self, request: &CreatePageRequest) -> Result<Page, ServiceProblem> {
        self.post(&["pages"], request).await
    }

    async fn list_pages(&self, after: Option<&str>) -> Result<PagePage, ServiceProblem> {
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

    async fn change_page_mode(
        &self,
        page: &str,
        request: &ChangePageModeRequest,
    ) -> Result<Page, ServiceProblem> {
        self.post(&["pages", page, "mode"], request).await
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
        let body = json(request)?;
        good(
            self.send(Method::POST, &["pages", page, "delete"], Some(body))
                .await?,
        )
        .map(|_| ())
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
        let url = self.address(&["pages", page, "releases", release, "files", digest])?;
        let request = self
            .http
            .put(url)
            .header(CONTENT_TYPE, "application/octet-stream")
            .body(bytes.to_vec());
        good(self.finish(request, bytes.len()).await?).map(|_| ())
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

    async fn list_members(
        &self,
        page: &str,
        after: Option<&str>,
    ) -> Result<MemberPage, ServiceProblem> {
        self.rows(&["live", "pages", page, "people"], ROWS_AT_ONCE, after)
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_large_page_has_time_to_leave_on_a_slow_line() {
        let half_a_megabit = 64 * 1024;
        let page = 50 * 1024 * 1024;
        let sending = Duration::from_secs((page / half_a_megabit) as u64);
        assert!(within(page) > sending);
        assert_eq!(within(0), ANSWERS_WITHIN);
    }
}

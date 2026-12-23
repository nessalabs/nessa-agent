use super::live_socket::{run, Socket, MOST_MESSAGE_BYTES};
use super::slow_line::time_to_carry;
use crate::application::{
    Answer, JoinedPeople, LiveService, NewContent, NotKnown, PagePeople, RoomLine, ServiceProblem,
};
use async_trait::async_trait;
use nessa_account_key::application::{Holding, SignedIn};
use nessa_cloud_contract::{
    LivePage, MemberPage, MemberState, PageRole, Refused, ReplaceContentRequest, ReplacedContent,
    RoomKeyRequest, UploadedContent,
};
use nessa_telemetry::{send_to, OutsideCall, Run, ServiceAnswer, RUN_HEADER};
use nessa_timer::clock;
use reqwest::{Method, RequestBuilder};
use serde::{de::DeserializeOwned, Serialize};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::{
    client::IntoClientRequest, http::HeaderValue, protocol::WebSocketConfig, Error,
};
use url::Url;

const SERVICE: &str = "nessa-pages";
const ANSWER_WAIT: Duration = Duration::from_secs(15);
const MOST_ANSWER_BYTES: usize = 256 * 1024;
pub(super) const MOST_CONTENT_BYTES: usize = 64 * 1024 * 1024;
const WAITING_TO_SEND: usize = 64;
const WAITING_TO_BE_HEARD: usize = 256;
const MOST_PEOPLE_PAGES: usize = 1_000;
const BYTES: &str = "application/octet-stream";

pub struct HttpLive {
    http: reqwest::Client,
    base: Url,
    signed_in: Arc<SignedIn>,
}

struct Asked {
    request: RequestBuilder,
    holding: Arc<Holding>,
}

impl Asked {
    fn with(self, change: impl FnOnce(RequestBuilder) -> RequestBuilder) -> Self {
        Self {
            request: change(self.request),
            ..self
        }
    }
}

fn unavailable<Problem>(_: Problem) -> ServiceProblem {
    ServiceProblem::Unavailable
}

fn malformed<Problem>(_: Problem) -> ServiceProblem {
    ServiceProblem::Malformed
}

fn address(base: &Url, path: &[&str]) -> Answer<Url> {
    if path
        .iter()
        .any(|part| part.bytes().all(|byte| byte == b'.'))
    {
        return Err(ServiceProblem::Malformed);
    }
    let mut url = base.clone();
    url.path_segments_mut()
        .map_err(malformed)?
        .pop_if_empty()
        .extend(["_api", "v1", "live"])
        .extend(path);
    Ok(url)
}

fn refusal(status: u16, bytes: &[u8]) -> ServiceProblem {
    match serde_json::from_slice::<Refused>(bytes) {
        Ok(refused) => ServiceProblem::Refused(Box::new(refused.error)),
        Err(_) if status == 401 => ServiceProblem::SignInRequired,
        Err(_) if status >= 500 => ServiceProblem::Unavailable,
        Err(_) => ServiceProblem::Malformed,
    }
}

async fn bounded(mut response: ServiceAnswer, most: usize) -> Answer<Vec<u8>> {
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(unavailable)? {
        if chunk.len() > most - bytes.len() {
            return Err(ServiceProblem::Malformed);
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

async fn answer_to(request: RequestBuilder, most: usize) -> Answer<Vec<u8>> {
    let response = send_to(SERVICE, request).await.map_err(unavailable)?;
    let status = response.status();
    if status.is_success() {
        return bounded(response, most).await;
    }
    let bytes = bounded(response, MOST_ANSWER_BYTES).await?;
    Err(refusal(status.as_u16(), &bytes))
}

impl HttpLive {
    pub fn new(base: Url, signed_in: Arc<SignedIn>) -> Answer<Self> {
        let _installed_already = rustls::crypto::ring::default_provider().install_default();
        let http = reqwest::Client::builder()
            .user_agent("Nessa-Live")
            .timeout(ANSWER_WAIT)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(unavailable)?;
        Ok(Self {
            http,
            base,
            signed_in,
        })
    }

    async fn holds(&self) -> Answer<Arc<Holding>> {
        let pass = self.signed_in.pass().await.ok().flatten();
        let holding = pass.and_then(|pass| pass.holds().ok());
        holding.ok_or(ServiceProblem::SignInRequired)
    }

    async fn request(&self, method: Method, path: &[&str]) -> Answer<Asked> {
        self.request_after(method, path, None).await
    }

    async fn request_after(
        &self,
        method: Method,
        path: &[&str],
        after: Option<&str>,
    ) -> Answer<Asked> {
        let holding = self.holds().await?;
        let mut url = address(&self.base, path)?;
        if let Some(after) = after {
            url.query_pairs_mut().append_pair("after", after);
        }
        let request = self.http.request(method, url);
        let request = request.bearer_auth(holding.token().as_str());
        Ok(Asked { request, holding })
    }

    async fn send(&self, asked: Asked, most: usize) -> Answer<Vec<u8>> {
        let Asked { request, holding } = asked;
        let answered = holding.while_it_lasts(answer_to(request, most)).await;
        answered.map_err(|_| ServiceProblem::SignInRequired)?
    }

    async fn asks<Out: DeserializeOwned>(&self, asked: Asked) -> Answer<Out> {
        let bytes = self.send(asked, MOST_ANSWER_BYTES).await?;
        serde_json::from_slice(&bytes).map_err(malformed)
    }

    async fn post<Out: DeserializeOwned>(
        &self,
        path: &[&str],
        body: &(impl Serialize + Sync),
    ) -> Answer<Out> {
        let body = serde_json::to_vec(body).map_err(malformed)?;
        let asked = self.request(Method::POST, path).await?;
        let with_body = |request: RequestBuilder| {
            let request = request.header("content-type", "application/json");
            request.body(body)
        };
        self.asks(asked.with(with_body)).await
    }
}

#[async_trait]
impl PagePeople for HttpLive {
    async fn joined(&self, page: &str) -> Result<JoinedPeople, NotKnown> {
        let mut found = JoinedPeople::default();
        let mut after: Option<String> = None;
        for _ in 0..MOST_PEOPLE_PAGES {
            let path = ["pages", page, "people"];
            let asked = self.request_after(Method::GET, &path, after.as_deref());
            let answered = self.asks(asked.await.map_err(|_| NotKnown)?).await;
            let people: MemberPage = answered.map_err(|_| NotKnown)?;
            for member in people.items {
                match (member.role, member.state, member.account) {
                    (PageRole::Owner, _, owner) => found.owner = owner,
                    (_, MemberState::Joined, Some(account)) => {
                        found.accounts.insert(account);
                    }
                    (_, MemberState::Joined, None) => return Err(NotKnown),
                    (_, MemberState::Invited, _) => found.still_invited += 1,
                }
            }
            if people.next.is_none() {
                return Ok(found);
            }
            if people.next == after {
                break;
            }
            after = people.next;
        }
        Err(NotKnown)
    }
}

#[async_trait]
impl LiveService for HttpLive {
    async fn page(&self, page: &str) -> Answer<LivePage> {
        let asked = self.request(Method::GET, &["pages", page]).await?;
        self.asks(asked).await
    }

    async fn set_key(&self, room: &str, request: &RoomKeyRequest) -> Answer<LivePage> {
        self.post(&["rooms", room, "key"], request).await
    }

    async fn upload(&self, room: &str, digest: &str, bytes: Vec<u8>) -> Answer<UploadedContent> {
        let path = ["rooms", room, "content", digest];
        let asked = self.request(Method::PUT, &path).await?;
        let with_bytes = |request: RequestBuilder| {
            let request = request.timeout(time_to_carry(bytes.len()));
            request.header("content-type", BYTES).body(bytes)
        };
        self.asks(asked.with(with_bytes)).await
    }

    async fn read(&self, room: &str, content: &UploadedContent) -> Answer<Vec<u8>> {
        let most = usize::try_from(content.bytes).map_err(malformed)?;
        if most > MOST_CONTENT_BYTES {
            return Err(ServiceProblem::Malformed);
        }
        let path = ["rooms", room, "content", &content.digest];
        let asked = self.request(Method::GET, &path).await?;
        let asked = asked.with(|request| request.timeout(time_to_carry(most)));
        self.send(asked, most.max(1)).await
    }

    async fn replace(&self, room: &str, content: &NewContent) -> Answer<LivePage> {
        let request = ReplaceContentRequest {
            request_id: content.request.clone(),
            revision: content.revision,
            content: content.content.clone(),
            key: content.key.clone(),
            through: content.through,
        };
        let replaced: ReplacedContent = self.post(&["rooms", room, "replace"], &request).await?;
        Ok(replaced.page)
    }

    async fn connect(&self, room: &str) -> Answer<RoomLine> {
        let holding = self.holds().await?;
        let mut url = address(&self.base, &["rooms", room, "socket"])?;
        let scheme = if url.scheme() == "http" { "ws" } else { "wss" };
        url.set_scheme(scheme).map_err(malformed)?;
        let mut request = url.as_str().into_client_request().map_err(malformed)?;
        let token = format!("Bearer {}", holding.token().as_str());
        let mut token = HeaderValue::from_str(&token).map_err(malformed)?;
        token.set_sensitive(true);
        request.headers_mut().insert("authorization", token);
        let call = OutsideCall::begin(SERVICE, "GET", &["live", "rooms", room, "socket"]);
        let run_id = HeaderValue::from_str(&call.run_id()).map_err(malformed)?;
        request.headers_mut().insert(RUN_HEADER, run_id);
        let limits = WebSocketConfig::default()
            .max_message_size(Some(MOST_MESSAGE_BYTES))
            .max_frame_size(Some(MOST_MESSAGE_BYTES));
        let opening = tokio_tungstenite::connect_async_with_config(request, Some(limits), false);
        let opened = holding
            .while_it_lasts(clock::timeout(ANSWER_WAIT, opening))
            .await
            .map_err(|_| ServiceProblem::SignInRequired)?
            .inspect_err(|_| call.failed("too_slow"))
            .map_err(unavailable)?;
        let (socket, _): (Socket, _) = opened.map_err(|problem| match problem {
            Error::Http(answer) => {
                call.answered(answer.status().as_u16());
                let body = answer.body().as_deref().unwrap_or_default();
                refusal(answer.status().as_u16(), body)
            }
            _ => {
                call.failed("not_reached");
                ServiceProblem::Unavailable
            }
        })?;
        call.waits(false);
        let (send, to_send) = mpsc::channel(WAITING_TO_SEND);
        let (heard, receive) = mpsc::channel(WAITING_TO_BE_HEARD);
        let pass = holding.pass().clone();
        let running = async move { run(socket, to_send, heard, pass.leaves()).await };
        tokio::spawn(Run::here().carry(running));
        Ok(RoomLine { send, receive })
    }
}

use std::time::Duration;

use async_trait::async_trait;
use nessa_telemetry::{send_to, ServiceAnswer};
use nessa_timer::{timeout, TokioTimer};
use reqwest::{
    header::{
        HeaderMap, HeaderValue, ACCEPT, CONNECTION, CONTENT_TYPE, SEC_WEBSOCKET_ACCEPT,
        SEC_WEBSOCKET_EXTENSIONS, SEC_WEBSOCKET_KEY, SEC_WEBSOCKET_PROTOCOL, SEC_WEBSOCKET_VERSION,
        UPGRADE,
    },
    redirect::Policy,
    Client, ClientBuilder, RequestBuilder, StatusCode,
};
use tokio_tungstenite::tungstenite::handshake::{client::generate_key, derive_accept_key};

use super::web_socket::WebSocketLine;
use crate::{
    application::{Arrival, Opened, Outgoing, Transport, Undelivered},
    domain::{Method, MOST_ANSWER_BYTES},
};

const SERVICE: &str = "nessa-cloud";
const PROOF_HEADER: &str = "nessa-proof";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HttpLimits {
    pub connects_within: Duration,
    pub longest_silence: Duration,
}

impl Default for HttpLimits {
    fn default() -> Self {
        Self {
            connects_within: Duration::from_secs(10),
            longest_silence: Duration::from_secs(20),
        }
    }
}

#[derive(Clone, Debug)]
struct Clients {
    elsewhere: Client,
    on_this_computer: Client,
}

impl Clients {
    fn build(like: impl Fn() -> ClientBuilder) -> reqwest::Result<Self> {
        Ok(Self {
            elsewhere: like().https_only(true).build()?,
            on_this_computer: like().no_proxy().build()?,
        })
    }

    fn request(&self, request: Outgoing) -> RequestBuilder {
        let method = match request.method {
            Method::Get => reqwest::Method::GET,
            Method::Post => reqwest::Method::POST,
            Method::Put => reqwest::Method::PUT,
            Method::Delete => reqwest::Method::DELETE,
        };
        let client = match request.url.host_str() {
            Some("localhost" | "127.0.0.1") => &self.on_this_computer,
            _ => &self.elsewhere,
        };
        let mut building = client
            .request(method, request.url)
            .timeout(request.arrives_within)
            .header(ACCEPT, HeaderValue::from_static("application/json, */*"));
        if let Some(token) = &request.token {
            building = building.bearer_auth(token.as_str());
        }
        if let Some(proof) = &request.proof {
            building = building.header(PROOF_HEADER, proof);
        }
        if let Some(content_type) = request.content_type {
            building = building.header(CONTENT_TYPE, content_type);
        }
        if !request.body.is_empty() {
            building = building.body(request.body);
        }
        building
    }
}

#[derive(Clone, Debug)]
pub struct HttpTransport {
    calls: Clients,
    sockets: Clients,
    timer: TokioTimer,
    longest_silence: Duration,
}

impl HttpTransport {
    pub fn new(user_agent: &str) -> reqwest::Result<Self> {
        Self::with_limits(user_agent, HttpLimits::default())
    }

    pub fn with_limits(user_agent: &str, limits: HttpLimits) -> reqwest::Result<Self> {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let builder = || {
            Client::builder()
                .user_agent(user_agent)
                .redirect(Policy::none())
                .connect_timeout(limits.connects_within)
        };
        Ok(Self {
            calls: Clients::build(builder)?,
            sockets: Clients::build(|| builder().http1_only())?,
            timer: TokioTimer::new(),
            longest_silence: limits.longest_silence,
        })
    }

    async fn answer(
        &self,
        request: RequestBuilder,
        within: Duration,
    ) -> Result<ServiceAnswer, Undelivered> {
        timeout(&self.timer, within, send_to(SERVICE, request))
            .await
            .map_err(|_| Undelivered::NoAnswer)?
            .map_err(|problem| {
                if problem.is_connect() || problem.is_builder() {
                    Undelivered::NeverLeft
                } else {
                    Undelivered::NoAnswer
                }
            })
    }

    async fn read(&self, mut answer: ServiceAnswer, most: usize) -> Result<Arrival, Undelivered> {
        let status = answer.status();
        let most = if status.is_success() {
            most
        } else {
            MOST_ANSWER_BYTES
        };
        let mut body = Vec::new();
        loop {
            let part = timeout(&self.timer, self.longest_silence, answer.chunk())
                .await
                .map_err(|_| Undelivered::NoAnswer)?
                .map_err(|_| Undelivered::NoAnswer)?;
            let Some(part) = part else { break };
            if part.len() > most - body.len() {
                return Err(Undelivered::AnswerTooLarge);
            }
            body.extend_from_slice(&part);
        }
        Ok(Arrival {
            status: status.as_u16(),
            body,
        })
    }
}

#[async_trait]
impl Transport for HttpTransport {
    async fn send(&self, request: Outgoing) -> Result<Arrival, Undelivered> {
        let (within, most) = (request.answers_within, request.most_answer_bytes);
        let answer = self.answer(self.calls.request(request), within).await?;
        self.read(answer, most).await
    }

    async fn open(&self, request: Outgoing) -> Result<Opened, Undelivered> {
        let (within, most) = (request.answers_within, request.most_answer_bytes);
        let key = generate_key();
        let asking = self
            .sockets
            .request(request)
            .header(CONNECTION, "Upgrade")
            .header(UPGRADE, "websocket")
            .header(SEC_WEBSOCKET_VERSION, "13")
            .header(SEC_WEBSOCKET_KEY, &key);
        let answer = self.answer(asking, within).await?;
        if answer.status() != StatusCode::SWITCHING_PROTOCOLS {
            return self
                .read(answer, MOST_ANSWER_BYTES)
                .await
                .map(Opened::Refused);
        }
        if !agrees_to_a_socket(answer.headers(), &key) {
            return Ok(Opened::Refused(Arrival {
                status: StatusCode::SWITCHING_PROTOCOLS.as_u16(),
                body: Vec::new(),
            }));
        }
        let upgraded = timeout(&self.timer, self.longest_silence, answer.upgrade())
            .await
            .map_err(|_| Undelivered::NoAnswer)?
            .map_err(|_| Undelivered::NoAnswer)?;
        let line = WebSocketLine::over(upgraded, most).await;
        Ok(Opened::Line(Box::new(line)))
    }
}

fn agrees_to_a_socket(answer: &HeaderMap, key: &str) -> bool {
    let is = |name, wanted: &str| {
        answer
            .get(name)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.eq_ignore_ascii_case(wanted))
    };
    let has_our_answer = answer
        .get(SEC_WEBSOCKET_ACCEPT)
        .is_some_and(|accepts| accepts == derive_accept_key(key.as_bytes()).as_str());
    has_our_answer
        && is(UPGRADE, "websocket")
        && is(CONNECTION, "upgrade")
        && !answer.contains_key(SEC_WEBSOCKET_EXTENSIONS)
        && !answer.contains_key(SEC_WEBSOCKET_PROTOCOL)
}

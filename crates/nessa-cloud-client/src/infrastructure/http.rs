use std::time::Duration;

use async_trait::async_trait;
use nessa_telemetry::send_to;
use nessa_timer::{timeout, TokioTimer};
use reqwest::{
    header::{HeaderValue, ACCEPT, CONTENT_TYPE},
    redirect::Policy,
    Client,
};

use crate::{
    application::{Arrival, Outgoing, Transport, Undelivered},
    domain::{Method, MOST_ANSWER_BYTES},
};

const SERVICE: &str = "nessa-cloud";
const PROOF_HEADER: &str = "nessa-proof";
const CONNECTS_WITHIN: Duration = Duration::from_secs(10);
const LONGEST_SILENCE: Duration = Duration::from_secs(20);

#[derive(Clone, Debug)]
pub struct HttpTransport {
    encrypted: Client,
    on_this_computer: Client,
    timer: TokioTimer,
}

impl HttpTransport {
    pub fn new(user_agent: &str) -> reqwest::Result<Self> {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let builder = || {
            Client::builder()
                .user_agent(user_agent)
                .redirect(Policy::none())
                .connect_timeout(CONNECTS_WITHIN)
        };
        Ok(Self {
            encrypted: builder().https_only(true).build()?,
            on_this_computer: builder().no_proxy().build()?,
            timer: TokioTimer::new(),
        })
    }
}

#[async_trait]
impl Transport for HttpTransport {
    async fn send(&self, request: Outgoing) -> Result<Arrival, Undelivered> {
        let method = match request.method {
            Method::Get => reqwest::Method::GET,
            Method::Post => reqwest::Method::POST,
            Method::Put => reqwest::Method::PUT,
            Method::Delete => reqwest::Method::DELETE,
        };
        let client = if request.url.scheme() == "https" {
            &self.encrypted
        } else {
            &self.on_this_computer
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
        let answered = timeout(
            &self.timer,
            request.answers_within,
            send_to(SERVICE, building),
        );
        let answer = answered.await.map_err(|_| Undelivered::NoAnswer)?;
        let mut answer = answer.map_err(|problem| {
            if problem.is_connect() || problem.is_builder() {
                Undelivered::NeverLeft
            } else {
                Undelivered::NoAnswer
            }
        })?;
        let status = answer.status();
        let most = if status.is_success() {
            request.most_answer_bytes
        } else {
            MOST_ANSWER_BYTES
        };
        let mut body = Vec::new();
        loop {
            let part = timeout(&self.timer, LONGEST_SILENCE, answer.chunk())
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

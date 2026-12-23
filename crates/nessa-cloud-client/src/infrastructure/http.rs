use async_trait::async_trait;
use nessa_telemetry::send_to;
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

#[derive(Clone, Debug)]
pub struct HttpTransport {
    http: Client,
}

impl HttpTransport {
    pub fn new(user_agent: &str) -> reqwest::Result<Self> {
        let _ = rustls::crypto::ring::default_provider().install_default();
        Ok(Self {
            http: Client::builder()
                .user_agent(user_agent)
                .redirect(Policy::none())
                .build()?,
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
        let mut building = self
            .http
            .request(method, request.url)
            .timeout(request.within)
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
        let mut answer = send_to(SERVICE, building).await.map_err(|problem| {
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
        while let Some(part) = answer.chunk().await.map_err(|_| Undelivered::NoAnswer)? {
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
